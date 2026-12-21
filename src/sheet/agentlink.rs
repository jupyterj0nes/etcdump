//! Both ways with agentc00pr, the case workbench of the family. A row is named the same way
//! in both directions, with six fields between commas, as the other tools of the family
//! name theirs. For a row of a configuration timeline those are `timestamp`, `path`, `key`,
//! `computer`, `artifact` and `detail` (`TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL`): when the
//! file (or the item) changed, which file, which item of it, on which machine, which area
//! and how it was obtained (`etc:cron:deleted`), and the value with its line number. An
//! empty field is not asked about; the detail is everything after the fifth comma, commas
//! and all. The detail ends in ` | line=N | file_modified=...`, so two items of one file
//! with the same key (two `auth` lines of a PAM file) are still two names.
//!
//! agentc00pr reads the same six out of its own columns: Time, SrcComputer (`path`),
//! SrcIp (`key`), Host (`computer`), Artifact (`artifact`) and Detail (`detail`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::table::{Col, Row, Table};
use crate::sheet::err::{ErrorCode, Result, SheetError};

/// The most rows handed to agentc00pr at once.
pub const MOST_ROWS: usize = 2000;

/// A row named from outside (`--ui-event`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Named {
    /// The time, to the precision it was given with: the second, and when digits follow
    /// it, how many and which.
    pub time: Option<(i64, u32, u32)>,
    /// The path of the file from the root; empty asks for any.
    pub path: String,
    /// The key of the item; empty asks for any.
    pub key: String,
    pub host: String,
    pub artifact: String,
    /// The detail of the row, whole.
    pub data: String,
}

fn short_host(h: &str) -> String {
    if h.parse::<std::net::IpAddr>().is_ok() {
        return h.to_string();
    }
    h.split('.').next().unwrap_or(h).to_ascii_lowercase()
}

/// A cell as it was in the evidence: a tool that rewrites a timeline for a spreadsheet puts
/// a `'` before a text that starts like a formula, so the spreadsheet shows it and does
/// not run it. That `'` is of the file, and agentc00pr names a row without it.
pub fn as_in_evidence(s: &str) -> &str {
    match s.strip_prefix('\'') {
        Some(rest) if rest.trim_start_matches('\'').starts_with(['=', '+', '-', '@', '\t', '\r']) => rest,
        _ => s,
    }
}

/// `2026-11-03 09:14:31[.fff]` (a `T` and a `Z` allowed): the second, how many digits follow
/// it (0 to 9) and their value.
fn named_time(text: &str) -> Option<(i64, u32, u32)> {
    let t = text.trim().trim_end_matches('Z');
    let (whole, frac) = t.split_once('.').unwrap_or((t, ""));
    let (secs, _) = super::table::parse_iso(whole.as_bytes())?;
    if !frac.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let digits = frac.len().min(9) as u32;
    let value = frac[..digits as usize].parse::<u32>().unwrap_or(0);
    Some((secs, digits, value))
}

impl Named {
    /// A line as agentc00pr writes it. `Ok(None)` for a blank line or a `#` comment.
    pub fn parse(text: &str) -> Result<Option<Named>> {
        let text = text.trim_end_matches(['\r', '\n']).trim_start();
        if text.trim().is_empty() || text.starts_with('#') {
            return Ok(None);
        }
        let mut it = text.splitn(6, ',');
        let mut next = || it.next().unwrap_or("").trim().to_string();
        let time_text = next();
        let time = if time_text.is_empty() {
            None
        } else {
            Some(named_time(&time_text).ok_or_else(|| SheetError::filter(ErrorCode::FilterBadEvent, text, format!("'{time_text}' is not a time (YYYY-MM-DD HH:MM:SS[.ffffff], UTC)")))?)
        };
        let n = Named { time, path: next(), key: next(), host: next(), artifact: next(), data: next() };
        if n == Named::default() {
            return Err(SheetError::filter(ErrorCode::FilterBadEvent, text, "every field is empty: TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL names a row by at least one of them"));
        }
        Ok(Some(n))
    }

