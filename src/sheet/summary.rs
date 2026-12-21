//! What a table sums up to: activity over time, and the questions a Linux configuration
//! timeline is read for: what each area holds and when it last changed (accounts, sudo,
//! ssh, cron, systemd...), which rules fired and on how many items of how many computers,
//! what is configured for each account (its keys, its sudo rules, what is scheduled for it,
//! its shell files), and which files and folders hold the rows. The window draws these;
//! `--density-out`, `--areas-out`, `--rules-out`, `--users-out` and `--files-out` write
//! them.
//!
//! A line of a summary owns no text: it is counts, times and the first of its rows, and
//! its area, rule, account, path and computer are read from the table for the lines on
//! screen and for each line written. A fleet with a million files is a million small
//! lines, not a million texts.

use std::collections::{HashMap, HashSet};
use std::hash::Hasher;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::records::field;
use super::filter::{STATE_DELETED, STATE_LIVE, STATE_VSS};
use super::table::{iso_time, path_prefix, rule_hits, Col, Sym, Table, NO_TIME};
use crate::sheet::err::{ErrorCode, Result, SheetError};

/// Rows over time, in slices of equal length.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Density {
    /// The first second of the first slice and the last second of the last.
    pub from: i64,
    pub to: i64,
    /// Rows in each slice, and how many of them the hunt flagged.
    pub bins: Vec<u32>,
    pub flagged: Vec<u32>,
    /// Rows before the first slice and after the last; rows without a time.
    pub before: u64,
    pub after: u64,
    pub no_time: u64,
}

impl Density {
    pub fn most(&self) -> u32 {
        self.bins.iter().copied().max().unwrap_or(0)
    }

    /// The seconds one slice covers.
    pub fn step(&self) -> f64 {
        (self.to - self.from + 1) as f64 / self.bins.len().max(1) as f64
    }

    /// The slice a second falls in.
    pub fn bin_of(&self, secs: i64) -> usize {
        (((secs - self.from) as f64 / self.step()) as usize).min(self.bins.len().saturating_sub(1))
    }
}

/// The span where nearly all of the rows lie: a configuration timeline has a few times far from
/// the rest (a file of the distribution dated years before the install, a clock set wrong) that would squeeze
/// everything else into one slice. One row in 200 is left out at each end; with few rows, none is.
pub fn usual_span(t: &Table, rows: &[u32]) -> Option<(i64, i64)> {
    let first = rows.partition_point(|&i| !t.rows[i as usize].has_time());
    let timed = &rows[first..];
    if timed.is_empty() {
        return None;
    }
    let secs = |k: usize| t.rows[timed[k] as usize].secs;
    let n = timed.len();
    let cut = if n >= 400 { n / 200 } else { 0 };
    Some((secs(cut), secs(n - 1 - cut)))
}

/// Counts rows (in time order) in `bins` slices from `from` to `to`, both in.
pub fn density(t: &Table, rows: &[u32], from: i64, to: i64, bins: usize) -> Density {
    let bins = bins.max(1);
    let to = to.max(from);
    let mut d = Density { from, to, bins: vec![0; bins], flagged: vec![0; bins], ..Default::default() };
    let step = d.step();
    for &i in rows {
        let r = &t.rows[i as usize];
        if r.secs == NO_TIME {
            d.no_time += 1;
        } else if r.secs < from {
            d.before += 1;
        } else if r.secs > to {
            d.after += 1;
        } else {
            let b = (((r.secs - from) as f64 / step) as usize).min(bins - 1);
            d.bins[b] += 1;
            if t.is_flagged(r) {
                d.flagged[b] += 1;
            }
        }
    }
    d
}

/// The lengths a bucket of `--density-out auto` may have, in seconds.
const BUCKETS: [i64; 12] = [1, 10, 60, 300, 900, 3600, 21_600, 86_400, 604_800, 2_592_000, 31_536_000, 315_360_000];

/// A span of time as typed: `auto`, or a number with s, m, h or d (`90s`, `15m`, `1h`, `1d`).
/// `None` is `auto`.
pub fn parse_bucket(text: &str) -> Result<Option<i64>> {
    let t = text.trim().to_ascii_lowercase();
    if t == "auto" {
        return Ok(None);
    }
    let bad = || SheetError::export(ErrorCode::ExportBadBucket, Path::new(text), "not a span of time: auto, or a number with s, m, h or d (90s, 15m, 1h, 1d)");
    let (digits, unit) = t.split_at(t.len().saturating_sub(1));
    let mult = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(bad()),
    };
    match digits.parse::<i64>() {
        Ok(n) if n > 0 => n.checked_mul(mult).map(Some).ok_or_else(bad),
        _ => Err(bad()),
    }
}

/// One bucket of activity: when it starts, how many rows, how many of each state (read
/// live, from a snapshot, from a deleted file or previous version) and how many flagged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bucket {
    pub start: i64,
    pub rows: u64,
    pub live: u64,
    pub vss: u64,
    pub deleted: u64,
    pub flagged: u64,
}

/// The rows (in time order) in buckets of `bucket` seconds, or of a length chosen so there
/// are at most 400 of them. Buckets with no row are not listed. The length used comes back.
pub fn buckets(t: &Table, rows: &[u32], bucket: Option<i64>) -> (i64, Vec<Bucket>) {
    let timed = || rows.iter().map(|&i| &t.rows[i as usize]).filter(|r| r.has_time());
    let (Some(first), Some(last)) = (timed().next(), timed().next_back()) else { return (bucket.unwrap_or(3600), Vec::new()) };
    let len = bucket.unwrap_or_else(|| {
        let span = last.secs - first.secs + 1;
        BUCKETS.iter().copied().find(|b| span / b <= 400).unwrap_or(BUCKETS[BUCKETS.len() - 1])
    });
    let (live, vss, deleted) = (t.syms.find(STATE_LIVE), t.syms.find(STATE_VSS), t.syms.find(STATE_DELETED));
    let mut out: Vec<Bucket> = Vec::new();
    for r in timed() {
        let start = r.secs.div_euclid(len) * len;
        if out.last().is_none_or(|b| b.start != start) {
            out.push(Bucket { start, ..Default::default() });
        }
        let b = out.last_mut().unwrap();
        let state = Some(r.sym(Col::State));
        b.rows += 1;
        b.live += u64::from(state == live);
        b.vss += u64::from(state == vss);
        b.deleted += u64::from(state == deleted);
        b.flagged += u64::from(t.is_flagged(r));
    }
    (len, out)
}

