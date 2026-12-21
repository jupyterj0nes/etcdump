//! What etcdump remembers of a timeline, through the binary: the one file next to a
//! timeline, the one file of an agentc00pr case, the saved filters, and several processes
//! writing at once.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const HEADER: &str = "timestamp,computer,artifact,event_id,state,user,area,path,key,item_type,time_source,size,detail,source_file,hunt,hunt_score,hunt_why,verdict,notes";

const CORRUPT: &str = "ED860_STATE_CORRUPT";
const WRITE: &str = "ED861_STATE_WRITE";
const PART: &str = "ED864_STATE_PART";
const OTHER: &str = "ED865_STATE_OTHER";
const OPTIONS: &str = "ED867_STATE_OPTIONS";
const NAME: &str = "ED868_STATE_FILTER_NAME";
const NOT_FOUND: &str = "ED869_STATE_FILTER_NOT_FOUND";
const EMPTY: &str = "ED870_STATE_FILTER_EMPTY";

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("etcdump_statecli_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    v.sort();
    v
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn trail(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_etcdump")).args(args).env_remove("AGENTC00PR_EXE").env_remove("AGENTC00PR_CASE").env_remove("ETCDUMP_PROGRESS_PIPE").env_remove("ETCDUMP_VERBOSITY").output().expect("etcdump runs")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

/// Runs and expects exit code 0.
fn done(args: &[&str]) -> Output {
    let o = trail(args);
    assert!(o.status.success(), "{args:?}\n{}{}", out(&o), err(&o));
    o
}

/// Runs and expects this exit code and this code in what is said.
fn refused(args: &[&str], exit: i32, code: &str) -> String {
    let o = trail(args);
    let said = format!("{}{}", out(&o), err(&o));
    assert_eq!(o.status.code(), Some(exit), "{args:?}\n{said}");
    assert!(said.contains(code), "{args:?} should say {code}:\n{said}");
    said
}

/// A timeline of `rows` rows, a minute apart, on two computers: one row in four under
/// `etc/systemd/app paths`, the others under `opt/applications`; one file in three is a
/// `.sh`, the others a `.conf`.
fn timeline(dir: &Path, name: &str, rows: usize) -> PathBuf {
    let mut text = String::from(HEADER);
    text.push('\n');
    for i in 0..rows {
        let computer = if i % 2 == 0 { "WS01" } else { "SRV01" };
        let above = if i % 4 == 0 { "etc/systemd/app paths" } else { "opt/applications" };
        let ext = if i % 3 == 0 { "sh" } else { "conf" };
        let user = if i % 3 == 0 { "alice" } else { "bob" };
        text.push_str(&format!(
            "\"2026-11-03T{:02}:{:02}:00.000000Z\",\"{computer}\",\"etc:systemd\",0,\"live\",\"{user}\",\"systemd\",\"{above}/tool{i:04}.{ext}\",\"Path\",\"directive\",\"modified\",{},\"position={i} | line=1\",\"web01.tar.gz/{above}/tool{i:04}.{ext}\",\"\",,\"\",,\n",
            i / 60,
            i % 60,
            100 + i
        ));
    }
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

/// Evidence with the root of one machine in it: its name, and the crontab of a user that
/// starts a program.
fn evidence(dir: &Path) -> PathBuf {
    let e = dir.join("evidence");
    for (rel, text) in [("etc/hostname", "web01\n"), ("var/spool/cron/crontabs/alice", "*/5 * * * * /home/alice/shadow.sh\n")] {
        let p = e.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    e
}

#[test]
fn reading_evidence_leaves_the_timeline_and_nothing_else() {
    let d = folder("run");
    let e = evidence(&d);
    let folder_out = d.join("out");
    let csv = folder_out.join("timeline.csv");
    done(&["-q", "-d", s(&e), "-o", s(&folder_out)]);
    // the text dumps and the timeline: nothing to remember yet, so no file for it
    let written = names(&folder_out);
    assert!(written.contains(&"timeline.csv".to_string()) && written.contains(&"roots.txt".to_string()), "{written:?}");
    assert!(!written.iter().any(|n| n.ends_with(".etcdump") || n.ends_with(".agentc00pr")), "{written:?}");
    assert!(std::fs::read_to_string(&csv).unwrap().starts_with(HEADER), "the 19 columns, as ever");

    // where what is remembered would be, why there, and that nothing is yet
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.starts_with(&format!("Kept in: {}", folder_out.join("timeline.etcdump").display())), "{said}");
    assert!(said.contains("in no agentc00pr case") && said.contains("no folder above it holds a case.json"), "the reason: {said}");
    assert!(said.contains("Nothing is kept yet"), "{said}");
    assert!(!said.contains("Tables:"), "etcdump keeps no table: {said}");
    assert!(out(&done(&["--state", s(&csv), "--list-filters"])).is_empty());
    assert_eq!(names(&folder_out), written, "asking writes nothing");

    // the tables of the timeline keep nothing either
    done(&["--ui-timeline", s(&csv), "--files-out", s(&d.join("files.csv")), "--areas-out", s(&d.join("areas.csv")), "--rules-out", s(&d.join("rules.csv")), "--users-out", s(&d.join("users.csv")), "--filter-out", s(&d.join("rows.csv"))]);
    assert_eq!(names(&folder_out), written);

    // something kept: the parts of it
    done(&["--state", s(&csv), "--save-filter", "shadow", "--ui-filter", "shadow"]);
    let mut with_file = written.clone();
    with_file.push("timeline.etcdump".to_string());
    with_file.sort();
    assert_eq!(names(&folder_out), with_file, "what the run wrote and one file");
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.lines().any(|l| l.trim_start().starts_with("filters ")), "{said}");
    assert!(said.contains("Size: "), "{said}");
    let all: serde_json::Value = serde_json::from_str(&out(&done(&["--state", s(&csv), "--state-part", "all"]))).unwrap();
    assert_eq!(all["timeline"], "timeline.csv");
    let part: serde_json::Value = serde_json::from_str(&out(&done(&["--state", s(&csv), "--state-part", "filters"]))).unwrap();
    assert_eq!(all["filters"], part);
    assert_eq!(part, serde_json::json!([{"name": "shadow", "filter": "shadow"}]));
    // to a file: a new one is written, one that exists is not written over
    let to = d.join("part.json");
    let o = done(&["--state", s(&csv), "--state-part", "filters", "--state-out", s(&to)]);
    assert!(err(&o).contains("written to"), "{}", err(&o));
    assert_eq!(json(&to), part);
    let before = std::fs::read(&to).unwrap();
    let said = refused(&["--state", s(&csv), "--state-part", "all", "--state-out", s(&to)], 2, OPTIONS);
    assert!(said.contains("is not written over"), "{said}");
    assert_eq!(std::fs::read(&to).unwrap(), before);
    // a part that is not there
    let said = refused(&["--state", s(&csv), "--state-part", "views"], 2, PART);
    assert!(said.contains("filters") && said.contains("`all`"), "it names the parts there are: {said}");
    refused(&["--state", s(&csv), "--state-part", "window"], 2, PART);

    // the timeline written again: what was remembered of it stays, and is used on the new rows
    done(&["-q", "-d", s(&e), "-o", s(&folder_out)]);
    assert_eq!(names(&folder_out), with_file);
    assert!(out(&done(&["--state", s(&csv), "--list-filters"])).starts_with("shadow\t"));
    let rows = out(&done(&["-q", "--ui-timeline", s(&csv), "--use-filter", "shadow", "--filter-out", "-"]));
    assert!(rows.lines().count() == 2 && rows.contains("shadow.sh"), "{rows}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn inside_a_case_of_agentc00pr_everything_goes_to_the_file_of_the_case() {
    let d = folder("case");
    let e = evidence(&folder("case_evidence"));
    std::fs::write(d.join("case.json"), r#"{"name": "example"}"#).unwrap();
    // three folders below the case, as agentc00pr lays a case out
    let tool = d.join("processed").join("SRV01").join("etcdump");
    std::fs::create_dir_all(&tool).unwrap();
    let csv = tool.join("timeline.csv");
    done(&["-q", "-d", s(&e), "-o", s(&tool)]);
    let written = names(&tool);
    assert!(written.contains(&"timeline.csv".to_string()) && !written.iter().any(|n| n.ends_with(".etcdump")), "next to the timeline: what the run wrote and nothing else: {written:?}");
    assert_eq!(names(&d), ["case.json", "processed"], "nothing to keep yet: the file of the case is not made");
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.starts_with(&format!("Kept in: {}", d.join("case.agentc00pr").display())), "{said}");
    assert!(said.contains("case.json") && said.contains("processed/SRV01/etcdump/timeline.csv"), "which case, and under which path: {said}");
    assert_eq!(names(&d), ["case.json", "processed"], "asking writes nothing");

    // the file of the case as agentc00pr and another tool left it
    let mut v = serde_json::json!({"agentc00pr_file": 2, "timelines": {}});
    v["timelines"]["processed/SRV01/etcdump/timeline.csv"]["caarea"] = serde_json::json!({"views": [1]});
    v["later"] = serde_json::json!({"a": 1});
    std::fs::write(d.join("case.agentc00pr"), v.to_string()).unwrap();
    // a saved filter goes to the same file; another tool's part of the timeline stays
    done(&["--state", s(&csv), "--save-filter", "shadow", "--ui-filter", "shadow"]);
    let v = json(&d.join("case.agentc00pr"));
    let slot = &v["timelines"]["processed/SRV01/etcdump/timeline.csv"];
    assert_eq!(slot["etcdump"]["timeline"], "timeline.csv");
    assert!(std::fs::metadata(d.join("case.agentc00pr")).unwrap().len() < 1000);
    assert_eq!(slot["caarea"], serde_json::json!({"views": [1]}));
    assert_eq!(v["later"], serde_json::json!({"a": 1}));
    assert_eq!(slot["etcdump"]["filters"][0]["name"], "shadow");
    assert_eq!(names(&tool), written);
    assert_eq!(names(&d), ["case.agentc00pr", "case.json", "processed"]);
    assert_eq!(std::fs::read_to_string(d.join("case.json")).unwrap(), r#"{"name": "example"}"#, "case.json is not etcdump's to write");
    // and it is used from there
    let rows = out(&done(&["--ui-timeline", s(&csv), "--use-filter", "SHADOW", "--filter-out", "-"]));
    assert!(rows.lines().count() > 1 && rows.lines().skip(1).all(|l| l.contains("shadow.sh")), "{rows}");

    // the nearest case wins: a case inside the case keeps its own file
    let inner = d.join("processed").join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("case.json"), "{}").unwrap();
    let t = timeline(&inner, "WS01.csv", 10);
    done(&["--state", s(&t), "--save-filter", "programs", "--ui-filter", ".sh"]);
    assert_eq!(names(&inner), ["WS01.csv", "case.agentc00pr", "case.json"]);
    assert_eq!(json(&inner.join("case.agentc00pr"))["timelines"]["WS01.csv"]["etcdump"]["filters"][0]["name"], "programs");
    assert!(json(&d.join("case.agentc00pr"))["timelines"].get("processed/inner/WS01.csv").is_none());
    for dir in [d, e.parent().unwrap().to_path_buf()] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_timeline_outside_every_case_never_makes_the_file_of_a_case() {
    let d = folder("no_case");
    let deep = d.join("processed").join("WS01").join("etcdump");
    std::fs::create_dir_all(&deep).unwrap();
    let t = timeline(&deep, "WS01.csv", 20);
    done(&["--state", s(&t), "--save-filter", "programs", "--ui-filter", ".sh"]);
    assert_eq!(names(&deep), ["WS01.csv", "WS01.etcdump"]);
    assert_eq!(names(&d), ["processed"], "no case.agentc00pr anywhere above");
    assert_eq!(names(&d.join("processed")), ["WS01"]);
    assert_eq!(names(&d.join("processed").join("WS01")), ["etcdump"]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_filter_is_saved_listed_used_renamed_and_deleted_from_the_command_line() {
    let d = folder("filters");
    let t = timeline(&d, "WS01.csv", 240);
    let o = done(&["--state", s(&t), "--save-filter", "Programs in Applications", "--ui-filter", "applications .sh", "--ui-from", "2026-11-03 01:00", "--ui-to", "2026-11-03 02:59"]);
    assert!(err(&o).contains("filter `Programs in Applications` saved") && err(&o).contains("kept in"), "{}", err(&o));
    done(&["--state", s(&t), "--save-filter", "share", "--ui-filter", "path:paths"]);
    assert_eq!(names(&d), ["WS01.csv", "WS01.etcdump"]);
    let listed = out(&done(&["--state", s(&t), "--list-filters"]));
    let lines: Vec<Vec<&str>> = listed.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), 2, "{listed}");
    assert_eq!(lines[0][0], "Programs in Applications");
    assert_eq!(lines[0][1], "applications .sh", "{listed}");
    assert_eq!((lines[0][2], lines[0][3]), ("2026-11-03 01:00", "2026-11-03 02:59"));
    assert_eq!(lines[1], ["share", "path:paths", "", ""]);
    let part: serde_json::Value = serde_json::from_str(&out(&done(&["--state", s(&t), "--state-part", "filters"]))).unwrap();
    assert_eq!(part.as_array().unwrap().len(), 2);

    // used: the same rows as the filter typed out; capital letters in the name do not matter
    let typed = out(&done(&["--ui-timeline", s(&t), "--ui-filter", "applications .sh", "--ui-from", "2026-11-03 01:00", "--ui-to", "2026-11-03 02:59", "--filter-out", "-"]));
    let saved = out(&done(&["--ui-timeline", s(&t), "--use-filter", "programs in applications", "--filter-out", "-"]));
    assert!(typed.lines().count() > 3 && typed.lines().count() < 100, "{}", typed.lines().count());
    assert_eq!(saved, typed);
    // a range given by hand wins over the saved one, and more filter text narrows further
    let narrowed = out(&done(&["--ui-timeline", s(&t), "--use-filter", "programs in applications", "--ui-to", "2026-11-03 01:59", "--ui-filter", "host=SRV01", "--filter-out", "-"]));
    assert!(narrowed.lines().count() > 1 && narrowed.lines().count() < typed.lines().count());
    assert!(narrowed.lines().skip(1).all(|l| l.starts_with("\"2026-11-03T01:") && l.contains(",\"SRV01\",")), "{narrowed}");
    // the other tables take it too
    let keys = out(&done(&["--ui-timeline", s(&t), "--use-filter", "share", "--files-out", "-"]));
    assert!(keys.lines().count() > 1 && !keys.contains("applications"), "{keys}");

    // saved again under the same name: written over, not doubled
    done(&["--state", s(&t), "--save-filter", "SHARE", "--ui-filter", "path:paths .sh"]);
    let listed = out(&done(&["--state", s(&t), "--list-filters"]));
    assert_eq!(listed.lines().count(), 2, "{listed}");
    assert!(listed.contains("SHARE\tpath:paths .sh\t"), "{listed}");

    // renamed, deleted
    let o = done(&["--state", s(&t), "--rename-filter", "share=the app paths"]);
    assert!(err(&o).contains("is now `the app paths`"), "{}", err(&o));
    let said = refused(&["--state", s(&t), "--rename-filter", "the app paths=Programs in Applications"], 2, NAME);
    assert!(said.contains("already saved"), "{said}");
    refused(&["--state", s(&t), "--rename-filter", "gone=there"], 2, NOT_FOUND);
    refused(&["--state", s(&t), "--rename-filter", "no equals sign"], 2, OPTIONS);
    done(&["--state", s(&t), "--delete-filter", "the app paths"]);
    let said = refused(&["--state", s(&t), "--delete-filter", "the app paths"], 2, NOT_FOUND);
    assert!(said.contains("Programs in Applications"), "it names the ones there are: {said}");
    let said = refused(&["--ui-timeline", s(&t), "--use-filter", "the app paths", "--filter-out", "-"], 2, NOT_FOUND);
    assert!(said.contains("Programs in Applications"), "{said}");

    // names that are none, and a filter that asks nothing
    refused(&["--state", s(&t), "--save-filter", "  ", "--ui-filter", "x"], 2, NAME);
    refused(&["--state", s(&t), "--save-filter", &"n".repeat(81), "--ui-filter", "x"], 2, NAME);
    refused(&["--state", s(&t), "--save-filter", "everything"], 2, EMPTY);
    // a filter that does not read is said with the code of the filter, and not saved
    refused(&["--state", s(&t), "--save-filter", "bad", "--ui-filter", "size>many"], 2, "_FILTER_");
    assert_eq!(out(&done(&["--state", s(&t), "--list-filters"])).lines().count(), 1);
    done(&["--state", s(&t), "--delete-filter", "programs in applications"]);
    assert!(json(&d.join("WS01.etcdump")).get("filters").is_none(), "the last one gone, the key goes");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn options_of_what_is_remembered_that_do_not_go_together_are_state_options() {
    let d = folder("options");
    let t = timeline(&d, "WS01.csv", 10);
    let t = s(&t);
    for args in [
        vec!["--state-part", "all"],
        vec!["--list-filters"],
        vec!["--save-filter", "x", "--ui-filter", "y"],
        vec!["--rename-filter", "a=b"],
        vec!["--delete-filter", "a"],
        vec!["--state", t, "--state-out", "x.json"],
        vec!["--state", t, "--list-filters", "--delete-filter", "a"],
        vec!["--state", t, "--state-part", "all", "--list-filters"],
        vec!["--state", t, "--ui-filter", "applications"],
        vec!["--state", t, "--list-filters", "--ui-from", "2026-11-03"],
        vec!["--state", t, "--ui"],
        vec!["--state", t, "--ui-timeline", t],
        vec!["--state", t, "--filter-out", "-"],
        vec!["--state", t, "-d", "evidence"],
        vec!["--state", t, "--mark", "benign"],
        vec!["--state", t, "--agentc00pr-name", "x"],
    ] {
        let said = refused(&args, 2, OPTIONS);
        assert!(said.contains("--"), "it names the options: {args:?}: {said}");
    }
    // --use-filter is an option of the window and the tables
    refused(&["--use-filter", "x"], 2, "ED");
    // a timeline that is not there yet: where its file would be is said, and nothing is made
    let said = out(&done(&["--state", s(&d.join("none.csv"))]));
    assert!(said.contains("none.etcdump") && said.contains("Nothing is kept yet"), "{said}");
    assert_eq!(names(&d), ["WS01.csv"], "nothing was written by any of them");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_file_that_does_not_read_is_said_and_left_as_it_is() {
    let d = folder("corrupt");
    let t = timeline(&d, "WS01.csv", 10);
    let file = d.join("WS01.etcdump");
    std::fs::write(&file, "{\"filters\": [").unwrap();
    let said = refused(&["--state", s(&t)], 1, CORRUPT);
    assert!(said.contains("WS01.etcdump"), "{said}");
    refused(&["--state", s(&t), "--save-filter", "x", "--ui-filter", "applications"], 1, CORRUPT);
    refused(&["--state", s(&t), "--list-filters"], 1, CORRUPT);
    refused(&["--state", s(&t), "--state-part", "all"], 1, CORRUPT);
    refused(&["--ui-timeline", s(&t), "--use-filter", "x", "--filter-out", "-"], 1, CORRUPT);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"filters\": [", "not a byte of it changed");
    assert_eq!(names(&d), ["WS01.csv", "WS01.etcdump"]);
    // the tables of the timeline do not need it: they are written all the same
    let rows = out(&done(&["--ui-timeline", s(&t), "--filter-out", "-"]));
    assert_eq!(rows.lines().count(), 11);

    // the file of a case that does not read: the same, and the timeline is written all the same
    let case = folder("corrupt_case");
    std::fs::write(case.join("case.json"), "{}").unwrap();
    std::fs::write(case.join("case.agentc00pr"), "not json at all").unwrap();
    let e = evidence(&d);
    let csv = case.join("out").join("timeline.csv");
    done(&["-q", "-d", s(&e), "-o", s(&case.join("out"))]);
    assert!(csv.is_file(), "the timeline is written whatever happens to the notes about it");
    refused(&["--state", s(&csv)], 1, CORRUPT);
    refused(&["--state", s(&csv), "--save-filter", "x", "--ui-filter", "shadow"], 1, CORRUPT);
    assert_eq!(std::fs::read_to_string(case.join("case.agentc00pr")).unwrap(), "not json at all");
    assert_eq!(names(&case), ["case.agentc00pr", "case.json", "out"]);
    for dir in [d, case] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_state_write_and_nothing_is_left_behind() {
    use std::os::unix::fs::PermissionsExt;
    let d = folder("readonly");
    let t = timeline(&d, "WS01.csv", 10);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
    let o = trail(&["--state", s(&t), "--save-filter", "x", "--ui-filter", "applications"]);
    let said = out(&done(&["--state", s(&t)]));
    let left = names(&d);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    // (root writes anywhere: nothing to check then)
    if !o.status.success() {
        assert_eq!(o.status.code(), Some(3), "{}", err(&o));
        assert!(err(&o).starts_with(&format!("{WRITE}: ")) && err(&o).contains("WS01.etcdump"), "{}", err(&o));
        assert_eq!(left, ["WS01.csv"], "no temporary file, no lock file");
        assert!(said.contains("Nothing is kept yet"), "reading what is kept needs no writing: {said}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn two_timelines_of_one_name_keep_each_its_own_file() {
    // WS01.csv and WS01.etcdump.csv both ask for WS01.etcdump: the file says whose it is
    // in its "timeline" key, and the other one takes the name with the extension twice
    let d = folder("doubled");
    let plain = timeline(&d, "WS01.csv", 10);
    let suffixed = timeline(&d, "WS01.etcdump.csv", 10);
    done(&["--state", s(&plain), "--save-filter", "of the plain one", "--ui-filter", "applications"]);
    done(&["--state", s(&suffixed), "--save-filter", "of the suffixed one", "--ui-filter", "paths"]);
    assert_eq!(names(&d), ["WS01.csv", "WS01.etcdump", "WS01.etcdump.csv", "WS01.etcdump.etcdump"]);
    assert_eq!(json(&d.join("WS01.etcdump"))["timeline"], "WS01.csv");
    assert_eq!(json(&d.join("WS01.etcdump.etcdump"))["timeline"], "WS01.etcdump.csv");
    assert!(out(&done(&["--state", s(&plain), "--list-filters"])).starts_with("of the plain one\t"));
    assert!(out(&done(&["--state", s(&suffixed), "--list-filters"])).starts_with("of the suffixed one\t"));
    let said = out(&done(&["--state", s(&suffixed)]));
    assert!(said.contains("WS01.etcdump.etcdump"), "{said}");

    // alone in its folder, WS01.etcdump.csv has WS01.etcdump (never the doubled name)
    let alone = folder("doubled_alone");
    let t = timeline(&alone, "WS01.etcdump.csv", 10);
    done(&["--state", s(&t), "--save-filter", "x", "--ui-filter", "applications"]);
    assert_eq!(names(&alone), ["WS01.etcdump", "WS01.etcdump.csv"]);
    // the doubled name is this timeline's only while WS01.etcdump is the file of WS01.csv:
    // with WS01.etcdump free, a file under the doubled name is not looked at
    std::fs::rename(alone.join("WS01.etcdump"), alone.join("WS01.etcdump.etcdump")).unwrap();
    let doubled = std::fs::read(alone.join("WS01.etcdump.etcdump")).unwrap();
    assert_eq!(out(&done(&["--state", s(&t), "--list-filters"])), "", "not read");
    let said = out(&done(&["--state", s(&t)]));
    assert!(said.contains("Nothing is kept yet") && !said.contains("WS01.etcdump.etcdump"), "{said}");
    done(&["--state", s(&t), "--save-filter", "y", "--ui-filter", "paths"]);
    assert_eq!(names(&alone), ["WS01.etcdump", "WS01.etcdump.csv", "WS01.etcdump.etcdump"]);
    assert_eq!(out(&done(&["--state", s(&t), "--list-filters"])).lines().count(), 1, "y alone");
    assert_eq!(std::fs::read(alone.join("WS01.etcdump.etcdump")).unwrap(), doubled, "and not a byte of it changed");

    // a file that is of a timeline with no other name to go to is never written over
    let taken = folder("doubled_taken");
    let csv = timeline(&taken, "WS01.csv", 10);
    let tsv = timeline(&taken, "WS01.tsv", 10);
    done(&["--state", s(&csv), "--save-filter", "of the csv", "--ui-filter", "applications"]);
    let before = std::fs::read(taken.join("WS01.etcdump")).unwrap();
    let said = refused(&["--state", s(&tsv), "--save-filter", "of the tsv", "--ui-filter", "paths"], 1, OTHER);
    assert!(said.contains("Rename one of the two timelines"), "{said}");
    refused(&["--state", s(&tsv)], 1, OTHER);
    assert_eq!(std::fs::read(taken.join("WS01.etcdump")).unwrap(), before);
    assert_eq!(names(&taken), ["WS01.csv", "WS01.etcdump", "WS01.tsv"]);
    for dir in [d, alone, taken] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Held by the tests that start many processes writing one file: one of them at a time, so
/// that the processor they share does not make one wait for the file longer than the five
/// seconds a writer waits.
static MANY_PROCESSES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Several processes at once on one file, each adding one to a number hundreds of times,
/// each addition a whole run of the routine (lock, read, change, write beside, rename): a
/// writing lost would leave the sum short.
#[test]
fn several_processes_writing_the_file_of_a_case_at_once_lose_no_writing() {
    const PROCESSES: u64 = 6;
    const TIMES: u64 = 300;
    let _one_at_a_time = MANY_PROCESSES.lock().unwrap_or_else(|e| e.into_inner());
    let d = folder("lossless");
    std::fs::write(d.join("case.json"), "{}").unwrap();
    let host = d.join("processed").join("WS01").join("etcdump");
    std::fs::create_dir_all(&host).unwrap();
    let timelines = [host.join("WS01.csv"), host.join("SRV01.csv")];
    std::fs::write(d.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "unknown": {"deep": [1, {"x": 2}]}, "timelines": {"other.csv": {"faramir": {"k": [1]}}}}"#).unwrap();
    let exe = env!("CARGO_BIN_EXE_etcdump");
    let children: Vec<std::process::Child> = (0..PROCESSES)
        .map(|i| {
            // three processes a timeline; two of the three as etcdump, one as another tool
            let tool = if i % 3 == 2 { "masstin" } else { "etcdump" };
            let timeline = &timelines[(i % 2) as usize];
            Command::new(exe).args(["--state", s(timeline), "--state-add", &format!("{}:n:{}", tool, TIMES)]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
        })
        .collect();
    for child in children {
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success(), "{}{}", out(&o), err(&o));
        assert!(err(&o).contains(&format!("{} addition(s)", TIMES)), "{}", err(&o));
    }
    let v = json(&d.join("case.agentc00pr"));
    let mut sum = 0;
    for (slot, timeline) in [("processed/WS01/etcdump/WS01.csv", 0u64), ("processed/WS01/etcdump/SRV01.csv", 1)] {
        for tool in ["etcdump", "masstin"] {
            let writers = (0..PROCESSES).filter(|i| i % 2 == timeline && (i % 3 == 2) == (tool == "masstin")).count() as u64;
            assert_eq!(v["timelines"][slot][tool]["n"].as_u64().unwrap_or(0), writers * TIMES, "{slot} {tool}: {v}");
            sum += writers * TIMES;
        }
    }
    assert_eq!(sum, PROCESSES * TIMES, "every process counted");
    assert_eq!(v["rev"], PROCESSES * TIMES, "and the file counted every writing");
    assert_eq!(v["unknown"], serde_json::json!({"deep": [1, {"x": 2}]}));
    assert_eq!(v["timelines"]["other.csv"], serde_json::json!({"faramir": {"k": [1]}}));
    assert_eq!(names(&d), ["case.agentc00pr", "case.json", "processed"], "no lock file and no temporary file is left");
    assert_eq!(names(&host), Vec::<String>::new(), "and nothing next to the timelines");

    // one after the other, two tools and two timelines: the same sums on top
    for (tool, timeline) in [("etcdump", 0), ("masstin", 0), ("etcdump", 1), ("masstin", 1)] {
        done(&["--state", s(&timelines[timeline]), "--state-add", &format!("{tool}:n:5")]);
    }
    let after = json(&d.join("case.agentc00pr"));
    assert_eq!(after["rev"], PROCESSES * TIMES + 20);
    assert_eq!(after["timelines"]["processed/WS01/etcdump/WS01.csv"]["masstin"]["n"].as_u64().unwrap(), v["timelines"]["processed/WS01/etcdump/WS01.csv"]["masstin"]["n"].as_u64().unwrap() + 5);

    // outside a case the same routine writes etcdump's own file: four processes, one number
    let plain = folder("lossless_own");
    let timeline = plain.join("WS01.csv");
    let children: Vec<std::process::Child> = (0..4).map(|_| Command::new(exe).args(["--state", s(&timeline), "--state-add", &format!("etcdump:n:{}", TIMES)]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()).collect();
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(json(&plain.join("WS01.etcdump"))["n"], 4 * TIMES);
    assert_eq!(names(&plain), ["WS01.etcdump"]);
    // what --state-add is given wrong
    refused(&["--state", s(&timeline), "--state-add", "etcdump:n"], 2, OPTIONS);
    refused(&["--state", s(&timeline), "--state-add", "etcdump:n:many"], 2, OPTIONS);
    for dir in [d, plain] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

// ------------------------------------------------------------------ one place, and no other file

const UNREAD: &str = "ED871_STATE_UNREAD";

/// Every file under a folder with its bytes, to say that nothing in it changed.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// A folder with what a session leaves for `SRV01.csv`: the timeline and etcdump's own
/// file with a saved filter, how the window was left, the case the timeline was taken to
/// and a key of somebody else.
fn origin(tag: &str) -> PathBuf {
    let d = folder(tag);
    let csv = timeline(&d, "SRV01.csv", 40);
    done(&["-q", "--state", s(&csv), "--save-filter", "programs", "--ui-filter", "sh"]);
    let own = d.join("SRV01.etcdump");
    let mut v = json(&own);
    v["window"] = serde_json::json!({"view": "files", "filter": "paths", "row": {"file": "SRV01.csv", "record": 3, "key": 77}, "later": {"deep": [1, {"x": 2}]}});
    v["agentc00pr"] = serde_json::json!({"case": "/cases/of-the-original"});
    v["theirs"] = serde_json::json!([1, 2, 3]);
    std::fs::write(&own, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    d
}

/// A case of agentc00pr with the timeline of `origin` copied into it as agentc00pr copies
/// it: `processed/SRV01/etcdump/SRV01.etcdump.csv`, and nothing else.
fn case_with_copy(tag: &str, from: &Path) -> (PathBuf, PathBuf) {
    let case = folder(tag);
    std::fs::write(case.join("case.json"), r#"{"name": "example"}"#).unwrap();
    let tool = case.join("processed").join("SRV01").join("etcdump");
    std::fs::create_dir_all(&tool).unwrap();
    let csv = tool.join("SRV01.etcdump.csv");
    std::fs::copy(from.join("SRV01.csv"), &csv).unwrap();
    (case, csv)
}

const SLOT: &str = "processed/SRV01/etcdump/SRV01.etcdump.csv";

/// The places builds of before kept things in, next to the timeline `SRV01.etcdump.csv`
/// in `dir`, each with something a build that read it would have shown: the doubled name,
/// a per-timeline file of agentc00pr's with etcdump's part in it, and one that is not
/// JSON. `also_own` adds a `SRV01.etcdump`, the place of a timeline that is in no case,
/// for a timeline that is in one.
fn files_of_earlier_builds(dir: &Path, also_own: bool) -> Vec<PathBuf> {
    let part = r#"{"timeline": "SRV01.etcdump.csv", "window": {"view": "areas", "filter": "of-before"}, "filters": [{"name": "of before", "filter": "zsh"}]}"#;
    let mut files = vec![
        ("SRV01.etcdump.etcdump", part.to_string()),
        ("SRV01.etcdump.agentc00pr", format!(r#"{{"agentc00pr_file": 1, "etcdump": {part}, "masstin": {{"views": [1]}}}}"#)),
        ("SRV01.agentc00pr", "not json at all".to_string()),
    ];
    if also_own {
        files.push(("SRV01.etcdump", part.to_string()));
    }
    files
        .into_iter()
        .map(|(name, text)| {
            std::fs::write(dir.join(name), text).unwrap();
            dir.join(name)
        })
        .collect()
}

/// Everything that reads what is kept of `csv`, through the binary, finds nothing: no
/// filter, no part, no window left on another view. And what every run said named none of
/// the places of before.
fn nothing_of_before_is_read(csv: &Path, shot: &Path) {
    let mut said = String::new();
    let mut run = |args: &[&str], exit: i32, code: &str| -> String {
        let o = trail(args);
        let text = format!("{}{}", out(&o), err(&o));
        assert_eq!(o.status.code(), Some(exit), "{args:?}\n{text}");
        assert!(text.contains(code), "{args:?} should say {code}:\n{text}");
        said.push_str(&text);
        out(&o)
    };
    assert!(run(&["--state", s(csv)], 0, "Nothing is kept yet").starts_with("Kept in: "));
    run(&["--state", s(csv), "--state-part", "all"], 2, PART);
    run(&["--state", s(csv), "--state-part", "window"], 2, PART);
    assert_eq!(run(&["--state", s(csv), "--list-filters"], 0, ""), "");
    run(&["-q", "--ui-timeline", s(csv), "--use-filter", "of before", "--filter-out", "-"], 2, NOT_FOUND);
    run(&["--state", s(csv), "--rename-filter", "of before=mine"], 2, NOT_FOUND);
    run(&["--state", s(csv), "--delete-filter", "of before"], 2, NOT_FOUND);
    let rows = run(&["-q", "--ui-timeline", s(csv), "--filter-out", "-"], 0, HEADER);
    assert_eq!(rows.lines().count(), 41, "every row: no filter of before is put back");
    // a picture of the window, which is all of the window a test may open
    if etcdump::desk::has_window() {
        run(&["--ui", "--ui-timeline", s(csv), "--ui-renderer", "picture", "--ui-shot", s(shot), "--ui-shot-after", "0"], 0, "");
        assert!(shot.is_file());
        std::fs::remove_file(shot).unwrap();
    }
    for name in ["SRV01.etcdump.agentc00pr", "SRV01.etcdump.etcdump", "SRV01.agentc00pr", "of-before", "zsh"] {
        assert!(!said.contains(name), "`{name}` is said:\n{said}");
    }
}

#[test]
fn files_of_earlier_builds_next_to_a_timeline_outside_a_case_are_not_looked_at() {
    let shots = folder("earlier_plain_shots");
    let d = folder("earlier_plain");
    let csv = timeline(&d, "SRV01.etcdump.csv", 40);
    // nothing is kept of the timeline in its one place; the places of before all hold something
    let others = files_of_earlier_builds(&d, false);
    let before = snapshot(&d);
    assert_eq!(names(&d), ["SRV01.agentc00pr", "SRV01.etcdump.agentc00pr", "SRV01.etcdump.csv", "SRV01.etcdump.etcdump"]);
    nothing_of_before_is_read(&csv, &shots.join("shot.png"));
    assert_eq!(snapshot(&d), before, "reading made nothing, moved nothing and changed nothing");
    // a writing goes to BASE.etcdump, with nothing of theirs in it
    done(&["-q", "--state", s(&csv), "--save-filter", "mine", "--ui-filter", "paths"]);
    let own = json(&d.join("SRV01.etcdump"));
    assert_eq!(own.as_object().unwrap().keys().map(|k| k.as_str()).collect::<Vec<_>>(), ["filters", "timeline"], "{own}");
    assert_eq!((own["timeline"].as_str(), own["filters"].as_array().unwrap().len(), own["filters"][0]["name"].as_str()), (Some("SRV01.etcdump.csv"), 1, Some("mine")));
    assert!(out(&done(&["--state", s(&csv), "--list-filters"])).starts_with("mine\t"));
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.contains("1 saved filter(s): mine") && !said.contains("of before") && !said.contains("SRV01.etcdump.etcdump"), "{said}");
    // a mark written into the timeline, and a filter renamed and deleted: still the one file
    done(&["-q", "--state", s(&csv), "--rename-filter", "mine=ours"]);
    done(&["-q", "--state", s(&csv), "--delete-filter", "ours"]);
    for (path, bytes) in &before {
        if others.contains(path) {
            assert_eq!(&std::fs::read(path).unwrap(), bytes, "{} is byte for byte as it was", path.display());
        }
    }
    assert_eq!(names(&d), ["SRV01.agentc00pr", "SRV01.etcdump", "SRV01.etcdump.agentc00pr", "SRV01.etcdump.csv", "SRV01.etcdump.etcdump"], "one file made");
    for dir in [d, shots] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn files_of_earlier_builds_next_to_a_timeline_of_a_case_are_not_looked_at() {
    let shots = folder("earlier_case_shots");
    let case = folder("earlier_case");
    std::fs::write(case.join("case.json"), r#"{"name": "example"}"#).unwrap();
    let tool = case.join("processed").join("SRV01").join("etcdump");
    std::fs::create_dir_all(&tool).unwrap();
    let csv = timeline(&tool, "SRV01.etcdump.csv", 40);
    // nothing is kept in the case; next to the timeline, every place of before holds something
    let others = files_of_earlier_builds(&tool, true);
    assert_eq!(others.len(), 4);
    let before = snapshot(&case);
    nothing_of_before_is_read(&csv, &shots.join("shot.png"));
    assert_eq!(snapshot(&case), before, "reading made nothing, moved nothing and changed nothing");
    assert_eq!(names(&case), ["case.json", "processed"]);
    // a writing goes to case.agentc00pr, with nothing of theirs in it, and no cache is made
    done(&["-q", "--state", s(&csv), "--save-filter", "mine", "--ui-filter", "paths"]);
    assert_eq!(names(&case), ["case.agentc00pr", "case.json", "processed"]);
    let mine = json(&case.join("case.agentc00pr"))["timelines"][SLOT]["etcdump"].clone();
    assert_eq!(mine.as_object().unwrap().keys().map(|k| k.as_str()).collect::<Vec<_>>(), ["filters", "timeline"], "{mine}");
    assert_eq!((mine["filters"].as_array().unwrap().len(), mine["filters"][0]["name"].as_str()), (1, Some("mine")));
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.contains("1 saved filter(s): mine") && !said.contains("of before"), "{said}");
    let after = snapshot(&tool);
    assert_eq!(after.len(), 5, "next to the timeline: itself and the four that were there");
    for (path, bytes) in &before {
        if others.contains(path) {
            assert_eq!(&std::fs::read(path).unwrap(), bytes, "{} is byte for byte as it was", path.display());
        }
    }
    for dir in [case, shots] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_part_this_etcdump_does_not_read_is_said_left_as_found_and_every_later_writing_keeps_it() {
    let old = origin("unread_origin");
    // as a later etcdump could leave it: a span and a saved filter of a kind this one does not know
    let newer = serde_json::json!({"timeline": "SRV01.csv", "window": {"filter": "paths", "span": "decade", "group_order": "alphabet", "widths": {"size": "wide", "path": 400}, "quick": {"states": ["live", "archived"], "users": ["bob"]}}, "filters": [{"name": "new kind", "filter": {"all": ["x"]}}, {"name": "programs", "filter": "sh"}]});
    let found = newer["window"].clone();
    for inside in [true, false] {
        let (d, csv, home) = if inside {
            let (case, csv) = case_with_copy("unread_case", &old);
            let mut newer = newer.clone();
            newer["timeline"] = serde_json::json!("SRV01.etcdump.csv");
            std::fs::write(case.join("case.agentc00pr"), serde_json::json!({"agentc00pr_file": 2, "timelines": {SLOT: {"etcdump": newer}}}).to_string()).unwrap();
            (case.clone(), csv, case.join("case.agentc00pr"))
        } else {
            let d = folder("unread_plain");
            std::fs::copy(old.join("SRV01.csv"), d.join("SRV01.csv")).unwrap();
            std::fs::write(d.join("SRV01.etcdump"), newer.to_string()).unwrap();
            (d.clone(), d.join("SRV01.csv"), d.join("SRV01.etcdump"))
        };
        let mine = |v: &serde_json::Value| if inside { v["timelines"][SLOT]["etcdump"].clone() } else { v.clone() };
        // --state says which parts, with the code, and still ends with 0: the rest is in use
        let bytes = std::fs::read(&home).unwrap();
        let o = done(&["--state", s(&csv)]);
        let said = out(&o);
        assert!(said.contains(&format!("{UNREAD}: 5 parts")) && said.contains("`window.span`, `window.group_order`, `window.widths.size`, `window.quick.states`, `filters[0]`") && said.contains("written back as found"), "{said}");
        assert_eq!(said.matches(UNREAD).count(), 1, "said once: {said}");
        assert_eq!(out(&done(&["--state", s(&csv), "--list-filters"])), "programs\tsh\t\t\n", "the filter that reads is listed");
        let rows = out(&done(&["-q", "--ui-timeline", s(&csv), "--use-filter", "programs", "--filter-out", "-"]));
        assert_eq!(rows.lines().count(), 15, "and used");
        assert_eq!(std::fs::read(&home).unwrap(), bytes, "reading writes nothing");
        // later writings of this etcdump leave the parts it does not read exactly as found
        done(&["-q", "--state", s(&csv), "--save-filter", "share", "--ui-filter", "paths"]);
        done(&["-q", "--state", s(&csv), "--rename-filter", "programs=executables"]);
        done(&["-q", "--state", s(&csv), "--delete-filter", "share"]);
        let said = refused(&["--state", s(&csv), "--save-filter", "New Kind", "--ui-filter", "x"], 1, UNREAD);
        assert!(said.contains("not written over"), "{said}");
        refused(&["--state", s(&csv), "--rename-filter", "new kind=mine"], 1, UNREAD);
        let after = mine(&json(&home));
        assert_eq!(after["window"], found, "as found");
        assert_eq!(after["filters"], serde_json::json!([{"name": "new kind", "filter": {"all": ["x"]}}, {"name": "executables", "filter": "sh"}]));
        // a picture of the window opens on it and writes nothing
        let bytes = std::fs::read(&home).unwrap();
        let shot = old.join(format!("shot{inside}.png"));
        let o = trail(&["--ui", "--ui-timeline", s(&csv), "--ui-renderer", "picture", "--ui-shot", s(&shot), "--ui-shot-after", "0"]);
        if etcdump::desk::has_window() {
            assert!(o.status.success() && shot.is_file(), "{}", err(&o));
            assert_eq!(std::fs::read(&home).unwrap(), bytes);
        }
        let _ = std::fs::remove_dir_all(d);
    }
    // what is kept under `filters` is not a list at all: nothing is saved into it, not a byte changes
    let d = folder("unread_whole");
    let csv = timeline(&d, "WS01.csv", 10);
    std::fs::write(d.join("WS01.etcdump"), r#"{"timeline": "WS01.csv", "filters": {"by_name": {}}, "window": "compact"}"#).unwrap();
    let bytes = std::fs::read(d.join("WS01.etcdump")).unwrap();
    refused(&["--state", s(&csv), "--save-filter", "x", "--ui-filter", "temp"], 1, UNREAD);
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.contains("`window`, `filters`"), "{said}");
    assert_eq!(std::fs::read(d.join("WS01.etcdump")).unwrap(), bytes);
    for dir in [old, d] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// What the brief of the port asks of the real binary: a word a later etcdump added and a
/// key nobody knows, planted under `window`, are there after a `--save-filter`.
#[test]
fn a_span_of_a_later_version_and_an_unknown_key_under_window_survive_a_later_save_filter() {
    for inside in [false, true] {
        let d = folder(if inside { "planted_case" } else { "planted_plain" });
        let dir = if inside {
            std::fs::write(d.join("case.json"), "{}").unwrap();
            let tool = d.join("processed").join("WS01").join("etcdump");
            std::fs::create_dir_all(&tool).unwrap();
            tool
        } else {
            d.clone()
        };
        let csv = timeline(&dir, "WS01.csv", 12);
        done(&["-q", "--state", s(&csv), "--save-filter", "first", "--ui-filter", "applications"]);
        let home = if inside { d.join("case.agentc00pr") } else { d.join("WS01.etcdump") };
        let mut v = json(&home);
        let window = serde_json::json!({"span": "decade", "view": "areas", "of_a_later_version": {"deep": [1, {"x": 2}]}});
        if inside {
            v["timelines"]["processed/WS01/etcdump/WS01.csv"]["etcdump"]["window"] = window.clone();
        } else {
            v["window"] = window.clone();
        }
        std::fs::write(&home, v.to_string()).unwrap();
        done(&["-q", "--state", s(&csv), "--save-filter", "second", "--ui-filter", "paths"]);
        let after = json(&home);
        let mine = if inside { after["timelines"]["processed/WS01/etcdump/WS01.csv"]["etcdump"].clone() } else { after.clone() };
        assert_eq!(mine["window"], window, "as planted");
        assert_eq!(mine["filters"].as_array().unwrap().len(), 2);
        let said = out(&done(&["--state", s(&csv)]));
        assert!(said.contains(&format!("{UNREAD}: 1 part")) && said.contains("`window.span`") && !said.contains("of_a_later_version`"), "an unknown key is nobody's to name: {said}");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The options that took in the files of earlier builds are not options any more.
#[test]
fn the_options_that_took_files_of_earlier_builds_in_are_refused() {
    let d = folder("no_adopt");
    let t = timeline(&d, "WS01.csv", 10);
    let given = d.join("x.etcdump");
    std::fs::write(&given, r#"{"timeline": "x.csv", "filters": [{"name": "theirs", "filter": "paths"}]}"#).unwrap();
    for args in [vec!["--state", s(&t), "--state-adopt", s(&given)], vec!["--state", s(&t), "--state-adopt", s(&given), "--state-json"], vec!["--state", s(&t), "--state-json"], vec!["--state-adopt", s(&given)], vec!["--state", s(&t), "--state-part", "all", "--state-json"]] {
        let o = trail(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", err(&o));
        assert!(err(&o).contains("unexpected argument '--state-") && out(&o).is_empty(), "{args:?}: {}", err(&o));
    }
    assert_eq!(names(&d), ["WS01.csv", "x.etcdump"], "nothing was taken");
    let help = out(&done(&["--help"]));
    for word in ["--state-adopt", "--state-json", "adopt", "ED862", "ED872", "ED873", "ED874", "ED875"] {
        assert!(!help.contains(word), "--help still says {word}");
    }
    for code in ["ED862", "ED872", "ED873", "ED874", "ED875"] {
        let o = trail(&["--explain", code]);
        assert!(!o.status.success() && !out(&o).contains("STATE_ADOPT"), "{code} is still explained: {}{}", out(&o), err(&o));
    }
    assert!(!out(&done(&["--codes"])).contains("STATE_ADOPT"));
    let _ = std::fs::remove_dir_all(d);
}

/// Several processes saving filters of a timeline of a case and other writers of the same
/// file, all at once: no addition of the writers is lost and every filter is there.
#[test]
fn filters_saved_at_the_same_time_as_other_writers_are_all_there_and_no_writing_is_lost() {
    const SAVERS: usize = 5;
    const WRITERS: u64 = 4;
    const TIMES: u64 = 150;
    let _one_at_a_time = MANY_PROCESSES.lock().unwrap_or_else(|e| e.into_inner());
    let old = origin("race_origin");
    let (case, csv) = case_with_copy("race_case", &old);
    std::fs::write(case.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "unknown": {"deep": [1, {"x": 2}]}, "timelines": {"other.csv": {"faramir": {"k": [1]}}}}"#).unwrap();
    let before = snapshot(&old);
    let exe = env!("CARGO_BIN_EXE_etcdump");
    let writers: Vec<std::process::Child> = (0..WRITERS)
        .map(|i| {
            // two as etcdump on the timeline the filters are saved for, two as another tool
            let tool = if i % 2 == 0 { "etcdump" } else { "masstin" };
            Command::new(exe).args(["--state", s(&csv), "--state-add", &format!("{}:n:{}", tool, TIMES)]).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap()
        })
        .collect();
    let savers: Vec<std::process::Child> = (0..SAVERS).map(|i| Command::new(exe).args(["--state", s(&csv), "--save-filter", &format!("filter {i}"), "--ui-filter", &format!("tool000{i}")]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()).collect();
    for child in savers {
        let o = child.wait_with_output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    }
    for child in writers {
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success(), "{}", err(&o));
    }
    let whole = json(&case.join("case.agentc00pr"));
    let slot = &whole["timelines"][SLOT];
    assert_eq!(slot["etcdump"]["n"], 2 * TIMES, "no addition of etcdump's writers was lost: {whole}");
    assert_eq!(slot["masstin"]["n"], 2 * TIMES, "nor of the other tool's");
    let mut saved: Vec<String> = slot["etcdump"]["filters"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect();
    saved.sort();
    assert_eq!(saved, (0..SAVERS).map(|i| format!("filter {i}")).collect::<Vec<_>>(), "every filter saved is there: {whole}");
    assert_eq!(whole["rev"], WRITERS * TIMES + SAVERS as u64, "every addition a writing, and every filter one");
    assert_eq!(whole["unknown"], serde_json::json!({"deep": [1, {"x": 2}]}));
    assert_eq!(whole["timelines"]["other.csv"], serde_json::json!({"faramir": {"k": [1]}}));
    assert_eq!(names(&case), ["case.agentc00pr", "case.json", "processed"], "no lock file, no temporary file and no cache is left");
    assert_eq!(names(csv.parent().unwrap()), ["SRV01.etcdump.csv"]);
    assert_eq!(snapshot(&old), before, "the folder the timeline was copied from is as it was");
    for dir in [old, case] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_help_explains_every_option_of_what_is_remembered() {
    let help = out(&done(&["--help"]));
    assert!(help.contains("What is remembered of a timeline:"), "{help}");
    assert!(!help.contains("--state-add"), "the option of the tests is not shown");
    for option in ["--state <CSV>", "--state-part <NAME>", "--state-out <FILE>", "--list-filters", "--save-filter <NAME>", "--rename-filter <OLD=NEW>", "--delete-filter <NAME>", "--use-filter <NAME>", "--ui-motion", "--ui-fresh"] {
        let at = help.find(&format!("      {option}\n")).unwrap_or_else(|| panic!("--help does not have {option}"));
        // its text: the lines up to the next option
        let text: String = help[at..].lines().skip(1).take_while(|l| !l.trim().is_empty()).collect::<Vec<_>>().join(" ");
        assert!(text.split_whitespace().count() >= 10, "{option} is explained in a few words only: {text}");
    }
    assert!(help.contains("ED730 to ED879"), "the range of the codes");
    // the short help names them too
    let short = out(&done(&["-h"]));
    for option in ["--state", "--state-part", "--state-out", "--list-filters", "--save-filter", "--rename-filter", "--delete-filter", "--use-filter", "--ui-fresh", "--ui-motion"] {
        assert!(short.contains(option), "-h does not name {option}");
    }
}