    pub fn matches(&self, t: &Table, r: &Row) -> bool {
        if let Some((secs, digits, value)) = self.time {
            // to the precision given: a whole second is that second, digits that instant
            if r.secs != secs || (digits > 0 && r.nanos / 10u32.pow(9 - digits) != value) {
                return false;
            }
        }
        // a path and a key are compared as they are written: Linux tells capital letters apart
        let same = |cell: &str, named: &str| named.is_empty() || cell.trim() == named || as_in_evidence(cell.trim()) == named;
        if !same(t.name(r), &self.path) || !same(t.value(r), &self.key) {
            return false;
        }
        // a loose file gives its rows the name of its folder, or none: a row with no
        // computer of its own cannot contradict the one agentc00pr gave its evidence
        let host = t.sym_text(r, Col::Computer);
        if !self.host.is_empty() && !host.is_empty() && short_host(as_in_evidence(host)) != short_host(&self.host) {
            return false;
        }
        if !self.artifact.is_empty() && !t.sym_text(r, Col::Artifact).eq_ignore_ascii_case(&self.artifact) {
            return false;
        }
        if self.data.is_empty() {
            return true;
        }
        let data = t.detail(r).trim();
        data == self.data || as_in_evidence(data) == self.data
    }
}

/// The rows named on the command line and in a file, one a line.
pub fn named(events: &[String], file: Option<&Path>) -> Result<Vec<Named>> {
    let mut out = Vec::new();
    for e in events {
        match Named::parse(e)? {
            Some(n) => out.push(n),
            None => return Err(SheetError::filter(ErrorCode::FilterBadEvent, e, "names no row")),
        }
    }
    if let Some(f) = file {
        let text = std::fs::read_to_string(f).map_err(|e| SheetError::filter(ErrorCode::FilterEventsFile, &f.display().to_string(), format!("the file of rows cannot be read ({e})")))?;
        for line in text.lines() {
            out.extend(Named::parse(line)?);
        }
    }
    Ok(out)
}

/// A row as agentc00pr is told of it.
pub fn event_of_row(t: &Table, r: &Row) -> String {
    // a field with a comma would shift the ones after it
    let clean = |s: &str| if s.contains([',', '\n', '\r']) { String::new() } else { as_in_evidence(s.trim()).to_string() };
    // agentc00pr holds a time to the microsecond
    let time = if !r.has_time() {
        String::new()
    } else if r.nanos == 0 {
        super::table::fmt_time(r.secs, 0, 0)
    } else {
        super::table::fmt_time(r.secs, r.nanos, 6)
    };
    let data = t.detail(r);
    let data = if data.contains(['\n', '\r']) { "" } else { as_in_evidence(data.trim()) };
    format!("{},{},{},{},{},{}", time, clean(t.name(r)), clean(t.value(r)), clean(t.sym_text(r, Col::Computer)), clean(t.sym_text(r, Col::Artifact)), data)
}

/// A path as two ways of writing it compare: absolute, `/` between its parts, no case.
fn norm(path: &str) -> String {
    let p = Path::new(path);
    let whole = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf()) };
    // the part that exists is compared as the system names it, whichever link it was
    // reached through; what does not exist yet keeps its name under it
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut at = whole.clone();
    let whole = loop {
        if let Ok(real) = std::fs::canonicalize(&at) {
            break rest.iter().rev().fold(real, |p, part| p.join(part));
        }
        match (at.file_name().map(|n| n.to_os_string()), at.parent().map(|p| p.to_path_buf())) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                at = parent;
            }
            _ => break whole,
        }
    };
    whole.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Whether the case of agentc00pr in this folder already has this timeline: it lies under
/// the folder of the case (what agentc00pr's own runs wrote), or the case names it among
/// its evidence.
pub fn in_case(folder: &str, timeline: &Path) -> bool {
    let want = norm(&timeline.to_string_lossy());
    if want.starts_with(&format!("{}/", norm(folder))) {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(Path::new(folder).join("case.json")) else { return false };
    let Ok(case) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    case.get("evidence").and_then(|e| e.as_array()).is_some_and(|evidence| {
        evidence.iter().any(|e| ["original_path", "hunted_copy"].iter().any(|key| e.get(*key).and_then(|p| p.as_str()).is_some_and(|p| !p.is_empty() && norm(p) == want)))
    })
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "agentc00pr.exe"
    } else {
        "agentc00pr"
    }
}

/// agentc00pr: where it said it is when it opened this window, then next to etcdump, then
/// on the PATH.
pub fn find_exe() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("AGENTC00PR_EXE").map(PathBuf::from).filter(|p| p.is_file()) {
        return Ok(p);
    }
    if let Some(p) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(exe_name()))).filter(|p| p.is_file()) {
        return Ok(p);
    }
    std::env::var_os("PATH")
        .and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(exe_name())).find(|p| p.is_file()))
        .ok_or_else(|| SheetError::agent(ErrorCode::AgentNotFound, "agentc00pr was not found next to etcdump nor on the PATH (the variable AGENTC00PR_EXE names it otherwise)"))
}