/// The header of `--density-out`.
pub const DENSITY_HEADER: &str = "bucket_start_utc,bucket_seconds,rows,live,vss,deleted,flagged";

pub fn density_csv(len: i64, buckets: &[Bucket]) -> String {
    let mut s = format!("{}\n", DENSITY_HEADER);
    for b in buckets {
        s.push_str(&format!("{},{},{},{},{},{},{}\n", iso_time(b.start, 0), len, b.rows, b.live, b.vss, b.deleted, b.flagged));
    }
    s
}

/// What the files are summed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Level {
    /// Each file by itself.
    #[default]
    File,
    /// So many components from the root (`etc/systemd` is 2): the folders cut at that
    /// depth, each line a folder with everything under it.
    Depth(usize),
}

/// The deepest `--files-depth`.
pub const DEPTH_MAX: usize = 32;

impl Level {
    /// `--files-depth`: `file`, or a number from 1 to [`DEPTH_MAX`].
    pub fn parse(text: &str) -> Result<Level> {
        match text.trim().to_ascii_lowercase().as_str() {
            "file" | "0" => Ok(Level::File),
            n => match n.parse::<usize>() {
                Ok(n) if (1..=DEPTH_MAX).contains(&n) => Ok(Level::Depth(n)),
                _ => Err(SheetError::export(ErrorCode::ExportBadDepth, Path::new(text), format!("not a depth: file (each file by itself), or a number from 1 to {DEPTH_MAX} (so many components from the root, each line a folder with everything under it: 2 gives etc/systemd, etc/ssh, home/alice)"))),
            },
        }
    }

    /// The word `--files-depth` takes for it.
    pub fn text(self) -> String {
        match self {
            Level::File => "file".to_string(),
            Level::Depth(n) => n.to_string(),
        }
    }

    fn depth(self) -> usize {
        match self {
            Level::File => 0,
            Level::Depth(n) => n,
        }
    }
}

/// What the rows are summed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupBy {
    /// What each area of the configuration holds on each computer.
    Areas,
    /// The rules that fired: each rule with the rows it judged, on every computer.
    Rules,
    /// What is configured for each account of each computer.
    Users,
    /// Where the rows are: by file, or by the folders cut at a depth.
    Files(Level),
}

impl GroupBy {
    /// The header of the table written (`--areas-out`, `--rules-out`, `--users-out`,
    /// `--files-out`).
    pub fn header(self) -> &'static str {
        match self {
            GroupBy::Areas => "computer,area,rows,files,users,deleted,flagged,significant,first_utc,last_utc",
            GroupBy::Rules => "rule,severity,technique,rows,files,computers,flagged,habitual,deleted,first_utc,last_utc,why",
            GroupBy::Users => "computer,user,rows,files,keys,sudo,cron,shell,deleted,flagged,first_utc,last_utc",
            GroupBy::Files(_) => "computer,area,path,rows,files,deleted,flagged,significant,first_utc,last_utc",
        }
    }

    /// The option that writes it.
    pub fn option(self) -> &'static str {
        match self {
            GroupBy::Areas => "--areas-out",
            GroupBy::Rules => "--rules-out",
            GroupBy::Users => "--users-out",
            GroupBy::Files(_) => "--files-out",
        }
    }
}

/// The areas an account's line counts apart: its SSH keys, its sudo rules, what is
/// scheduled for it (cron and at) and its shell start-up files.
pub const USER_AREAS: [(&str, &[&str]); 4] = [("keys", &["keys"]), ("sudo", &["sudo"]), ("cron", &["cron", "at"]), ("shell", &["shell"])];

/// One line of a summary: the rows of one area, of one rule, of one account, or of one file
/// (or of a folder and everything under it). It owns no text: 64 bytes whatever its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    /// The first and the last time of its rows; [`NO_TIME`] when none has one.
    pub first: i64,
    pub last: i64,
    pub rows: u32,
    /// Rows a rule made `significant` or `candidate`.
    pub flagged: u32,
    /// The ones of them that are `significant`.
    pub significant: u32,
    /// Rows read from deleted files and previous versions (state `deleted`).
    pub deleted: u32,
    /// How many different files its rows are of.
    pub files: u32,
    /// The first of its rows in the table: the texts of the line are read from it.
    pub first_row: u32,
    /// Where the name of the line starts in the text it is read from (the `hunt_why` of
    /// that row, for a rule), and how many bytes it has (of the row's path, for a file).
    pub key_at: u32,
    pub key_len: u32,
    /// What only one kind of summary counts. Areas: the different accounts. Rules: the
    /// different computers, and the rows that are `habitual`. Users: the rows of
    /// [`USER_AREAS`], in that order. Files: the area of its first row, and 1 after it when
    /// its rows are of more than one area.
    pub extra: [u32; 4],
}

impl Default for Group {
    fn default() -> Self {
        Group { first: NO_TIME, last: NO_TIME, rows: 0, flagged: 0, significant: 0, deleted: 0, files: 0, first_row: 0, key_at: 0, key_len: 0, extra: [0; 4] }
    }
}

/// A line with its texts, as it is shown and written. Made for the lines in sight only.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Line<'a> {
    /// Empty in the summary by rule: a rule is counted over every computer.
    pub computer: &'a str,
    /// The area of the line (Areas), or of the rows of a file or folder when they are all
    /// of one (Files); else empty.
    pub area: &'a str,
    /// The account (Users); else empty.
    pub user: &'a str,
    /// The file, or the folder (Files); else empty.
    pub path: &'a str,
    /// The rule, its severity, its technique and what it means (Rules); else empty.
    pub rule: &'a str,
    pub severity: &'a str,
    pub technique: &'a str,
    pub why: &'a str,
}