/// The case of agentc00pr this window was opened from, when it was.
pub fn opened_from() -> Option<String> {
    std::env::var("AGENTC00PR_CASE").ok().filter(|c| Path::new(c).join("case.json").is_file())
}

fn hidden(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// A line of `agentc00pr --cases`: `name   folder  ·  2 evidence, …`.
pub fn parse_case_line(line: &str) -> Option<(String, String)> {
    let line = line.split('·').next().unwrap_or(line).trim_end();
    let (name, folder) = line.split_once("  ")?;
    let (name, folder) = (name.trim(), folder.trim());
    (!name.is_empty() && !folder.is_empty()).then(|| (name.to_string(), folder.to_string()))
}

/// The last line agentc00pr said that says something.
fn last_line(said: &str) -> Option<&str> {
    said.lines().rev().map(str::trim).find(|l| !l.is_empty())
}

/// The cases agentc00pr has: name and folder.
pub fn cases(exe: &Path) -> Result<Vec<(String, String)>> {
    let out = hidden(exe).arg("--cases").output().map_err(|e| SheetError::agent(ErrorCode::AgentStartFailed, format!("{} could not be started: {e}", exe.display())))?;
    if !out.status.success() {
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        return Err(SheetError::agent(ErrorCode::AgentCasesFailed, format!("it could not list its cases: {}", last_line(&said).unwrap_or("it ended without saying why"))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).lines().filter_map(parse_case_line).collect())
}

/// The arguments that take timelines into a case of agentc00pr.
pub fn add_args(folder: &str, new_name: Option<&str>, timelines: &[PathBuf]) -> Vec<String> {
    let mut a = vec!["--case".to_string(), folder.to_string()];
    if let Some(n) = new_name {
        a.push("--new-case".to_string());
        a.push(n.to_string());
    }
    for t in timelines {
        a.push("--add".to_string());
        a.push(t.to_string_lossy().to_string());
    }
    a.push("--scan".to_string());
    a
}

/// Takes the timelines into the case; an error carries what agentc00pr said.
pub fn add(exe: &Path, folder: &str, new_name: Option<&str>, timelines: &[PathBuf]) -> Result<()> {
    let out = hidden(exe).args(add_args(folder, new_name, timelines)).output().map_err(|e| SheetError::agent(ErrorCode::AgentStartFailed, format!("{} could not be started: {e}", exe.display())))?;
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if said.contains("being processed by the window") {
        return Err(SheetError::agent(ErrorCode::AgentCaseOpenElsewhere, "that case is open in a window of agentc00pr, which is the one that saves it: add the timeline from there, or close it and try again"));
    }
    if !out.status.success() {
        return Err(SheetError::agent(ErrorCode::AgentRefused, format!("it did not take the timeline: {}", last_line(&said).unwrap_or("it ended without saying why"))));
    }
    Ok(())
}

/// The start of the name of a file of rows written for agentc00pr.
const EVENTS_FILE: &str = "etcdump-events-";

/// Opens agentc00pr's window on the case, on these rows alone when any are given. The rows
/// go in a file in `dir` (the temporary folder), which agentc00pr reads as it starts: its
/// path comes back, for the window to remove it once it has been read (`remove_events`).
pub fn open(exe: &Path, folder: &str, events: &[String], dir: &Path) -> Result<Option<PathBuf>> {
    if events.len() > MOST_ROWS {
        return Err(SheetError::agent(ErrorCode::AgentTooManyRows, format!("{} rows at once; agentc00pr is handed {} at most: narrow them, or take the whole timeline", events.len(), MOST_ROWS)));
    }
    let mut cmd = hidden(exe);
    cmd.args(["--case", folder, "--panel", "investigate", "--load-all"]);
    let mut file = None;
    if !events.is_empty() {
        let f = dir.join(format!("{}{}-{}.txt", EVENTS_FILE, std::process::id(), chrono::Utc::now().timestamp_millis()));
        std::fs::write(&f, events.join("\n")).map_err(|e| SheetError::agent(ErrorCode::AgentEventsWrite, format!("the rows could not be written for it ({}: {e})", f.display())))?;
        cmd.arg("--events-file").arg(&f);
        file = Some(f);
    }
    match cmd.stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(_) => Ok(file),
        Err(e) => {
            // nobody will read it
            if let Some(f) = file {
                let _ = std::fs::remove_file(f);
            }
            Err(SheetError::agent(ErrorCode::AgentStartFailed, format!("{} could not be started: {e}", exe.display())))
        }
    }
}

/// `--to-agentc00pr`: takes timelines to a case of agentc00pr and opens its window on it,
/// with no window of etcdump. `folder` is a case of agentc00pr or a folder where one is
/// made (named `name`, or as the folder). What was done comes back in words.
pub fn take(folder: &str, name: Option<&str>, timelines: &[PathBuf]) -> Result<String> {
    if timelines.is_empty() {
        return Err(SheetError::table(ErrorCode::TableNoneGiven, Path::new(folder), "--to-agentc00pr takes the timelines given with --ui-timeline, and none was given"));
    }
    let mut whole = Vec::new();
    for t in timelines {
        if !t.is_file() {
            return Err(SheetError::agent(ErrorCode::AgentTimelineMissing, format!("{}: no such timeline", t.display())));
        }
        // what goes into a case is a timeline of etcdump, not whatever file was named
        super::table::check_file(t)?;
        whole.push(std::fs::canonicalize(t).unwrap_or_else(|_| t.clone()));
    }
    let folder_path = Path::new(folder);
    let folder_abs = if folder_path.is_absolute() { folder_path.to_path_buf() } else { std::env::current_dir().map(|d| d.join(folder_path)).unwrap_or_else(|_| folder_path.to_path_buf()) };
    if folder_abs.is_file() {
        return Err(SheetError::agent(ErrorCode::AgentFolderIsFile, format!("{} is a file: a case of agentc00pr is a folder", folder_abs.display())));
    }
    let exe = find_exe()?;
    let folder = folder_abs.to_string_lossy().to_string();
    let is_case = folder_abs.join("case.json").is_file();
    let new_name = if is_case {
        None
    } else {
        let given = name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
        Some(given.or_else(|| folder_abs.file_name().map(|n| n.to_string_lossy().to_string())).ok_or_else(|| SheetError::agent(ErrorCode::AgentCaseName, format!("{folder}: a new case needs a name (--agentc00pr-name)")))?)
    };
    let missing: Vec<PathBuf> = whole.iter().filter(|t| !in_case(&folder, t)).cloned().collect();
    if !missing.is_empty() || new_name.is_some() {
        add(&exe, &folder, new_name.as_deref(), &missing)?;
    }
    open(&exe, &folder, &[], &std::env::temp_dir())?;
    Ok(match (&new_name, missing.len()) {
        (Some(n), added) => format!("agentc00pr: case \"{n}\" made in {folder} with {added} timeline(s); its window opens on it"),
        (None, 0) => format!("agentc00pr: the case in {folder} already has the timeline(s); its window opens on it"),
        (None, added) => format!("agentc00pr: {added} timeline(s) added to the case in {folder}; its window opens on it"),
    })
}

/// How long a file of rows is left for agentc00pr to read as it starts.
pub const EVENTS_KEPT: std::time::Duration = std::time::Duration::from_secs(120);

/// Removes the files of rows in `dir` that were written longer ago than `kept`: they hold
/// paths of the evidence, and agentc00pr read them when it started. Says how many were
/// removed. Files of any window: one that was ended before it could clean leaves its own.
pub fn remove_events(dir: &Path, kept: std::time::Duration) -> usize {
    let mut removed = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with(EVENTS_FILE) || !name.ends_with(".txt") {
            continue;
        }
        let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a >= kept) && std::fs::remove_file(e.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::*;
    use super::*;

    const JOB: &str = "* * * * * root /tmp/.s, twice | line=1 | file_modified=2026-11-03T09:14:31.250000Z";

    fn table(d: &Path) -> Table {
        let mut b = format!("{}\n", header());
        b.push_str(&row("2026-11-03T09:14:31.250000Z", &R { computer: "WS01.corp.test", artifact: "etc:cron:vss", state: "vss", area: "cron", user: "root", path: "etc/cron.d/Sync", key: "job", detail: JOB, ..Default::default() }));
        b.push('\n');
        b.push_str(&row("2026-11-03T09:14:31.000000Z", &R { computer: "", artifact: "etc:shell", area: "shell", user: "ann", path: "home/ann/.bashrc", key: "alias", detail: "'-rf /srv/share", ..Default::default() }));
        b.push('\n');
        read(&[write(d, "t.csv", &b)])
    }

    #[test]
    fn a_row_told_to_agentc00pr_names_itself_back() {
        let d = dir("named");
        let t = table(&d);
        let line = event_of_row(&t, &t.rows[1]);
        assert_eq!(line, format!("2026-11-03 09:14:31.250000,etc/cron.d/Sync,job,WS01.corp.test,etc:cron:vss,{JOB}"));
        let n = Named::parse(&line).unwrap().unwrap();
        assert_eq!(n.data, JOB, "the detail keeps its commas");
        assert_eq!((n.path.as_str(), n.key.as_str(), n.host.as_str(), n.artifact.as_str()), ("etc/cron.d/Sync", "job", "WS01.corp.test", "etc:cron:vss"));
        assert!(n.matches(&t, &t.rows[1]) && !n.matches(&t, &t.rows[0]));
        // a `'` put before a text that starts like a formula is not of the text
        let line = event_of_row(&t, &t.rows[0]);
        assert_eq!(line, "2026-11-03 09:14:31,home/ann/.bashrc,alias,,etc:shell,-rf /srv/share");
        let n = Named::parse(&line).unwrap().unwrap();
        assert!(n.matches(&t, &t.rows[0]) && !n.matches(&t, &t.rows[1]));
        assert!(Named::parse(",,,,,'-rf /srv/share").unwrap().unwrap().matches(&t, &t.rows[0]), "named as the file has it, too");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_empty_field_is_not_asked_about_and_time_is_as_precise_as_given() {
        let d = dir("precise");
        let t = table(&d);
        let ok = |s: &str, row: usize| Named::parse(s).unwrap().unwrap().matches(&t, &t.rows[row]);
        assert!(ok("2026-11-03 09:14:31,,,WS01", 1), "a whole second, the short host");
        assert!(ok("2026-11-03T09:14:31.25Z,,,ws01.corp.test", 1));
        assert!(ok("2026-11-03 09:14:31.250000,,,", 1), "to the microsecond, as agentc00pr holds it");
        assert!(!ok("2026-11-03 09:14:31.5,,,", 1));
        assert!(!ok("2026-11-03 09:14:32,,,", 1));
        assert!(!ok(",,,SRV01", 1));
        assert!(ok(",,,SRV01", 0), "a row with no computer of its own takes the one agentc00pr gave its evidence");
        // a path and a key are compared as they are written: Linux tells Sync from sync
        assert!(ok(",etc/cron.d/Sync,,,", 1) && !ok(",etc/cron.d/sync,,,", 1) && !ok(",etc/cron.d,,,", 1), "the path whole, letter for letter");
        assert!(ok(",,job,,", 1) && !ok(",,JOB,,", 1) && !ok(",,alias,,", 1), "the key, letter for letter");
        assert!(ok(",,,,ETC:CRON:VSS,", 1) && !ok(",,,,etc:cron,", 1));
        assert!(ok(",home/ann/.bashrc,alias,,", 0));
        assert!(Named::parse("").unwrap().is_none() && Named::parse("# a comment").unwrap().is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_row_with_no_time_or_no_key_is_named_by_the_rest() {
        let d = dir("notimenamed");
        let b = format!("{}\n{}\n", header(), row("", &R { artifact: "etc:ssh:deleted", state: "deleted", path: "etc/ssh/gone.conf", key: "", itype: "", detail: "<empty>", ..Default::default() }));
        let t = read(&[write(&d, "t.csv", &b)]);
        let line = event_of_row(&t, &t.rows[0]);
        assert_eq!(line, ",etc/ssh/gone.conf,,WS01,etc:ssh:deleted,<empty>", "a deleted file with no time, a row with no key");
        assert!(Named::parse(&line).unwrap().unwrap().matches(&t, &t.rows[0]));
        assert!(!Named::parse("2026-11-03 09:14:31,,,,,").unwrap().unwrap().matches(&t, &t.rows[0]), "a time asked of a row that has none");
        assert!(!Named::parse(",,Port,,,").unwrap().unwrap().matches(&t, &t.rows[0]), "a key asked of a row that has none");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_path_or_a_key_with_a_comma_is_left_out_of_what_names_the_row() {
        let d = dir("commaname");
        let b = format!("{}\n{}\n{}\n", header(), row("2026-11-03T09:14:31Z", &R { key: "a, b", detail: "x", ..Default::default() }), row("2026-11-03T09:14:32Z", &R { path: "etc/a, b.conf", key: "k", detail: "y", ..Default::default() }));
        let t = read(&[write(&d, "t.csv", &b)]);
        let line = event_of_row(&t, &t.rows[0]);
        assert_eq!(line, "2026-11-03 09:14:31,etc/x,,WS01,etc:ssh,x", "a comma in it would shift the fields after it");
        assert!(Named::parse(&line).unwrap().unwrap().matches(&t, &t.rows[0]), "the row is still named, by the rest");
        let line = event_of_row(&t, &t.rows[1]);
        assert_eq!(line, "2026-11-03 09:14:32,,k,WS01,etc:ssh,y");
        assert!(Named::parse(&line).unwrap().unwrap().matches(&t, &t.rows[1]) && !Named::parse(&line).unwrap().unwrap().matches(&t, &t.rows[0]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_row_of_a_timeline_is_found_by_its_own_name_and_no_other() {
        // two items of one file with the same key (two lines of a PAM file) are two names:
        // the detail ends in the number of the line
        let d = dir("ownname");
        let mut b = body(200, "\n");
        for line in [1, 2] {
            b.push_str(&row("2026-11-03T12:00:00Z", &R { area: "pam", artifact: "etc:pam", path: "etc/pam.d/common-auth", key: "auth", detail: &format!("control=required module=pam_unix.so | line={line}"), ..Default::default() }));
            b.push('\n');
        }
        let t = read(&[write(&d, "t.csv", &b)]);
        for r in &t.rows {
            let n = Named::parse(&event_of_row(&t, r)).unwrap().unwrap();
            assert_eq!(t.rows.iter().filter(|x| n.matches(&t, x)).count(), 1, "{}", event_of_row(&t, r));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_row_named_by_nothing_or_by_a_bad_time_is_filter_bad_event() {
        for bad in [",,,", ",,,,,", "yesterday,,,WS01", "2026-11-03 09:14:31.x,,,"] {
            let e = Named::parse(bad).unwrap_err();
            assert_eq!(e.code(), ErrorCode::FilterBadEvent, "{bad}");
            assert!(e.to_string().starts_with("ED767_FILTER_BAD_EVENT: "));
        }
        assert_eq!(named(&["".to_string()], None).unwrap_err().code(), ErrorCode::FilterBadEvent, "given on the command line, a blank names no row");
    }

    #[test]
    fn rows_are_named_in_a_file_one_a_line_and_a_missing_file_is_filter_events_file() {
        let d = dir("eventsfile");
        let f = d.join("rows.txt");
        std::fs::write(&f, "# from agentc00pr\r\n\r\n2026-11-03 09:14:31,,,WS01\r\n,,,,,/opt/x, y\r\n").unwrap();
        let n = named(&[",etc/passwd,,,".to_string()], Some(&f)).unwrap();
        assert_eq!(n.len(), 3);
        assert_eq!(n[2].data, "/opt/x, y");
        assert_eq!(named(&[], Some(&d.join("none.txt"))).unwrap_err().code(), ErrorCode::FilterEventsFile);
        std::fs::write(&f, "2026-11-03 09:14:31,,,WS01\nnot a time,,,\n").unwrap();
        assert_eq!(named(&[], Some(&f)).unwrap_err().code(), ErrorCode::FilterBadEvent);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_timeline_under_the_case_or_named_by_it_is_already_in_it() {
        let d = dir("incase");
        std::fs::create_dir_all(d.join("case/processed")).unwrap();
        let folder = d.join("case").to_string_lossy().to_string();
        let elsewhere = d.join("Elsewhere").join("t.csv");
        std::fs::write(d.join("case/case.json"), serde_json::json!({"evidence": [{"original_path": elsewhere.to_string_lossy().to_uppercase()}]}).to_string()).unwrap();
        assert!(in_case(&folder, &d.join("case/processed/ws/etcdump.csv")), "what agentc00pr wrote itself is in the case by where it lies");
        assert!(in_case(&folder, &elsewhere), "named among the evidence, whatever the case of its letters");
        assert!(!in_case(&folder, &d.join("other.csv")));
        assert!(!in_case(&d.join("nothing").to_string_lossy(), &d.join("other.csv")));
        std::fs::write(d.join("case/case.json"), "not json").unwrap();
        assert!(!in_case(&folder, &elsewhere), "a case that cannot be read names nothing");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_cases_of_agentc00pr_and_the_command_that_adds_to_one() {
        assert_eq!(parse_case_line("acme   D:\\cases\\acme  ·  2 evidence, 1 timeline"), Some(("acme".into(), "D:\\cases\\acme".into())));
        assert_eq!(parse_case_line("no folder"), None);
        assert_eq!(parse_case_line(""), None);
        let a = add_args("D:\\cases\\acme", Some("acme"), &[PathBuf::from("a.csv"), PathBuf::from("b.csv")]);
        assert_eq!(a.join(" "), "--case D:\\cases\\acme --new-case acme --add a.csv --add b.csv --scan");
        assert_eq!(add_args("c", None, &[]).join(" "), "--case c --scan");
    }

    #[test]
    fn the_rows_written_for_agentc00pr_are_removed_once_read() {
        let d = dir("events");
        let ours = d.join(format!("{}123-456.txt", EVENTS_FILE));
        let other = d.join("somebody-else.txt");
        std::fs::write(&ours, "2026-11-03 09:14:31,etc/cron.d/sync,job,WS01,etc:cron,x").unwrap();
        std::fs::write(&other, "x").unwrap();
        assert_eq!(remove_events(&d, std::time::Duration::from_secs(120)), 0, "just written: agentc00pr may not have read it yet");
        assert_eq!(remove_events(&d, std::time::Duration::ZERO), 1);
        assert!(!ours.exists() && other.is_file());
        assert_eq!(remove_events(&d.join("no-such-folder"), std::time::Duration::ZERO), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn more_rows_than_agentc00pr_is_handed_at_once_is_agent_too_many_rows() {
        let events = vec![",,,WS01".to_string(); MOST_ROWS + 1];
        let e = open(Path::new("/nowhere/agentc00pr"), "/cases/x", &events, &std::env::temp_dir()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::AgentTooManyRows);
    }

    #[test]
    fn an_agentc00pr_that_cannot_be_started_is_agent_start_failed() {
        let d = dir("nostart");
        let e = open(&d.join("agentc00pr-that-is-not-there"), "/cases/x", &[], &d).unwrap_err();
        assert_eq!(e.code(), ErrorCode::AgentStartFailed);
        // the rows written for it are not left behind when it never started
        let e = open(&d.join("agentc00pr-that-is-not-there"), "/cases/x", &[",,,WS01".to_string()], &d).unwrap_err();
        assert_eq!(e.code(), ErrorCode::AgentStartFailed);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        assert_eq!(cases(&d.join("agentc00pr-that-is-not-there")).unwrap_err().code(), ErrorCode::AgentStartFailed);
        assert_eq!(add(&d.join("agentc00pr-that-is-not-there"), "/cases/x", None, &[]).unwrap_err().code(), ErrorCode::AgentStartFailed);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_that_cannot_be_written_for_agentc00pr_are_agent_events_write() {
        let d = dir("eventswrite");
        let e = open(Path::new("/nowhere/agentc00pr"), "/cases/x", &[",,,WS01".to_string()], &d.join("no-such-folder")).unwrap_err();
        assert_eq!(e.code(), ErrorCode::AgentEventsWrite);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_is_taken_to_a_case_is_checked_before_agentc00pr_is_looked_for() {
        let d = dir("take");
        let folder = d.join("case").to_string_lossy().to_string();
        assert_eq!(take(&folder, None, &[]).unwrap_err().code(), ErrorCode::TableNoneGiven);
        assert_eq!(take(&folder, None, &[d.join("none.csv")]).unwrap_err().code(), ErrorCode::AgentTimelineMissing);
        let other = write(&d, "other.csv", "a,b,c\n1,2,3\n");
        assert_eq!(take(&folder, None, &[other]).unwrap_err().code(), ErrorCode::TableColumnCount, "what goes into a case is a timeline of etcdump");
        let t = write(&d, "t.csv", &body(3, "\n"));
        let a_file = write(&d, "a-file", "x");
        assert_eq!(take(&a_file.to_string_lossy(), None, &[t]).unwrap_err().code(), ErrorCode::AgentFolderIsFile);
        let _ = std::fs::remove_dir_all(&d);
    }
}