impl Group {
    /// The texts of the line, read from the table it was counted from.
    pub fn line<'a>(&self, t: &'a Table, by: GroupBy) -> Line<'a> {
        let Some(r) = t.rows.get(self.first_row as usize) else { return Line::default() };
        let computer = t.sym_text(r, Col::Computer);
        match by {
            GroupBy::Areas => Line { computer, area: t.sym_text(r, Col::Area), ..Line::default() },
            GroupBy::Users => Line { computer, user: t.sym_text(r, Col::User), ..Line::default() },
            GroupBy::Files(_) => Line { computer, area: if self.extra[1] == 0 { t.sym_text(r, Col::Area) } else { "" }, path: t.name(r).get(..self.key_len as usize).unwrap_or(""), ..Line::default() },
            GroupBy::Rules => match rule_hits(t.sym_text(r, Col::Why)).find(|h| h.at == self.key_at as usize) {
                Some(h) => Line { rule: h.name, severity: h.severity, technique: h.technique, why: h.why, ..Line::default() },
                None => Line::default(),
            },
        }
    }

    /// The terms that narrow a table to the rows of this line; `with_computer` adds the
    /// computer (when the table has more than one; never for a rule, which is counted over
    /// all of them). `None` when its rows cannot be named by a filter (a text with a quote
    /// or a `|` in it).
    pub fn filter(&self, t: &Table, by: GroupBy, with_computer: bool) -> Option<String> {
        let l = self.line(t, by);
        let mut terms = Vec::new();
        match by {
            GroupBy::Areas => terms.push(format!("area={}", term_value(l.area)?)),
            GroupBy::Rules => return Some(format!("rule={}", term_value(l.rule).filter(|_| !l.rule.is_empty())?)),
            GroupBy::Users => terms.push(format!("user={}", term_value(l.user)?)),
            GroupBy::Files(Level::File) => terms.push(format!("path={}", term_value(l.path)?)),
            GroupBy::Files(_) if l.path.is_empty() => terms.push("path=none".to_string()),
            GroupBy::Files(_) => terms.push(format!("path^{}", term_value(l.path)?)),
        }
        if with_computer {
            terms.push(format!("computer={}", term_value(l.computer)?));
        }
        Some(terms.join(" "))
    }
}

/// A value as a term of the filter takes it: in quotes when it has a space, `none` when
/// empty. `None` when it cannot be a term (it has a quote or a `|`).
pub fn term_value(v: &str) -> Option<String> {
    if v.is_empty() {
        return Some("none".to_string());
    }
    if v.contains(['"', '|']) || v.eq_ignore_ascii_case("none") {
        return None;
    }
    Some(if v.contains(char::is_whitespace) { format!("\"{v}\"") } else { v.to_string() })
}

/// The orders a summary is listed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Order {
    /// Most rows first.
    #[default]
    Rows,
    /// Most different files first.
    Files,
    /// Most rows of deleted files first.
    Deleted,
    /// Most flagged rows first.
    Flagged,
    /// Changed last, first.
    Last,
    /// Changed first, first.
    First,
}

impl Order {
    pub const ALL: [Order; 6] = [Order::Rows, Order::Files, Order::Deleted, Order::Flagged, Order::Last, Order::First];
}

/// Puts the lines of a summary in an order; lines alike in it keep the order by rows, and
/// lines alike in that the order of the table (the line whose first row comes first, and
/// of two rules of one row the one `hunt_why` names first).
pub fn sort(groups: &mut [Group], order: Order) {
    let rest = |a: &Group, b: &Group| b.rows.cmp(&a.rows).then_with(|| a.first_row.cmp(&b.first_row)).then_with(|| a.key_at.cmp(&b.key_at));
    // a line with no time is last whichever way the times are sorted
    let last = |g: &Group| if g.last == NO_TIME { i64::MIN } else { g.last };
    let first = |g: &Group| if g.first == NO_TIME { i64::MAX } else { g.first };
    groups.sort_unstable_by(|a, b| {
        match order {
            Order::Rows => std::cmp::Ordering::Equal,
            Order::Files => b.files.cmp(&a.files),
            Order::Deleted => b.deleted.cmp(&a.deleted),
            Order::Flagged => b.flagged.cmp(&a.flagged),
            Order::Last => last(b).cmp(&last(a)),
            Order::First => first(a).cmp(&first(b)),
        }
        .then_with(|| rest(a, b))
    });
}

/// The number one thing of one line is told from the others by: the line, what kind of
/// thing it is, the computer it is on and its text, hashed as one.
fn thing_of_line(line: u32, kind: u8, computer: Sym, text: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    h.write_u32(line);
    h.write_u8(kind);
    h.write_u32(computer);
    h.write(text);
    h.finish()
}

/// Sums rows by area, by rule that fired, by account, or by file (or by the folders cut at
/// a depth); the line with most rows first. A row with no rule is in no line of the rules,
/// a row with two rules is in the line of each, and a row that concerns no account is in
/// no line of the accounts. `cancel` set from outside ends it early, and what comes back
/// then is empty.
pub fn groups(t: &Table, rows: &[u32], by: GroupBy, cancel: &AtomicBool) -> Vec<Group> {
    let deleted = t.syms.find(STATE_DELETED);
    let (sig, cand, hab) = (t.syms.find("significant"), t.syms.find("candidate"), t.syms.find("habitual"));
    let user_areas: [Vec<Sym>; 4] = std::array::from_fn(|k| USER_AREAS[k].1.iter().filter_map(|a| t.syms.find(a)).collect());
    // a line is told by two numbers and a piece of the table's own bytes: no text is made
    let mut by_key: HashMap<(Sym, Sym, &[u8]), u32> = HashMap::new();
    // the lines of the rules a `hunt_why` names, worked out once for each different text
    let mut by_why: HashMap<Sym, Vec<u32>> = HashMap::new();
    let mut by_rule: HashMap<&str, u32> = HashMap::new();
    let mut out: Vec<Group> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();
    // the rows of one file follow each other: the file just counted is not looked up again
    let mut last: Option<(u32, u64)> = None;
    let mut one = [0u32; 1];
    for (n, &i) in rows.iter().enumerate() {
        if n % 8192 == 0 && cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let r = &t.rows[i as usize];
        let name = t.name(r);
        let computer = r.sym(Col::Computer);
        let lines: &[u32] = match by {
            GroupBy::Rules => {
                let why = r.sym(Col::Why);
                if why == 0 {
                    continue;
                }
                by_why.entry(why).or_insert_with(|| {
                    let mut lines: Vec<u32> = Vec::new();
                    for h in rule_hits(t.syms.text(why)) {
                        let at = *by_rule.entry(h.name).or_insert_with(|| {
                            out.push(Group { first_row: i, key_at: h.at as u32, key_len: h.name.len() as u32, ..Default::default() });
                            out.len() as u32 - 1
                        });
                        if !lines.contains(&at) {
                            lines.push(at);
                        }
                    }
                    lines
                })
            }
            _ => {
                let id = match by {
                    GroupBy::Areas => (computer, r.sym(Col::Area), &b""[..]),
                    GroupBy::Users => {
                        let user = r.sym(Col::User);
                        if user == 0 {
                            continue;
                        }
                        (computer, user, &b""[..])
                    }
                    GroupBy::Files(level) => (computer, 0, path_prefix(name, level.depth()).as_bytes()),
                    GroupBy::Rules => unreachable!(),
                };
                one[0] = *by_key.entry(id).or_insert_with(|| {
                    // (of a file, the area of its first row is kept to tell when another comes)
                    let extra = if matches!(by, GroupBy::Files(_)) { [r.sym(Col::Area), 0, 0, 0] } else { [0; 4] };
                    out.push(Group { first_row: i, key_len: id.2.len() as u32, extra, ..Default::default() });
                    out.len() as u32 - 1
                });
                &one
            }
        };
        let is_deleted = Some(r.sym(Col::State)) == deleted;
        let hunt = Some(r.sym(Col::Hunt)).filter(|h| *h != 0);
        let (is_sig, is_cand) = (hunt.is_some() && hunt == sig, hunt.is_some() && hunt == cand);
        // (the path of rows that follow each other in one file lies in one place)
        let place = t.name_place(r);
        for &at in lines {
            let g = &mut out[at as usize];
            g.rows += 1;
            g.deleted += u32::from(is_deleted);
            g.flagged += u32::from(is_sig || is_cand);
            g.significant += u32::from(is_sig);
            if lines.len() > 1 || last != Some((at, place)) {
                last = Some((at, place));
                if seen.insert(thing_of_line(at, 0, computer, name.as_bytes())) {
                    g.files += 1;
                }
            }
            match by {
                GroupBy::Areas => {
                    let user = r.sym(Col::User);
                    if user != 0 && seen.insert(thing_of_line(at, 1, computer, &user.to_le_bytes())) {
                        g.extra[0] += 1;
                    }
                }
                GroupBy::Rules => {
                    if seen.insert(thing_of_line(at, 2, computer, b"")) {
                        g.extra[0] += 1;
                    }
                    g.extra[1] += u32::from(hunt.is_some() && hunt == hab);
                }
                GroupBy::Users => {
                    let area = r.sym(Col::Area);
                    for (k, syms) in user_areas.iter().enumerate() {
                        g.extra[k] += u32::from(syms.contains(&area));
                    }
                }
                GroupBy::Files(_) => {
                    if g.extra[0] != r.sym(Col::Area) {
                        g.extra[1] = 1;
                    }
                }
            }
            if r.has_time() {
                if g.first == NO_TIME || r.secs < g.first {
                    g.first = r.secs;
                }
                if g.last == NO_TIME || r.secs > g.last {
                    g.last = r.secs;
                }
            }
        }
    }
    out.shrink_to_fit();
    sort(&mut out, Order::Rows);
    out
}

/// A summary as the table written of it, a line at a time: the lines are read from the
/// table as they are written, and none is kept.
pub fn write_groups(t: &Table, by: GroupBy, groups: &[Group], out: &mut dyn std::io::Write) -> std::io::Result<()> {
    let time = |s: i64| iso_time(s, 0);
    writeln!(out, "{}", by.header())?;
    for g in groups {
        let l = g.line(t, by);
        match by {
            GroupBy::Areas => writeln!(out, "{},{},{},{},{},{},{},{},{},{}", field(l.computer), field(l.area), g.rows, g.files, g.extra[0], g.deleted, g.flagged, g.significant, time(g.first), time(g.last))?,
            GroupBy::Rules => writeln!(out, "{},{},{},{},{},{},{},{},{},{},{},{}", field(l.rule), field(l.severity), field(l.technique), g.rows, g.files, g.extra[0], g.flagged, g.extra[1], g.deleted, time(g.first), time(g.last), field(l.why))?,
            GroupBy::Users => writeln!(out, "{},{},{},{},{},{},{},{},{},{},{},{}", field(l.computer), field(l.user), g.rows, g.files, g.extra[0], g.extra[1], g.extra[2], g.extra[3], g.deleted, g.flagged, time(g.first), time(g.last))?,
            GroupBy::Files(_) => writeln!(out, "{},{},{},{},{},{},{},{},{},{}", field(l.computer), field(l.area), field(l.path), g.rows, g.files, g.deleted, g.flagged, g.significant, time(g.first), time(g.last))?,
        }
    }
    Ok(())
}

/// A summary as the text of the table written of it.
pub fn groups_csv(t: &Table, by: GroupBy, groups: &[Group]) -> String {
    let mut v = Vec::new();
    let _ = write_groups(t, by, groups, &mut v);
    String::from_utf8(v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::filter::{apply, parse_expr, Filter};
    use super::super::table::testing::*;
    use super::super::table::RuleHit;
    use super::*;

    fn none() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn rows_are_counted_in_slices_of_time() {
        let d = dir("density");
        let t = read(&[write(&d, "t.csv", &body(120, "\n"))]);
        let all: Vec<u32> = (0..120).collect();
        let t0 = t.rows[0].secs;
        // two hours, a minute a row, in four slices of half an hour
        let dn = density(&t, &all, t0, t0 + 7199, 4);
        assert_eq!(dn.bins, [30, 30, 30, 30]);
        assert_eq!(dn.flagged, [6, 6, 6, 6]);
        assert_eq!((dn.before, dn.after, dn.no_time), (0, 0, 0));
        assert_eq!(dn.step(), 1800.0);
        assert_eq!(dn.bin_of(t0 + 1799), 0);
        assert_eq!(dn.bin_of(t0 + 1800), 1);
        assert_eq!(dn.bin_of(t0 + 99_999), 3);
        assert_eq!(dn.most(), 30);
        // a part of the span: the rest is counted at its sides
        let dn = density(&t, &all, t0 + 600, t0 + 1199, 2);
        assert_eq!(dn.bins, [5, 5]);
        assert_eq!((dn.before, dn.after), (10, 100));
        let none = density(&t, &[], 0, 10, 3);
        assert_eq!(none.most(), 0);
        // an end before its start, and no slices at all, are one slice
        assert_eq!(density(&t, &all, t0, t0 - 5, 0).bins.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_without_a_time_are_counted_apart_from_the_slices() {
        let d = dir("densitynotime");
        let mut b = body(10, "\n");
        b.push_str(&row("", &R::default()));
        b.push('\n');
        let t = read(&[write(&d, "t.csv", &b)]);
        let all: Vec<u32> = (0..11).collect();
        let dn = density(&t, &all, t.rows[1].secs, t.rows[10].secs, 2);
        assert_eq!((dn.no_time, dn.bins.iter().sum::<u32>()), (1, 10));
        assert_eq!(usual_span(&t, &all), Some((t.rows[1].secs, t.rows[10].secs)));
        assert_eq!(usual_span(&t, &all[..1]), None, "only rows without a time: no span");
        let (_, b) = buckets(&t, &all, None);
        assert_eq!(b.iter().map(|b| b.rows).sum::<u64>(), 10, "a row without a time is in no bucket");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_usual_span_leaves_out_the_few_times_far_from_the_rest() {
        let d = dir("usual");
        let mut b = format!("{}\n", header());
        b.push_str(&row("1601-01-01T00:00:00Z", &R { path: "etc/old", ..Default::default() }));
        b.push('\n');
        b.push_str(body(1000, "\n").split_once('\n').unwrap().1);
        b.push_str(&row("2099-01-01T00:00:00Z", &R { path: "etc/future", ..Default::default() }));
        b.push('\n');
        let t = read(&[write(&d, "t.csv", &b)]);
        let all: Vec<u32> = (0..t.rows.len() as u32).collect();
        let (from, to) = usual_span(&t, &all).unwrap();
        assert!(from >= t.rows[1].secs && to <= t.rows[1000].secs, "1601 and 2099 are not in it");
        assert_eq!(t.span.unwrap().0, -11_644_473_600, "the whole span still has them");
        // with few rows nothing is left out
        assert_eq!(usual_span(&t, &all[..50]), Some((t.rows[0].secs, t.rows[49].secs)));
        assert_eq!(usual_span(&t, &[]), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn activity_is_written_in_buckets() {
        let d = dir("buckets");
        let t = read(&[write(&d, "t.csv", &body(120, "\n"))]);
        let all: Vec<u32> = (0..120).collect();
        let (len, b) = buckets(&t, &all, Some(3600));
        assert_eq!(len, 3600);
        assert_eq!(b.len(), 2);
        assert_eq!((b[0].rows, b[0].live, b[0].vss, b[0].deleted, b[0].flagged), (60, 38, 7, 15, 12));
        assert_eq!(b[1].start - b[0].start, 3600);
        let csv = density_csv(len, &b);
        assert_eq!(csv.lines().next().unwrap(), DENSITY_HEADER);
        assert_eq!(csv.lines().nth(1).unwrap(), "2026-11-03T00:00:00.000000Z,3600,60,38,7,15,12");
        // auto: at most 400 buckets; two hours fit in minutes
        let (len, b) = buckets(&t, &all, None);
        assert_eq!((len, b.len()), (60, 120));
        assert!(buckets(&t, &[], None).1.is_empty());
        assert_eq!(buckets(&t, &[], Some(60)).0, 60);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bucket_that_is_no_span_of_time_is_export_bad_bucket() {
        assert_eq!(parse_bucket("auto").unwrap(), None);
        assert_eq!(parse_bucket("90s").unwrap(), Some(90));
        assert_eq!(parse_bucket("15m").unwrap(), Some(900));
        assert_eq!(parse_bucket("1H").unwrap(), Some(3600));
        assert_eq!(parse_bucket("2d").unwrap(), Some(172_800));
        for bad in ["", "hour", "0s", "-5m", "10", "1w", "99999999999999999999d"] {
            let e = parse_bucket(bad).unwrap_err();
            assert_eq!(e.code(), ErrorCode::ExportBadBucket, "{bad}");
            assert!(e.to_string().starts_with("ED842_EXPORT_BAD_BUCKET: "));
        }
    }

    #[test]
    fn a_depth_that_is_none_is_export_bad_depth() {
        assert_eq!(Level::parse("file").unwrap(), Level::File);
        assert_eq!(Level::parse(" FILE ").unwrap(), Level::File);
        assert_eq!(Level::parse("2").unwrap(), Level::Depth(2));
        assert_eq!(Level::parse("32").unwrap(), Level::Depth(32));
        assert_eq!(Level::parse("0").unwrap(), Level::File);
        for bad in ["", "deep", "33", "-1", "1.5", "folder", "key"] {
            let e = Level::parse(bad).unwrap_err();
            assert_eq!(e.code(), ErrorCode::ExportBadDepth, "{bad}");
            assert!(e.to_string().starts_with("ED843_EXPORT_BAD_DEPTH: "), "{e}");
        }
        for l in [Level::File, Level::Depth(1), Level::Depth(7)] {
            assert_eq!(Level::parse(&l.text()).unwrap(), l);
        }
    }

    const DOWNLOAD: &str = "rule LNX-DOWNLOAD-AND-RUN (high): a scheduled, start-up or login item downloads a program and runs it [T1105]";

    /// Nine rows of two computers: a unit of web01 with two directives (one that two rules
    /// fired on), a deleted cron file a low rule fired on, what alice has (a key, a shell
    /// file a rule fired on, a sudo rule), and on SRV01 what bob has: a crontab the clean
    /// reference has too (with no time), a deleted at job and his account. In the table the
    /// row with no time is the first.
    fn conf_table(d: &Path) -> Table {
        let mut b = format!("{}\n", header());
        let unit = "etc/systemd/system/sync.service";
        let both = format!("{WHY_HIGH}; {DOWNLOAD}");
        let habitual = format!("{WHY_LOW} (habitual: the clean reference has it)");
        let web = R { computer: "web01", user: "", ..Default::default() };
        let srv = R { computer: "SRV01", user: "bob", ..Default::default() };
        let rows: [(&str, R); 9] = [
            ("2026-11-03T10:00:00Z", R { area: "systemd", artifact: "etc:systemd", path: unit, key: "Service.ExecStart", hunt: "significant", score: "90", why: &both, ..web.clone() }),
            ("2026-11-03T10:05:00Z", R { area: "systemd", artifact: "etc:systemd", path: unit, key: "Unit.Description", ..web.clone() }),
            ("2026-11-03T10:07:00Z", R { area: "cron", artifact: "etc:cron:deleted", state: "deleted", path: "etc/cron.d/sync", key: "job", user: "root", hunt: "candidate", score: "20", why: WHY_LOW, ..web.clone() }),
            ("2026-11-03T10:09:00Z", R { area: "keys", artifact: "etc:keys", path: "home/alice/.ssh/authorized_keys", key: "alice@laptop", user: "alice", ..web.clone() }),
            ("2026-11-03T10:10:00Z", R { area: "shell", artifact: "etc:shell", path: "home/alice/.bashrc", key: "command", user: "alice", hunt: "significant", score: "60", why: WHY_HIGH, ..web.clone() }),
            ("2026-11-03T10:11:00Z", R { area: "sudo", artifact: "etc:sudo", path: "etc/sudoers.d/alice", key: "alice", user: "alice", ..web.clone() }),
            ("", R { area: "cron", artifact: "etc:cron", path: "var/spool/cron/crontabs/bob", key: "job", hunt: "habitual", why: &habitual, ..srv.clone() }),
            ("2026-11-03T10:12:00Z", R { area: "at", artifact: "etc:at:deleted", state: "deleted", path: "var/spool/cron/atjobs/a0001", key: "job", ..srv.clone() }),
            ("2026-11-03T10:12:30Z", R { area: "accounts", artifact: "etc:accounts", path: "etc/passwd", key: "bob", ..srv.clone() }),
        ];
        for (time, r) in rows {
            b.push_str(&row(time, &r));
            b.push('\n');
        }
        read(&[write(d, "t.csv", &b)])
    }

    fn shown(t: &Table, expr: &str) -> Vec<u32> {
        apply(t, &Filter { clauses: parse_expr(expr).unwrap(), ..Default::default() }, &t.marks(), &none()).shown().to_vec()
    }

    /// Every line narrows to its own rows; apart from the rules, where a row may be in
    /// several lines, and the accounts, where a row may be in none, every row is in one.
    fn each_line_is_its_rows(t: &Table, by: GroupBy, g: &[Group]) {
        let rows = t.rows.len();
        let mut all = 0;
        for line in g {
            let f = line.filter(t, by, true).unwrap_or_else(|| panic!("{:?} has no filter", line.line(t, by)));
            assert_eq!(shown(t, &f).len() as u32, line.rows, "{f}");
            assert!(line.files >= 1 && line.files <= line.rows, "{f}");
            assert!(line.significant <= line.flagged && line.flagged <= line.rows && line.deleted <= line.rows, "{f}");
            all += line.rows;
        }
        if !matches!(by, GroupBy::Rules | GroupBy::Users) {
            assert_eq!(all, rows as u32, "every row is in one line");
        }
    }

    #[test]
    fn rows_are_summed_by_area_of_each_computer() {
        let d = dir("areas");
        let t = conf_table(&d);
        let all: Vec<u32> = (0..9).collect();
        let by = GroupBy::Areas;
        let g = groups(&t, &all, by, &none());
        #[allow(clippy::type_complexity)]
        let got: Vec<(&str, &str, u32, u32, u32, u32, u32, u32)> = g.iter().map(|g| (g.line(&t, by).computer, g.line(&t, by).area, g.rows, g.files, g.extra[0], g.deleted, g.flagged, g.significant)).collect();
        assert_eq!(
            got,
            [
                ("web01", "systemd", 2, 1, 0, 0, 1, 1),
                ("SRV01", "cron", 1, 1, 1, 0, 0, 0),
                ("web01", "cron", 1, 1, 1, 1, 1, 0),
                ("web01", "keys", 1, 1, 1, 0, 0, 0),
                ("web01", "shell", 1, 1, 1, 0, 1, 1),
                ("web01", "sudo", 1, 1, 1, 0, 0, 0),
                ("SRV01", "at", 1, 1, 1, 1, 0, 0),
                ("SRV01", "accounts", 1, 1, 1, 0, 0, 0),
            ],
            "most rows first, then as the table has them; habitual is not flagged"
        );
        assert_eq!((g[1].first, g[1].last), (NO_TIME, NO_TIME), "a line whose rows have no time has none");
        assert_eq!(g[0].last - g[0].first, 300);
        each_line_is_its_rows(&t, by, &g);
        assert_eq!(g[0].filter(&t, by, true).as_deref(), Some("area=systemd computer=web01"));
        assert_eq!(g[0].filter(&t, by, false).as_deref(), Some("area=systemd"));
        let csv = groups_csv(&t, by, &g);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], "computer,area,rows,files,users,deleted,flagged,significant,first_utc,last_utc");
        assert_eq!(lines[1], "web01,systemd,2,1,0,0,1,1,2026-11-03T10:00:00.000000Z,2026-11-03T10:05:00.000000Z");
        assert_eq!(lines[2], "SRV01,cron,1,1,1,0,0,0,,");
        assert_eq!(lines.len(), 9);
        // of the rows shown only
        let some = groups(&t, &shown(&t, "state=deleted"), by, &none());
        assert_eq!(some.iter().map(|g| (g.line(&t, by).area, g.rows)).collect::<Vec<_>>(), [("cron", 1), ("at", 1)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_are_summed_by_rule_that_fired_over_every_computer() {
        let d = dir("rules");
        let t = conf_table(&d);
        let all: Vec<u32> = (0..9).collect();
        let by = GroupBy::Rules;
        let g = groups(&t, &all, by, &none());
        #[allow(clippy::type_complexity)]
        let got: Vec<(&str, &str, &str, u32, u32, u32, u32, u32, u32)> = g
            .iter()
            .map(|g| {
                let l = g.line(&t, by);
                (l.rule, l.severity, l.technique, g.rows, g.files, g.extra[0], g.flagged, g.extra[1], g.deleted)
            })
            .collect();
        assert_eq!(
            got,
            [
                // the crontab rule fired on a file of each computer: one of them the reference has
                ("LNX-USER-CRONTAB", "low", "T1053.003", 2, 2, 2, 1, 1, 1),
                ("LNX-RUNS-FROM-TEMP", "high", "T1053.003", 2, 2, 1, 2, 0, 0),
                // the second rule of a row that two rules fired on
                ("LNX-DOWNLOAD-AND-RUN", "high", "T1105", 1, 1, 1, 1, 0, 0),
            ]
        );
        assert_eq!(g[1].line(&t, by).why, "a scheduled, start-up or login item runs a program from a temporary folder");
        assert_eq!(g[0].line(&t, by).computer, "", "a rule is counted over every computer");
        assert_eq!(g.iter().map(|g| g.rows).sum::<u32>(), 5, "four rows have a rule, and one of them two");
        each_line_is_its_rows(&t, by, &g);
        assert_eq!(g[2].filter(&t, by, true).as_deref(), Some("rule=LNX-DOWNLOAD-AND-RUN"), "never with a computer");
        let csv = groups_csv(&t, by, &g);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], "rule,severity,technique,rows,files,computers,flagged,habitual,deleted,first_utc,last_utc,why");
        assert_eq!(lines[1], "LNX-USER-CRONTAB,low,T1053.003,2,2,2,1,1,1,2026-11-03T10:07:00.000000Z,2026-11-03T10:07:00.000000Z,a user has a crontab");
        assert_eq!(lines[2], "LNX-RUNS-FROM-TEMP,high,T1053.003,2,2,1,2,0,0,2026-11-03T10:00:00.000000Z,2026-11-03T10:10:00.000000Z,\"a scheduled, start-up or login item runs a program from a temporary folder\"");
        // rows no rule fired on are in no line; a hunt_why that is not written as etcdump
        // writes it names no rule
        assert!(groups(&t, &shown(&t, "hunt_why=none"), by, &none()).is_empty());
        let other = read(&[write(&d, "o.csv", &format!("{}\n{}\n", header(), row("2026-11-03T10:00:00Z", &R { hunt: "significant", score: "80", why: "rare: seen on one host", ..Default::default() })))]);
        assert!(groups(&other, &[0], by, &none()).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_rules_of_a_hunt_why_are_read_in_its_order() {
        let why = format!("{WHY_HIGH}; {DOWNLOAD} (noise on the reference); rule X-1 (medium): no technique; it has a semicolon (not measured)");
        let hits: Vec<RuleHit> = rule_hits(&why).collect();
        assert_eq!(hits.iter().map(|h| (h.name, h.severity, h.technique, h.note)).collect::<Vec<_>>(), [("LNX-RUNS-FROM-TEMP", "high", "T1053.003", ""), ("LNX-DOWNLOAD-AND-RUN", "high", "T1105", "noise on the reference"), ("X-1", "medium", "", "not measured")]);
        assert_eq!(hits[2].why, "no technique; it has a semicolon");
        assert_eq!(&why[hits[1].at..hits[1].at + hits[1].name.len()], "LNX-DOWNLOAD-AND-RUN");
        assert_eq!(rule_hits("").count(), 0);
        assert_eq!(rule_hits("rare: the only one").count(), 0);
        assert_eq!(rule_hits("rule broken").count(), 0);
        let habitual = format!("{WHY_LOW} (habitual: the clean reference has it)");
        assert_eq!(rule_hits(&habitual).map(|h| (h.why, h.note)).collect::<Vec<_>>(), [("a user has a crontab", "habitual: the clean reference has it")]);
    }

    #[test]
    fn rows_are_summed_by_account_with_what_it_was_given() {
        let d = dir("users");
        let t = conf_table(&d);
        let all: Vec<u32> = (0..9).collect();
        let by = GroupBy::Users;
        let g = groups(&t, &all, by, &none());
        #[allow(clippy::type_complexity)]
        let got: Vec<(&str, &str, u32, u32, [u32; 4], u32, u32)> = g.iter().map(|g| (g.line(&t, by).computer, g.line(&t, by).user, g.rows, g.files, g.extra, g.deleted, g.flagged)).collect();
        assert_eq!(
            got,
            [
                // keys, sudo, cron (with at), shell
                ("SRV01", "bob", 3, 3, [0, 0, 2, 0], 1, 0),
                ("web01", "alice", 3, 3, [1, 1, 0, 1], 0, 1),
                ("web01", "root", 1, 1, [0, 0, 1, 0], 1, 1),
            ]
        );
        assert_eq!(g.iter().map(|g| g.rows).sum::<u32>(), 7, "the two rows of the unit concern no account");
        each_line_is_its_rows(&t, by, &g);
        assert_eq!(g[1].filter(&t, by, true).as_deref(), Some("user=alice computer=web01"));
        let csv = groups_csv(&t, by, &g);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], "computer,user,rows,files,keys,sudo,cron,shell,deleted,flagged,first_utc,last_utc");
        assert_eq!(lines[2], "web01,alice,3,3,1,1,0,1,0,1,2026-11-03T10:09:00.000000Z,2026-11-03T10:11:00.000000Z");
        assert_eq!(USER_AREAS.map(|a| a.0), ["keys", "sudo", "cron", "shell"], "the order of the four counts");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_are_summed_by_file_or_by_the_folders_cut_at_a_depth() {
        let d = dir("files");
        let t = conf_table(&d);
        let all: Vec<u32> = (0..9).collect();
        let said = |by: GroupBy| -> Vec<(String, String, String, u32, u32)> {
            groups(&t, &all, by, &none()).iter().map(|g| (g.line(&t, by).computer.to_string(), g.line(&t, by).area.to_string(), g.line(&t, by).path.to_string(), g.rows, g.files)).collect()
        };
        let line = |c: &str, a: &str, p: &str, rows: u32, files: u32| (c.to_string(), a.to_string(), p.to_string(), rows, files);
        let by = GroupBy::Files(Level::File);
        let files = said(by);
        assert_eq!(files.len(), 8);
        assert_eq!(files[0], line("web01", "systemd", "etc/systemd/system/sync.service", 2, 1));
        assert_eq!(files[1], line("SRV01", "cron", "var/spool/cron/crontabs/bob", 1, 1));
        let g = groups(&t, &all, by, &none());
        each_line_is_its_rows(&t, by, &g);
        assert_eq!(g[0].filter(&t, by, true).as_deref(), Some("path=etc/systemd/system/sync.service computer=web01"));
        // the first component: etc, home and var of each computer; a folder with rows of
        // several areas names none
        let by = GroupBy::Files(Level::Depth(1));
        assert_eq!(said(by), [line("web01", "", "etc", 4, 3), line("SRV01", "", "var", 2, 2), line("web01", "", "home", 2, 2), line("SRV01", "accounts", "etc", 1, 1)]);
        let g = groups(&t, &all, by, &none());
        each_line_is_its_rows(&t, by, &g);
        assert_eq!(g[0].filter(&t, by, true).as_deref(), Some("path^etc computer=web01"));
        assert_eq!((g[0].deleted, g[0].flagged, g[0].significant), (1, 2, 1));
        // two components
        let by = GroupBy::Files(Level::Depth(2));
        let two = said(by);
        assert_eq!(two[..2], [line("SRV01", "", "var/spool", 2, 2), line("web01", "systemd", "etc/systemd", 2, 1)]);
        assert!(two.contains(&line("SRV01", "accounts", "etc/passwd", 1, 1)), "a file above the depth is a line of its own: {two:?}");
        each_line_is_its_rows(&t, by, &groups(&t, &all, by, &none()));
        let csv = groups_csv(&t, by, &groups(&t, &all, by, &none()));
        assert_eq!(csv.lines().next().unwrap(), "computer,area,path,rows,files,deleted,flagged,significant,first_utc,last_utc");
        assert_eq!(csv.lines().nth(1).unwrap(), "SRV01,,var/spool,2,2,1,0,0,2026-11-03T10:12:00.000000Z,2026-11-03T10:12:00.000000Z", "a line with a row that has no time is dated by the others");
        assert_eq!(csv.lines().nth(2).unwrap(), "web01,systemd,etc/systemd,2,1,0,1,1,2026-11-03T10:00:00.000000Z,2026-11-03T10:05:00.000000Z");
        // a depth below every file is the files themselves
        assert_eq!(said(GroupBy::Files(Level::Depth(9))), files);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_path_tells_capital_letters_apart() {
        let d = dir("case");
        let mut b = format!("{}\n", header());
        for (i, path) in ["etc/Tool/a.conf", "etc/tool/a.conf", "etc/tool/a.conf"].iter().enumerate() {
            b.push_str(&row(&format!("2026-11-03T10:0{i}:00Z"), &R { path, ..Default::default() }));
            b.push('\n');
        }
        let t = read(&[write(&d, "t.csv", &b)]);
        let all: Vec<u32> = (0..3).collect();
        for by in [GroupBy::Files(Level::File), GroupBy::Files(Level::Depth(2))] {
            let g = groups(&t, &all, by, &none());
            assert_eq!(g.iter().map(|g| (g.line(&t, by).path, g.rows)).collect::<Vec<_>>(), [(if by == GroupBy::Files(Level::File) { "etc/tool/a.conf" } else { "etc/tool" }, 2), (if by == GroupBy::Files(Level::File) { "etc/Tool/a.conf" } else { "etc/Tool" }, 1)], "on Linux Tool and tool are two folders");
            each_line_is_its_rows(&t, by, &g);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_summary_that_is_cancelled_is_empty() {
        let d = dir("cancel");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        let all: Vec<u32> = (0..100).collect();
        for by in [GroupBy::Areas, GroupBy::Rules, GroupBy::Users, GroupBy::Files(Level::File)] {
            assert!(groups(&t, &all, by, &AtomicBool::new(true)).is_empty(), "{by:?}");
            assert!(!groups(&t, &all, by, &none()).is_empty(), "{by:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_line_of_a_larger_timeline_narrows_to_its_own_rows() {
        let d = dir("lines");
        let t = read(&[write(&d, "t.csv", &body(300, "\n"))]);
        let all: Vec<u32> = (0..300).collect();
        for by in [GroupBy::Files(Level::File), GroupBy::Files(Level::Depth(1)), GroupBy::Files(Level::Depth(4)), GroupBy::Files(Level::Depth(5)), GroupBy::Areas, GroupBy::Rules, GroupBy::Users] {
            let g = groups(&t, &all, by, &none());
            each_line_is_its_rows(&t, by, &g);
            assert_eq!(groups_csv(&t, by, &g).lines().count(), g.len() + 1);
            assert_eq!(g.iter().map(|g| g.flagged).sum::<u32>(), 60, "{by:?}");
            // (what a rule means has commas of its own, and is written in quotes)
            if by != GroupBy::Rules {
                assert_eq!(by.header().split(',').count(), groups_csv(&t, by, &g).lines().nth(1).unwrap().split(',').count(), "{by:?}: a number under each name");
            }
            assert!(super::super::table::SUMMARY_HEADERS.iter().any(|h| by.header().starts_with(h)), "{by:?}: its table is not taken for a timeline");
        }
        assert_eq!(groups(&t, &all, GroupBy::Files(Level::File), &none()).len(), 300, "every row of it has its own file");
        assert_eq!(groups(&t, &all, GroupBy::Files(Level::Depth(4)), &none()).len(), 2, "one folder on each computer");
        assert_eq!(groups(&t, &all, GroupBy::Areas, &none()).len(), 8, "four areas on each of two computers");
        assert_eq!(groups(&t, &all, GroupBy::Rules, &none()).len(), 2);
        assert_eq!(groups(&t, &all, GroupBy::Users, &none()).len(), 4);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_line_owns_no_text() {
        assert_eq!(std::mem::size_of::<Group>(), 64, "a line is 64 bytes whatever its path: a million files are 64 MB of lines");
        fn is_copy<T: Copy>() {}
        is_copy::<Group>();
    }

    #[test]
    fn a_summary_is_listed_in_the_order_asked() {
        let mk = |first_row, rows, files, deleted, flagged, first, last| Group { first_row, rows, files, deleted, flagged, first, last, ..Default::default() };
        let mut g = vec![mk(0, 5, 1, 9, 0, 100, 200), mk(1, 9, 1, 0, 2, 50, 60), mk(2, 5, 4, 3, 0, NO_TIME, NO_TIME), mk(3, 1, 0, 20, 2, 10, 900)];
        let keys = |g: &[Group]| g.iter().map(|g| ["a", "b", "c", "d"][g.first_row as usize]).collect::<String>();
        sort(&mut g, Order::Rows);
        assert_eq!(keys(&g), "bacd");
        sort(&mut g, Order::Files);
        assert_eq!(keys(&g), "cbad");
        sort(&mut g, Order::Deleted);
        assert_eq!(keys(&g), "dacb");
        sort(&mut g, Order::Flagged);
        assert_eq!(keys(&g), "bdac");
        sort(&mut g, Order::Last);
        assert_eq!(keys(&g), "dabc", "a line with no time is last");
        sort(&mut g, Order::First);
        assert_eq!(keys(&g), "dbac", "and last again the other way");
        assert_eq!(Order::ALL.len(), 6);
    }

    #[test]
    fn a_line_whose_text_cannot_be_a_term_says_so() {
        let d = dir("noterm");
        let mut b = format!("{}\n", header());
        for (i, path) in ["etc/say \"hi\"", "a|b/c", "none"].iter().enumerate() {
            b.push_str(&row(&format!("2026-11-03T10:0{i}:00Z"), &R { path, ..Default::default() }));
            b.push('\n');
        }
        let t = read(&[write(&d, "t.csv", &b)]);
        let all: Vec<u32> = (0..3).collect();
        for by in [GroupBy::Files(Level::File), GroupBy::Files(Level::Depth(2))] {
            for g in groups(&t, &all, by, &none()) {
                assert_eq!(g.filter(&t, by, false), None, "{:?}: a quote, a | and the word none cannot be asked for", g.line(&t, by).path);
            }
        }
        // by area they can: the path is no part of what is asked
        let g = groups(&t, &all, GroupBy::Areas, &none());
        assert_eq!(shown(&t, &g[0].filter(&t, GroupBy::Areas, true).unwrap()).len(), 3);
        // a path with a space goes in quotes
        assert_eq!(term_value("etc/my folder/a").as_deref(), Some("\"etc/my folder/a\""));
        // a line of a table that is not the one it was counted from has no texts
        assert_eq!(Group { first_row: 99, ..Default::default() }.line(&t, GroupBy::Areas).area, "");
        let _ = std::fs::remove_dir_all(&d);
    }
}
