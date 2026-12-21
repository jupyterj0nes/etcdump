//! A timeline written before, read into memory as a table: what the window shows and what
//! `--filter-out`, `--mark` and the other table operations work on.
//!
//! The configuration of one machine is tens of thousands of rows and a fleet's is millions,
//! so a row is small and owns nothing: the texts that repeat (computer, artifact, state,
//! user, area, item type, time source, the file the row was read from, the hunt's words and
//! the rules that fired) are held once and a row has their number; the path, the key and
//! the detail of each row lie one after another in one block of bytes, and a path is
//! written there once for the rows that follow each other with the same one (every item of
//! a file is a row with the file's path). The analyst's verdict and note are the one part
//! that changes after the read, and are kept apart from the rows.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::RwLock;

use super::records::{split, text, Records};
use crate::sheet::err::{ErrorCode, Result, SheetError};

/// How many columns a timeline has.
pub const COLUMNS: usize = 19;

/// The names of the 19 columns, in the order of the file.
pub const NAMES: [&str; COLUMNS] = ["timestamp", "computer", "artifact", "event_id", "state", "user", "area", "path", "key", "item_type", "time_source", "size", "detail", "source_file", "hunt", "hunt_score", "hunt_why", "verdict", "notes"];

/// The header without its quotes: the names between commas.
pub fn plain_header() -> String {
    NAMES.join(",")
}

/// The headers of the tables written from a timeline, to tell one given as a timeline.
pub(crate) const SUMMARY_HEADERS: [&str; 5] = ["bucket_start_utc,", "computer,area,rows,", "rule,severity,", "computer,user,rows,", "computer,area,path,rows,"];

/// The time of a row whose `timestamp` is empty or could not be read.
pub const NO_TIME: i64 = i64::MIN;

/// The score of a row with none.
pub const NO_SCORE: u8 = u8::MAX;

/// The verdicts an analyst gives, as the tools of the family write them.
pub const VERDICTS: [&str; 3] = ["confirmed", "suspicious", "benign"];

/// The longest note, in characters.
pub const NOTE_MAX: usize = 4000;

/// The columns of the timeline, in the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Col {
    Time,
    Computer,
    Artifact,
    EventId,
    State,
    User,
    Area,
    Path,
    Key,
    ItemType,
    TimeSource,
    Size,
    Detail,
    SourceFile,
    Hunt,
    Score,
    Why,
    Verdict,
    Notes,
}

impl Col {
    pub const ALL: [Col; COLUMNS] = [
        Col::Time,
        Col::Computer,
        Col::Artifact,
        Col::EventId,
        Col::State,
        Col::User,
        Col::Area,
        Col::Path,
        Col::Key,
        Col::ItemType,
        Col::TimeSource,
        Col::Size,
        Col::Detail,
        Col::SourceFile,
        Col::Hunt,
        Col::Score,
        Col::Why,
        Col::Verdict,
        Col::Notes,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// The name the CSV header gives the column.
    pub fn name(self) -> &'static str {
        NAMES[self.index()]
    }

    /// A column by its name in the header, or by the shorter names a filter may use
    /// (`time`; `host` for `computer`; `kind` for `artifact`; `id` for `event_id`; `file`
    /// for `path`; `item` and `name` for `key`; `type` for `item_type`; `value` and `data`
    /// for `detail`; `source` and `evidence` for `source_file`; `score` for `hunt_score`;
    /// `why` for `hunt_why`; `note` for `notes`). `rule`, `severity` and `technique` are
    /// not columns: the filter reads them out of `hunt_why`.
    pub fn parse(name: &str) -> Option<Col> {
        let n = name.trim().to_ascii_lowercase();
        if let Some(c) = Col::ALL.iter().find(|c| c.name() == n) {
            return Some(*c);
        }
        Some(match n.as_str() {
            "time" => Col::Time,
            "host" => Col::Computer,
            "kind" => Col::Artifact,
            "id" => Col::EventId,
            "file" => Col::Path,
            "item" | "name" => Col::Key,
            "type" => Col::ItemType,
            "value" | "data" => Col::Detail,
            "source" | "evidence" => Col::SourceFile,
            "score" => Col::Score,
            "why" => Col::Why,
            "note" => Col::Notes,
            _ => return None,
        })
    }

    /// The shorter names [`Col::parse`] takes, as a filter's help lists them.
    pub const ALIASES: &'static str = "time, host (computer), kind (artifact), id (event_id), file (path), item/name (key), type (item_type), value/data (detail), source/evidence (source_file), score (hunt_score), why (hunt_why), note (notes); and out of hunt_why: rule, severity, technique";

    /// The place of the column among the texts held once, when it is one of them.
    fn sym(self) -> Option<usize> {
        Some(match self {
            Col::Computer => 0,
            Col::Artifact => 1,
            Col::EventId => 2,
            Col::State => 3,
            Col::User => 4,
            Col::Area => 5,
            Col::ItemType => 6,
            Col::TimeSource => 7,
            Col::SourceFile => 8,
            Col::Hunt => 9,
            Col::Why => 10,
            _ => return None,
        })
    }

    pub fn is_sym(self) -> bool {
        self.sym().is_some()
    }
}

/// How many columns are texts held once.
const SYM_COLS: usize = 11;

/// The number of a text held once; 0 is the empty text.
pub type Sym = u32;

/// The texts that repeat, each held once.
#[derive(Default)]
pub struct Symbols {
    texts: Vec<Box<str>>,
    map: HashMap<Box<str>, Sym>,
}

impl Symbols {
    fn new() -> Symbols {
        let mut s = Symbols::default();
        s.get("");
        s
    }

    fn get(&mut self, s: &str) -> Sym {
        if let Some(&n) = self.map.get(s) {
            return n;
        }
        let n = self.texts.len() as Sym;
        self.texts.push(s.into());
        self.map.insert(s.into(), n);
        n
    }

    pub fn text(&self, n: Sym) -> &str {
        self.texts.get(n as usize).map_or("", |s| s)
    }

    /// The number of a text, when some row has it.
    pub fn find(&self, s: &str) -> Option<Sym> {
        self.map.get(s).copied()
    }

    pub fn len(&self) -> usize {
        self.texts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (Sym, &str)> {
        self.texts.iter().enumerate().map(|(i, s)| (i as Sym, &**s))
    }
}

/// One row of a timeline. It owns nothing: every text is found through the table.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Seconds since 1970 of `timestamp`, [`NO_TIME`] when it is empty or could not be read.
    pub secs: i64,
    pub nanos: u32,
    /// Which of the table's files the row is of.
    pub file: u16,
    /// `hunt_score`, [`NO_SCORE`] when the row has none.
    pub score: u8,
    /// `size`: the size of the file the item is of, in bytes.
    pub size: u64,
    /// The number the row is known by: its event columns, as the file has them.
    pub key: u64,
    /// The place of the record in its file: the header is 0, blank lines are not counted.
    pub record: u32,
    name: u64,
    value: u64,
    detail: u64,
    syms: [Sym; SYM_COLS],
}

impl Row {
    pub fn sym(&self, col: Col) -> Sym {
        col.sym().map_or(0, |i| self.syms[i])
    }

    pub fn has_time(&self) -> bool {
        self.secs != NO_TIME
    }
}

/// What the analyst wrote on a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub verdict: String,
    pub notes: String,
}

impl Mark {
    pub fn is_empty(&self) -> bool {
        self.verdict.is_empty() && self.notes.is_empty()
    }
}

/// One of the files a table was read from.
#[derive(Clone, Debug)]
pub struct FileInfo {
    pub path: PathBuf,
    pub rows: u64,
    /// Records without the 19 columns: not in the table.
    pub skipped: u64,
    /// Rows with no time (a deleted file whose entry kept no time, an archive member without
    /// a date, or a time that cannot be read): in the table, outside any time range.
    pub no_time: u64,
    /// The ones of them whose time is not empty and cannot be read.
    pub bad_time: u64,
    /// The file as it was when read: its length and when it was last written.
    pub stamp: Option<(u64, std::time::SystemTime)>,
}

/// The length of a file and when it was last written: what tells that another program
/// wrote it since.
pub fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Something worth saying about a read that still gave a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub code: ErrorCode,
    pub path: PathBuf,
    pub count: u64,
    pub message: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: timeline '{}': {}", self.code, self.path.display(), self.message)
    }
}

/// How far a read has gone, for whoever watches it from another thread.
#[derive(Default)]
pub struct Progress {
    pub bytes: AtomicU64,
    pub total: AtomicU64,
    pub rows: AtomicU64,
    /// Set from outside to stop the read.
    pub cancel: AtomicBool,
}

impl Progress {
    /// The part read, 0 to 1.
    pub fn share(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.bytes.load(Ordering::Relaxed) as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

pub struct LoadOptions {
    /// The most rows a table may have.
    pub max_rows: u64,
}

/// A row is numbered in 32 bits; one number is kept for "no row".
pub const MAX_ROWS: u64 = u32::MAX as u64 - 1;

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions { max_rows: MAX_ROWS }
    }
}

/// The distinct values of a column and how many rows have each, most rows first.
pub type Facet = Vec<(Sym, u64)>;

#[derive(Default)]
pub struct Table {
    pub rows: Vec<Row>,
    /// The paths, keys and details of the rows, one after another.
    bytes: Vec<u8>,
    /// Where the path written last lies: the row after it mostly has the same one.
    last_name: u64,
    pub syms: Symbols,
    pub files: Vec<FileInfo>,
    /// The first and the last time of the rows, when any has one.
    pub span: Option<(i64, i64)>,
    /// The rows the hunt flagged (`significant` or `candidate`), in row order.
    pub flagged: Vec<u32>,
    /// How many of them are `significant`.
    pub significant: u64,
    /// Whether the files gave their rows already in time order, one file after another:
    /// the table is then in the order of the files.
    pub in_order: bool,
    /// Whether any row has a hunt word, a size that is not 0, an event id that is not 0:
    /// a column with none is one the window need not show.
    pub any_hunt: bool,
    pub any_size: bool,
    pub any_event_id: bool,
    /// The distinct values of the columns of [`FACETS`].
    facets: [Facet; FACETS.len()],
    marks: RwLock<HashMap<u32, Mark>>,
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Table of {} row(s) from {} file(s)", self.rows.len(), self.files.len())
    }
}

/// The columns whose distinct values are counted when a table is read.
pub const FACETS: [Col; 6] = [Col::Computer, Col::Artifact, Col::State, Col::User, Col::Area, Col::ItemType];

/// Where a text lies in the block: its start in the high bits, its length in the low 20.
const LEN_BITS: u32 = 20;
const LEN_MAX: usize = (1 << LEN_BITS) - 1;

impl Table {
    fn put(&mut self, s: &str) -> u64 {
        // a text longer than a megabyte is cut: what fits is kept, cut at a character
        let mut len = s.len().min(LEN_MAX);
        while !s.is_char_boundary(len) {
            len -= 1;
        }
        let at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(&s.as_bytes()[..len]);
        at << LEN_BITS | len as u64
    }

    fn at(&self, place: u64) -> &[u8] {
        let (start, len) = ((place >> LEN_BITS) as usize, (place & LEN_MAX as u64) as usize);
        self.bytes.get(start..start + len).unwrap_or(&[])
    }

    /// A path: the one written last when it is the same, so the items of one file (rows
    /// that follow each other) hold its path once.
    fn put_name(&mut self, s: &str) -> u64 {
        if !s.is_empty() && self.at(self.last_name) == s.as_bytes() {
            return self.last_name;
        }
        self.last_name = self.put(s);
        self.last_name
    }

    /// The bytes held for the paths, keys and details of every row.
    pub fn text_bytes(&self) -> usize {
        self.bytes.len()
    }

    /// Where the path of a row lies: two rows with the same number here have the same
    /// path (the reverse does not hold: the same path may lie in two places).
    pub fn name_place(&self, r: &Row) -> u64 {
        r.name
    }

    /// The path of a row, as bytes.
    pub fn name_bytes(&self, r: &Row) -> &[u8] {
        self.at(r.name)
    }

    /// The key of a row: what its item is called (the account, the directive, the schedule).
    pub fn value_bytes(&self, r: &Row) -> &[u8] {
        self.at(r.value)
    }

    pub fn value(&self, r: &Row) -> &str {
        std::str::from_utf8(self.at(r.value)).unwrap_or("")
    }

    pub fn name(&self, r: &Row) -> &str {
        std::str::from_utf8(self.at(r.name)).unwrap_or("")
    }

    pub fn detail_bytes(&self, r: &Row) -> &[u8] {
        self.at(r.detail)
    }

    pub fn detail(&self, r: &Row) -> &str {
        std::str::from_utf8(self.at(r.detail)).unwrap_or("")
    }

    /// A column of a row that is one of the texts held once.
    pub fn sym_text(&self, r: &Row, col: Col) -> &str {
        self.syms.text(r.sym(col))
    }

    /// Any column of a row, as text. The time as `YYYY-MM-DDTHH:MM:SS.ffffffZ`, the way
    /// etcdump writes it.
    pub fn cell(&self, row: u32, col: Col) -> Cow<'_, str> {
        let Some(r) = self.rows.get(row as usize) else { return Cow::Borrowed("") };
        match col {
            Col::Time => Cow::Owned(iso_time(r.secs, r.nanos)),
            Col::Size => Cow::Owned(r.size.to_string()),
            Col::Detail => Cow::Borrowed(self.detail(r)),
            Col::Path => Cow::Borrowed(self.name(r)),
            Col::Key => Cow::Borrowed(self.value(r)),
            Col::Score => Cow::Owned(if r.score == NO_SCORE { String::new() } else { r.score.to_string() }),
            Col::Verdict => Cow::Owned(self.mark(row).verdict),
            Col::Notes => Cow::Owned(self.mark(row).notes),
            c => Cow::Borrowed(self.sym_text(r, c)),
        }
    }

    /// The hunt's word on a row: `significant`, `candidate`, another state, or nothing.
    pub fn hunt(&self, r: &Row) -> &str {
        self.sym_text(r, Col::Hunt)
    }

    pub fn is_flagged(&self, r: &Row) -> bool {
        matches!(self.hunt(r), "significant" | "candidate")
    }

    /// The distinct values of a column of [`FACETS`]; empty for any other column.
    pub fn facet(&self, col: Col) -> &[(Sym, u64)] {
        FACETS.iter().position(|c| *c == col).map_or(&[], |i| &self.facets[i])
    }

    pub fn mark(&self, row: u32) -> Mark {
        self.marks.read().map(|m| m.get(&row).cloned().unwrap_or_default()).unwrap_or_default()
    }

    /// Sets what the analyst wrote on a row; an empty mark takes it off.
    pub fn set_mark(&self, row: u32, mark: Mark) {
        if let Ok(mut m) = self.marks.write() {
            if mark.is_empty() {
                m.remove(&row);
            } else {
                m.insert(row, mark);
            }
        }
    }

    /// Every mark, by row: a copy, for a thread that filters while the analyst writes.
    pub fn marks(&self) -> HashMap<u32, Mark> {
        self.marks.read().map(|m| m.clone()).unwrap_or_default()
    }

    pub fn marked(&self) -> usize {
        self.marks.read().map(|m| m.len()).unwrap_or(0)
    }

    /// The rows from `from` to `to` (seconds, both in), as a range of the table: the rows
    /// lie in time order, the ones without a time first.
    pub fn time_range(&self, from: Option<i64>, to: Option<i64>) -> std::ops::Range<usize> {
        if from.is_none() && to.is_none() {
            return 0..self.rows.len();
        }
        let lo = from.unwrap_or(i64::MIN + 1).max(i64::MIN + 1);
        let start = self.rows.partition_point(|r| r.secs < lo);
        let end = match to {
            Some(t) => self.rows.partition_point(|r| r.secs <= t),
            None => self.rows.len(),
        };
        start..end.max(start)
    }

    /// The row that was record `record` of file `file` with key `key`, when it is there.
    pub fn find_record(&self, file: u16, record: u32, key: u64) -> Option<u32> {
        self.rows.iter().position(|r| r.file == file && r.record == record && r.key == key).map(|i| i as u32)
    }
}

/// The first `depth` components of a path (`etc/systemd/system/x.service` at depth 2 is
/// `etc/systemd`); the whole path when it has no more than that, or when `depth` is 0.
/// Components are told apart by `/`, as etcdump writes a path from the root.
pub fn path_prefix(path: &str, depth: usize) -> &str {
    if depth == 0 {
        return path;
    }
    let mut seen = 0;
    for (i, c) in path.bytes().enumerate() {
        if c == b'/' {
            seen += 1;
            if seen == depth {
                return &path[..i];
            }
        }
    }
    path
}

/// A path in two parts: the folders above the file with their last `/`, and the name of
/// the file (`etc/sudoers.d/` and `90-cloud-init-users`). A file of the root has nothing
/// above it.
pub fn path_split(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(i) => path.split_at(i + 1),
        None => ("", path),
    }
}

/// How many components a path has; 0 for the empty path.
pub fn path_depth(path: &str) -> usize {
    if path.is_empty() { 0 } else { path.bytes().filter(|c| *c == b'/').count() + 1 }
}

/// One rule that fired on a row, as `hunt_why` says it:
/// `rule <NAME> (<severity>): <why> [<technique>]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleHit<'a> {
    pub name: &'a str,
    /// `high`, `medium` or `low`.
    pub severity: &'a str,
    /// What the rule means, in words.
    pub why: &'a str,
    /// The technique between the brackets; empty when the rule names none.
    pub technique: &'a str,
    /// What etcdump adds after it: that the clean reference has the item (`habitual`), that
    /// the rule is noise on the reference, or that it was not measured. Empty otherwise.
    pub note: &'a str,
    /// Where the name starts in the whole text.
    pub at: usize,
}

/// The rules a `hunt_why` names, in its order (strongest first). etcdump writes one
/// `rule NAME (severity): why [technique]` for each rule that fired, with `; ` between
/// them; a text that is not written that way (the hunt of another tool, a cell edited by
/// hand) names none.
pub fn rule_hits(why: &str) -> impl Iterator<Item = RuleHit<'_>> {
    const START: &str = "rule ";
    const NEXT: &str = "; rule ";
    let mut from = if why.starts_with(START) { Some(0) } else { None };
    std::iter::from_fn(move || {
        loop {
            let at = from?;
            let rest = &why[at..];
            let end = rest.find(NEXT).unwrap_or(rest.len());
            from = if end < rest.len() { Some(at + end + 2) } else { None };
            let seg = &rest[START.len()..end];
            let Some(name_end) = seg.find(" (") else { continue };
            let after = &seg[name_end + 2..];
            let Some(sev_end) = after.find("): ") else { continue };
            let (name, severity, body) = (&seg[..name_end], &after[..sev_end], &after[sev_end + 3..]);
            if name.is_empty() {
                continue;
            }
            // the note etcdump adds goes last, in brackets of its own
            let (body, note) = match [" (habitual: the clean reference has it)", " (noise on the reference)", " (not measured)"].iter().find(|n| body.ends_with(**n)) {
                Some(n) => (&body[..body.len() - n.len()], n[2..n.len() - 1].trim()),
                None => (body, ""),
            };
            let (text, technique) = match body.rfind(" [").filter(|_| body.ends_with(']')) {
                Some(open) => (&body[..open], &body[open + 2..body.len() - 1]),
                None => (body, ""),
            };
            return Some(RuleHit { name, severity, why: text, technique, note, at: at + START.len() });
        }
    })
}

/// The `detail` of a row in its parts: the value of the item, and what etcdump writes after
/// it between ` | `: `line=N`, `file_modified=...`, `file_changed=...`, `file_created=...`,
/// `deleted_id=...`, `deleted_at=...`. A part that is not `name=text` with one of those
/// names belongs to the value (a value may hold a ` | ` of its own: a pipe in a command).
pub fn detail_parts(detail: &str) -> (&str, Vec<(&str, &str)>) {
    const NAMES: [&str; 6] = ["line", "file_modified", "file_changed", "file_created", "deleted_id", "deleted_at"];
    let mut parts: Vec<(&str, &str)> = Vec::new();
    let mut value = detail;
    while let Some(i) = value.rfind(" | ") {
        match value[i + 3..].split_once('=').filter(|(name, _)| NAMES.contains(name)) {
            Some(part) => {
                parts.push(part);
                value = &value[..i];
            }
            None => break,
        }
    }
    parts.reverse();
    (value, parts)
}

/// A time as etcdump writes it: `2026-11-03T09:14:31.250000Z`. Empty without a time.
pub fn iso_time(secs: i64, nanos: u32) -> String {
    if secs == NO_TIME {
        return String::new();
    }
    chrono::DateTime::from_timestamp(secs, nanos.min(999_999_999)).map(|t| t.format("%Y-%m-%dT%H:%M:%S%.6fZ").to_string()).unwrap_or_default()
}

/// Days since 1970-01-01 of a date of the Gregorian calendar.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DDTHH:MM:SS[.fffffffff][Z]` as seconds since 1970 and nanoseconds; a space may
/// stand where the `T` does. `None` for anything else.
pub fn parse_iso(s: &[u8]) -> Option<(i64, u32)> {
    fn num(s: &[u8]) -> Option<i64> {
        if s.is_empty() || !s.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(s.iter().fold(0i64, |n, c| n * 10 + (c - b'0') as i64))
    }
    if s.len() < 19 || s[4] != b'-' || s[7] != b'-' || !matches!(s[10], b'T' | b' ') || s[13] != b':' || s[16] != b':' {
        return None;
    }
    let (y, mo, d) = (num(&s[0..4])?, num(&s[5..7])?, num(&s[8..10])?);
    let (h, mi, sec) = (num(&s[11..13])?, num(&s[14..16])?, num(&s[17..19])?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let mut rest = &s[19..];
    let mut nanos = 0u32;
    if let Some(frac) = rest.strip_prefix(b".") {
        let digits = frac.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        for (i, c) in frac[..digits].iter().enumerate().take(9) {
            nanos += (c - b'0') as u32 * 10u32.pow(8 - i as u32);
        }
        rest = &frac[digits..];
    }
    if !(rest.is_empty() || rest == b"Z") {
        return None;
    }
    Some((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec, nanos))
}

/// A time as the window and the tables say it: `2026-11-03 09:14:31.250` with as many
/// digits after the second as `digits` (0 to 9). Empty for a row without a time.
pub fn fmt_time(secs: i64, nanos: u32, digits: usize) -> String {
    if secs == NO_TIME {
        return String::new();
    }
    match chrono::DateTime::from_timestamp(secs, 0) {
        Some(t) => {
            let mut s = t.format("%Y-%m-%d %H:%M:%S").to_string();
            if digits > 0 {
                let frac = format!("{:09}", nanos.min(999_999_999));
                s.push('.');
                s.push_str(&frac[..digits.min(9)]);
            }
            s
        }
        None => String::new(),
    }
}

/// The time of a row with every digit it has and no more.
pub fn fmt_time_full(secs: i64, nanos: u32) -> String {
    let s = fmt_time(secs, nanos, 9);
    if nanos == 0 { s[..s.len().saturating_sub(10)].to_string() } else { s.trim_end_matches('0').to_string() }
}

/// A size in words: `0 B`, `1.5 KB`, `3.2 GB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{} B", bytes) } else { format!("{:.1} {}", v, UNITS[u]) }
}

/// A count with its thousands apart: `1,234,567`.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The number a row is known by: its event columns, as the file has them.
pub fn key_of(event_columns: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    h.write(event_columns);
    h.finish()
}

/// The event columns of a record: up to the comma that ends the fourteenth field.
pub fn event_columns<'a>(rec: &'a [u8], fields: &[(usize, usize)]) -> &'a [u8] {
    &rec[..fields.get(13).map_or(rec.len(), |f| f.1)]
}

/// Opens a timeline for reading, with the reason in the family's codes when it cannot be.
pub fn open(path: &Path) -> Result<(std::fs::File, u64)> {
    let meta = std::fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => SheetError::table(ErrorCode::TableNotFound, path, "no such file"),
        _ => SheetError::table(ErrorCode::TableUnreadable, path, format!("cannot be opened ({e})")),
    })?;
    if meta.is_dir() {
        return Err(SheetError::table(ErrorCode::TableIsDirectory, path, "is a folder; name the timeline.csv etcdump wrote into its output folder (-o)"));
    }
    let file = std::fs::File::open(path).map_err(|e| SheetError::table(ErrorCode::TableUnreadable, path, format!("cannot be opened ({e})")))?;
    if meta.len() == 0 {
        return Err(SheetError::table(ErrorCode::TableEmpty, path, "the file is empty"));
    }
    Ok((file, meta.len()))
}

/// Says whether a header line is etcdump's timeline header, and what it is when it is not.
pub fn check_header(path: &Path, header: &[u8]) -> Result<()> {
    let header = header.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(header);
    if header.contains(&0) || std::str::from_utf8(header).is_err() {
        return Err(SheetError::table(ErrorCode::TableBinary, path, "its first line is not text: this is not a CSV"));
    }
    if header.trim_ascii_start().starts_with(b"{") {
        return Err(SheetError::table(ErrorCode::TableIsJson, path, "this is the JSON lines output (timeline.jsonl, --json), not the CSV timeline: give the timeline.csv written next to it"));
    }
    let mut fields = Vec::new();
    split(header, &mut fields);
    let names: Vec<String> = fields.iter().map(|&(a, b)| text(&header[a..b]).trim().to_string()).collect();
    if names.iter().map(String::as_str).eq(NAMES) {
        return Ok(());
    }
    let joined = names.join(",");
    if SUMMARY_HEADERS.iter().any(|h| joined.starts_with(h)) {
        return Err(SheetError::table(ErrorCode::TableIsSummary, path, "this is a table written from a timeline (--density-out, --areas-out, --rules-out, --users-out, --files-out), not a timeline: give the timeline itself with --ui-timeline"));
    }
    if names.len() != COLUMNS {
        return Err(SheetError::table(ErrorCode::TableColumnCount, path, format!("its header has {} column(s), a timeline of etcdump has {}", names.len(), COLUMNS)));
    }
    let other = names.iter().zip(NAMES).find(|(a, b)| a.as_str() != *b).map(|(a, b)| format!("`{}` where `{}` goes", a, b)).unwrap_or_default();
    Err(SheetError::table(ErrorCode::TableNotEtcdump, path, format!("its header is not etcdump's ({other}): the timeline of another tool")))
}

/// Checks that a file is a timeline of etcdump by its header alone, without reading its rows.
pub fn check_file(path: &Path) -> Result<()> {
    let (file, _) = open(path)?;
    let mut recs = Records::with_room(file, 1 << 12);
    loop {
        match recs.next() {
            Ok(Some(([], _))) => continue,
            Ok(Some((header, _))) => return check_header(path, header),
            Ok(None) => return Err(SheetError::table(ErrorCode::TableEmpty, path, "the file has no header line")),
            Err(e) => return Err(SheetError::table(ErrorCode::TableReadFailed, path, format!("reading failed ({e})"))),
        }
    }
}

/// Reads timelines into one table, in time order. Rows without the 19 columns are left
/// out and rows without a readable time are kept apart, both counted in the warnings.
pub fn load(paths: &[PathBuf], progress: &Progress, opts: &LoadOptions) -> Result<(Table, Vec<Warning>)> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut opened = Vec::new();
    let mut total = 0;
    for p in paths {
        let whole = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        if seen.contains(&whole) {
            return Err(SheetError::table(ErrorCode::TableGivenTwice, p, "the same timeline is named twice"));
        }
        seen.push(whole);
        let (file, len) = open(p)?;
        total += len;
        opened.push((p.clone(), file));
    }
    if opened.len() > u16::MAX as usize {
        return Err(SheetError::table(ErrorCode::TableTooLarge, &paths[0], format!("{} timelines at once; one table holds {}", opened.len(), u16::MAX)));
    }
    progress.total.store(total, Ordering::Relaxed);
    progress.bytes.store(0, Ordering::Relaxed);
    progress.rows.store(0, Ordering::Relaxed);

    let mut t = Table { syms: Symbols::new(), ..Default::default() };
    let mut warnings = Vec::new();
    let mut fields: Vec<(usize, usize)> = Vec::new();
    let mut sorted = true;
    let mut last = (i64::MIN, 0u32);
    let mut done_bytes = 0u64;
    // the last text of each column is tried first: rows that follow each other mostly say
    // the same computer, user and area
    let mut recent: [(Sym, String); SYM_COLS] = std::array::from_fn(|_| (0, String::new()));
    const SYM_FIELDS: [usize; SYM_COLS] = [1, 2, 3, 4, 5, 6, 9, 10, 13, 14, 16];

    for (file_ix, (path, file)) in opened.into_iter().enumerate() {
        let before = stamp(&path);
        let mut recs = Records::new(file);
        let read_err = |e: std::io::Error| SheetError::table(ErrorCode::TableReadFailed, &path, format!("reading failed ({e})"));
        // the header is the first line that is not blank
        loop {
            match recs.next().map_err(read_err)? {
                Some(([], _)) => continue,
                Some((header, _)) => break check_header(&path, header)?,
                None => return Err(SheetError::table(ErrorCode::TableEmpty, &path, "the file has no header line")),
            }
        }
        let mut info = FileInfo { path: path.clone(), rows: 0, skipped: 0, no_time: 0, bad_time: 0, stamp: before };
        let mut record = 0u64;
        let mut n = 0u32;
        loop {
            let consumed = recs.consumed();
            let Some((rec, _)) = recs.next().map_err(read_err)? else { break };
            if rec.is_empty() {
                continue;
            }
            record += 1;
            n = n.wrapping_add(1);
            if n.is_multiple_of(4096) {
                progress.bytes.store(done_bytes + consumed, Ordering::Relaxed);
                progress.rows.store(t.rows.len() as u64, Ordering::Relaxed);
                if progress.cancel.load(Ordering::Relaxed) {
                    return Err(SheetError::table(ErrorCode::TableLoadCancelled, &path, "the reading was stopped"));
                }
            }
            split(rec, &mut fields);
            if fields.len() < COLUMNS {
                info.skipped += 1;
                continue;
            }
            if t.rows.len() as u64 >= opts.max_rows {
                return Err(SheetError::table(ErrorCode::TableTooLarge, &path, format!("more than {} rows: one table does not hold them. Narrow the timeline first (--filter-out with --ui-from and --ui-to writes a part of it)", thousands(opts.max_rows))));
            }
            let f = |i: usize| text(&rec[fields[i].0..fields[i].1]);
            let (secs, nanos) = match parse_iso(f(0).trim().as_bytes()) {
                Some(t) => t,
                None => {
                    info.no_time += 1;
                    info.bad_time += u64::from(!f(0).trim().is_empty());
                    (NO_TIME, 0)
                }
            };
            if (secs, nanos) < last {
                sorted = false;
            }
            last = (secs, nanos);
            let mut syms = [0 as Sym; SYM_COLS];
            for (k, &i) in SYM_FIELDS.iter().enumerate() {
                let s = f(i);
                syms[k] = if s.is_empty() {
                    0
                } else if recent[k].1 == *s {
                    recent[k].0
                } else {
                    let n = t.syms.get(&s);
                    recent[k] = (n, s.into_owned());
                    n
                };
            }
            let name = t.put_name(&f(7));
            let value = t.put(&f(8));
            let detail = t.put(&f(12));
            let row = Row {
                secs,
                nanos,
                file: file_ix as u16,
                score: f(15).trim().parse::<u8>().unwrap_or(NO_SCORE),
                size: f(11).trim().parse().unwrap_or(0),
                key: key_of(event_columns(rec, &fields)),
                record: record as u32,
                name,
                value,
                detail,
                syms,
            };
            let (verdict, notes) = (f(17), f(18));
            if !verdict.is_empty() || !notes.is_empty() {
                // by the place the row has now; the places are set right after the sort
                t.marks.get_mut().unwrap().insert(t.rows.len() as u32, Mark { verdict: verdict.trim().to_string(), notes: notes.into_owned() });
            }
            t.rows.push(row);
            info.rows += 1;
        }
        done_bytes += recs.consumed();
        progress.bytes.store(done_bytes, Ordering::Relaxed);
        if info.rows == 0 && info.skipped > 0 {
            return Err(SheetError::table(ErrorCode::TableRowColumns, &path, format!("none of its {} row(s) has the {} columns of the header: the file is damaged or was cut", info.skipped, COLUMNS)));
        }
        if info.skipped > 0 {
            warnings.push(Warning { code: ErrorCode::TableRowColumns, path: path.clone(), count: info.skipped, message: format!("{} row(s) without the {} columns were left out", thousands(info.skipped), COLUMNS) });
        }
        // an empty time is how etcdump writes a file with no usable time: no problem
        if info.bad_time > 0 {
            warnings.push(Warning { code: ErrorCode::TableRowTime, path: path.clone(), count: info.bad_time, message: format!("{} row(s) have a timestamp that cannot be read: they are shown as rows with no time, and left out of any time range", thousands(info.bad_time)) });
        }
        t.files.push(info);
    }

    t.in_order = sorted;
    if !sorted {
        // a stable sort: rows of the same instant keep the order of the files
        use rayon::prelude::*;
        let marks = std::mem::take(t.marks.get_mut().unwrap());
        let mut order: Vec<u32> = (0..t.rows.len() as u32).collect();
        let rows = &t.rows;
        order.par_sort_by_key(|&i| (rows[i as usize].secs, rows[i as usize].nanos));
        if !marks.is_empty() {
            let mut now = HashMap::with_capacity(marks.len());
            for (place, &was) in order.iter().enumerate() {
                if let Some(m) = marks.get(&was) {
                    now.insert(place as u32, m.clone());
                }
            }
            *t.marks.get_mut().unwrap() = now;
        }
        t.rows = order.iter().map(|&i| rows[i as usize]).collect();
    }
    let first = t.rows.iter().find(|r| r.has_time()).map(|r| r.secs);
    t.span = first.zip(t.rows.last().filter(|r| r.has_time()).map(|r| r.secs));
    let (sig, cand) = (t.syms.find("significant"), t.syms.find("candidate"));
    let mut counts: [Vec<u64>; FACETS.len()] = std::array::from_fn(|_| vec![0; t.syms.len()]);
    for (i, r) in t.rows.iter().enumerate() {
        let h = r.sym(Col::Hunt);
        if h != 0 && (Some(h) == sig || Some(h) == cand) {
            t.flagged.push(i as u32);
            t.significant += u64::from(Some(h) == sig);
        }
        for (k, c) in FACETS.iter().enumerate() {
            counts[k][r.sym(*c) as usize] += 1;
        }
        t.any_hunt |= h != 0;
        t.any_size |= r.size != 0;
    }
    t.any_event_id = t.rows.iter().any(|r| !matches!(t.syms.text(r.sym(Col::EventId)), "" | "0"));
    for (k, c) in counts.into_iter().enumerate() {
        let mut f: Facet = c.into_iter().enumerate().filter(|(_, n)| *n > 0).map(|(s, n)| (s as Sym, n)).collect();
        f.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| t.syms.text(a.0).cmp(t.syms.text(b.0))));
        t.facets[k] = f;
    }
    progress.rows.store(t.rows.len() as u64, Ordering::Relaxed);
    Ok((t, warnings))
}

/// A record of a timeline file as the file has it, when it is still the row it was.
pub fn record_text(path: &Path, record: u32, key: u64) -> Result<String> {
    let (file, _) = open(path)?;
    let mut recs = Records::new(file);
    let mut fields = Vec::new();
    let mut n = 0u64;
    loop {
        match recs.next() {
            Ok(Some((rec, _))) => {
                if rec.is_empty() {
                    continue;
                }
                if n == record as u64 {
                    split(rec, &mut fields);
                    if key_of(event_columns(rec, &fields)) != key {
                        break;
                    }
                    return Ok(String::from_utf8_lossy(rec).into_owned());
                }
                n += 1;
            }
            Ok(None) => break,
            Err(e) => return Err(SheetError::table(ErrorCode::TableReadFailed, path, format!("reading failed ({e})"))),
        }
    }
    Err(SheetError::table(ErrorCode::TableChangedOnDisk, path, "the file is not as it was when it was opened (another program wrote it): open it again"))
}

/// Timelines written into a folder for tests of this crate.
#[cfg(test)]
pub mod testing {
    use super::*;

    pub fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("etcdump_sheet_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The header as etcdump writes it.
    pub fn header() -> String {
        crate::timeline::header_line()
    }

    /// What a row of a test timeline says, apart from its time.
    #[derive(Clone, Debug)]
    pub struct R<'a> {
        pub computer: &'a str,
        pub artifact: &'a str,
        pub event_id: u32,
        pub state: &'a str,
        pub user: &'a str,
        pub area: &'a str,
        pub path: &'a str,
        pub key: &'a str,
        pub itype: &'a str,
        pub time_source: &'a str,
        pub size: u64,
        pub detail: &'a str,
        pub source: &'a str,
        pub hunt: &'a str,
        pub score: &'a str,
        pub why: &'a str,
    }

    impl Default for R<'_> {
        fn default() -> Self {
            R { computer: "WS01", artifact: "etc:ssh", event_id: 0, state: "live", user: "alice", area: "ssh", path: "etc/x", key: "Path", itype: "directive", time_source: "modified", size: 1, detail: "", source: "web01.tar.gz/home/alice/.ssh/config", hunt: "", score: "", why: "" }
        }
    }

    /// One row of a timeline as etcdump writes it (texts in quotes, numbers bare), without
    /// its line break. The tail is bare when nothing judged the row.
    pub fn row(time: &str, r: &R) -> String {
        let q = crate::timeline::quote;
        let head = format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{}", q(time), q(r.computer), q(r.artifact), r.event_id, q(r.state), q(r.user), q(r.area), q(r.path), q(r.key), q(r.itype), q(r.time_source), r.size, q(r.detail), q(r.source));
        if r.hunt.is_empty() && r.score.is_empty() && r.why.is_empty() {
            return format!("{head},,,,,");
        }
        format!("{head},{},{},{},,", q(r.hunt), r.score, q(r.why))
    }

    /// The two rules that fire in a test timeline, as `hunt_why` says them.
    pub const WHY_HIGH: &str = "rule LNX-RUNS-FROM-TEMP (high): a scheduled, start-up or login item runs a program from a temporary folder [T1053.003]";
    pub const WHY_LOW: &str = "rule LNX-USER-CRONTAB (low): a user has a crontab [T1053.003]";

    /// The areas of a test timeline, which go round in fives, and the file each is read from.
    pub const AREAS: [&str; 5] = ["systemd", "cron", "ssh", "systemd", "shell"];
    pub const SOURCES: [&str; 5] = ["web01.tar.gz/etc/systemd/system/suite.service", "web01.tar.gz/etc/cron.d/suite", "web01.tar.gz/home/alice/.ssh/config", "web01.tar.gz/etc/systemd/system/suite.service", "web01.tar.gz/home/alice/.bashrc"];
    pub const TYPES: [&str; 5] = ["directive", "directive", "command", "cron_job", "setting"];

    /// A timeline of `n` rows a minute apart on two computers; every tenth row is flagged
    /// twice over (rows 3 and 7 of each ten: a high rule and a low one), one row in four was
    /// read from a deleted file and one in eight from a snapshot, the area and the type of
    /// item go round in fives, each row is of a file of its own under etc/vendor/suite/conf.d,
    /// and the last row of each ten has no key and no type.
    pub fn body(n: usize, breaks: &str) -> String {
        let mut s = header();
        s.push_str(breaks);
        for i in 0..n {
            let (hunt, score, why) = match i % 10 {
                3 => ("significant", "87", WHY_HIGH),
                7 => ("candidate", "41", WHY_LOW),
                _ => ("", "", ""),
            };
            let path = format!("etc/vendor/suite/conf.d/key{:04}.{}", i, if i % 3 == 0 { "run" } else { "svc" });
            let bare = i % 10 == 9;
            let detail = if bare { "<empty>".to_string() } else { format!("target_id={}; machine=ws01", 1000 + i) };
            let time = format!("2026-11-03T{:02}:{:02}:00.000000Z", i / 60 % 24, i % 60);
            let state = if i % 4 == 1 { "deleted" } else if i % 8 == 6 { "vss" } else { "live" };
            let area = AREAS[i % 5];
            let artifact = format!("etc:{}{}", area, match state { "deleted" => ":deleted", "vss" => ":vss", _ => "" });
            let r = R {
                computer: if i % 2 == 0 { "WS01" } else { "SRV01" },
                artifact: &artifact,
                event_id: 0,
                state,
                user: if i % 3 == 0 { "alice" } else { "bob" },
                area,
                path: &path,
                key: if bare { "" } else if i % 5 == 4 { "Enabled" } else { "ExecStart" },
                itype: if bare { "" } else { TYPES[i % 5] },
                time_source: if i % 5 == 4 { "changed" } else { "modified" },
                size: if bare { 0 } else { 100 + i as u64 },
                detail: &detail,
                source: SOURCES[i % 5],
                hunt,
                score,
                why,
            };
            s.push_str(&row(&time, &r));
            s.push_str(breaks);
        }
        s
    }

    pub fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, body).unwrap();
        p
    }

    pub fn read(paths: &[PathBuf]) -> Table {
        load(paths, &Progress::default(), &LoadOptions::default()).unwrap().0
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn code(e: Result<(Table, Vec<Warning>)>) -> ErrorCode {
        match e {
            Err(e) => e.code(),
            Ok(_) => panic!("the read was expected to fail"),
        }
    }

    fn try_load(p: &Path) -> Result<(Table, Vec<Warning>)> {
        load(&[p.to_path_buf()], &Progress::default(), &LoadOptions::default())
    }

    #[test]
    fn the_columns_are_the_nineteen_of_the_header_in_its_order() {
        let header = header();
        let written: Vec<&str> = header.split(',').map(|c| c.trim_matches('"')).collect();
        assert_eq!(written, NAMES, "the names here are the header etcdump writes");
        assert_eq!(plain_header().split(',').count(), COLUMNS);
        for c in Col::ALL {
            assert_eq!(Col::parse(c.name()), Some(c));
            assert_eq!(Col::ALL[c.index()], c);
        }
        assert_eq!(&NAMES[14..], ["hunt", "hunt_score", "hunt_why", "verdict", "notes"], "the tail of the family");
        for (short, col) in [("PATH", Col::Path), ("file", Col::Path), ("KEY", Col::Key), ("item", Col::Key), ("name", Col::Key), ("type", Col::ItemType), ("value", Col::Detail), ("data", Col::Detail), ("host", Col::Computer), ("kind", Col::Artifact), ("id", Col::EventId), ("source", Col::SourceFile), ("evidence", Col::SourceFile), ("score", Col::Score), ("why", Col::Why), ("note", Col::Notes), ("time", Col::Time)] {
            assert_eq!(Col::parse(short), Some(col), "{short}");
            assert!(Col::ALIASES.contains(&short.to_lowercase()), "{short} is in the help of a filter");
        }
        assert_eq!(Col::parse("command"), None);
        assert_eq!(Col::ALL.iter().filter(|c| c.is_sym()).count(), SYM_COLS);
    }

    #[test]
    fn a_timeline_is_read_row_for_row() {
        let d = dir("read");
        for breaks in ["\n", "\r\n"] {
            let p = write(&d, "t.csv", &body(50, breaks));
            let (t, warnings) = try_load(&p).unwrap();
            assert!(warnings.is_empty());
            assert_eq!(t.rows.len(), 50);
            assert_eq!(t.files[0].rows, 50);
            assert_eq!(t.cell(0, Col::Time), "2026-11-03T00:00:00.000000Z");
            assert_eq!(t.cell(1, Col::Computer), "SRV01");
            assert_eq!(t.cell(3, Col::Hunt), "significant");
            assert_eq!(t.cell(3, Col::Score), "87");
            assert_eq!(t.cell(3, Col::Why), "rule LNX-RUNS-FROM-TEMP (high): a scheduled, start-up or login item runs a program from a temporary folder [T1053.003]");
            assert_eq!(t.cell(4, Col::Path), "etc/vendor/suite/conf.d/key0004.svc");
            assert_eq!(t.cell(4, Col::Detail), "target_id=1004; machine=ws01");
            assert_eq!(t.cell(4, Col::Size), "104");
            assert_eq!(t.cell(4, Col::TimeSource), "changed");
            assert_eq!(t.cell(4, Col::Artifact), "etc:shell");
            assert_eq!(t.cell(4, Col::EventId), "0");
            assert_eq!(t.cell(4, Col::Key), "Enabled");
            assert_eq!(t.cell(4, Col::ItemType), "setting");
            assert_eq!(t.cell(4, Col::Area), "shell");
            assert_eq!(t.cell(3, Col::User), "alice");
            assert_eq!(t.cell(5, Col::State), "deleted");
            assert_eq!(t.cell(5, Col::Artifact), "etc:systemd:deleted");
            assert_eq!(t.cell(6, Col::State), "vss");
            assert_eq!(t.cell(5, Col::SourceFile), "web01.tar.gz/etc/systemd/system/suite.service");
            // the last row of each ten has no key and no type
            assert_eq!((t.cell(9, Col::Artifact).as_ref(), t.cell(9, Col::Key).as_ref(), t.cell(9, Col::ItemType).as_ref(), t.cell(9, Col::Size).as_ref(), t.cell(9, Col::Detail).as_ref()), ("etc:shell:deleted", "", "", "0", "<empty>"));
            assert_eq!(t.rows[4].size, 104);
            assert_eq!((t.name(&t.rows[4]), t.value(&t.rows[4]), t.detail(&t.rows[4])), ("etc/vendor/suite/conf.d/key0004.svc", "Enabled", "target_id=1004; machine=ws01"));
            assert_eq!(t.rows[0].record, 1, "the header is record 0");
            assert_eq!(t.flagged, [3, 7, 13, 17, 23, 27, 33, 37, 43, 47]);
            assert_eq!(t.significant, 5);
            let t0 = parse_iso(b"2026-11-03T00:00:00Z").unwrap().0;
            assert_eq!(t.span, Some((t0, t0 + 49 * 60)));
            let hosts: Vec<(&str, u64)> = t.facet(Col::Computer).iter().map(|&(s, n)| (t.syms.text(s), n)).collect();
            assert_eq!(hosts, [("SRV01", 25), ("WS01", 25)]);
            let actions: Vec<(&str, u64)> = t.facet(Col::ItemType).iter().map(|&(s, n)| (t.syms.text(s), n)).collect();
            assert_eq!(actions, [("directive", 20), ("command", 10), ("cron_job", 10), ("", 5), ("setting", 5)]);
            assert!(t.facet(Col::Path).is_empty(), "only the columns of FACETS are counted");
            for c in FACETS {
                assert_eq!(t.facet(c).iter().map(|f| f.1).sum::<u64>(), 50, "{c:?}");
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A row as etcdump's own writer has it.
    fn written(ts: &str, state: crate::timeline::State, path: &str, key: &str, itype: &str, size: u64, detail: &str) -> crate::timeline::Row {
        crate::timeline::Row {
            timestamp: ts.into(),
            computer: "WS01".into(),
            artifact: format!("etc:ssh{}", state.artifact_suffix()),
            event_id: 0,
            state,
            user: "bob".into(),
            area: "ssh".into(),
            path: path.into(),
            key: key.into(),
            item_type: itype.into(),
            time_source: "modified".into(),
            size,
            detail: detail.into(),
            source_file: "web01.tar.gz/home/bob/.ssh/config".into(),
            tail: Default::default(),
        }
    }

    #[test]
    fn what_etcdump_itself_writes_is_read_back_cell_for_cell() {
        use crate::timeline::State;
        let d = dir("own");
        let rows = vec![
            written("", State::Deleted, "etc/cron.d/gone", "", "", 0, "<empty>"),
            written("2026-01-02T03:04:05.250000Z", State::Live, "etc/systemd/system/sync.service", "Service.ExecStart \"q\", final", "directive", 12, "/opt/x \"y\".sh, --silent\nsecond line"),
        ];
        let p = d.join("own.csv");
        crate::timeline::write_csv(std::fs::File::create(&p).unwrap(), &rows).unwrap();
        let (t, warnings) = try_load(&p).unwrap();
        assert_eq!(t.rows.len(), 2);
        // the row without a time sorts first, and is no problem: etcdump writes it so
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!((t.files[0].no_time, t.files[0].bad_time), (1, 0));
        assert_eq!(t.cell(0, Col::Path), "etc/cron.d/gone");
        assert_eq!(t.cell(0, Col::State), "deleted");
        assert_eq!(t.cell(0, Col::Artifact), "etc:ssh:deleted");
        assert_eq!(t.cell(0, Col::Detail), "<empty>");
        assert_eq!(t.cell(1, Col::Time), "2026-01-02T03:04:05.250000Z");
        assert_eq!(t.cell(1, Col::Path), "etc/systemd/system/sync.service");
        assert_eq!(t.cell(1, Col::Key), "Service.ExecStart \"q\", final");
        assert_eq!((t.cell(1, Col::TimeSource).as_ref(), t.cell(1, Col::Size).as_ref(), t.cell(1, Col::EventId).as_ref()), ("modified", "12", "0"));
        // etcdump writes a line break inside a value as a space
        assert_eq!(t.cell(1, Col::Detail), "/opt/x \"y\".sh, --silent second line");
        assert_eq!(t.cell(1, Col::SourceFile), "web01.tar.gz/home/bob/.ssh/config");
        for c in [Col::Hunt, Col::Score, Col::Why, Col::Verdict, Col::Notes] {
            assert_eq!(t.cell(1, c), "", "the tail is written empty");
        }
        assert_eq!(t.cell(9, Col::Path), "", "a row that is not there has nothing");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn times_are_read_to_the_nanosecond() {
        assert_eq!(parse_iso(b"1970-01-01T00:00:00Z"), Some((0, 0)));
        assert_eq!(parse_iso(b"2024-02-29T12:35:00Z"), Some((1_709_210_100, 0)));
        assert_eq!(parse_iso(b"2025-01-24T13:56:57.745546Z"), Some((1_737_727_017, 745_546_000)));
        assert_eq!(parse_iso(b"2025-01-24 13:56:57.123456789"), Some((1_737_727_017, 123_456_789)));
        assert_eq!(parse_iso(b"1601-01-01T00:00:00Z"), Some((-11_644_473_600, 0)));
        for bad in ["", "2025-01-24", "2025-13-01T00:00:00Z", "2025-01-24T25:00:00Z", "2025-01-24T13:56:57.Z", "2025-01-24T13:56:57+01:00", "yesterday at nine o'clock"] {
            assert_eq!(parse_iso(bad.as_bytes()), None, "{bad}");
        }
        // what chrono says of the same instants
        for s in ["2000-03-01T00:00:00Z", "1999-12-31T23:59:59Z", "2100-02-28T06:07:08Z", "1900-03-01T00:00:00Z"] {
            let want = chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp();
            assert_eq!(parse_iso(s.as_bytes()), Some((want, 0)), "{s}");
        }
        assert_eq!(fmt_time(1_737_727_017, 745_546_000, 3), "2025-01-24 13:56:57.745");
        assert_eq!(fmt_time_full(1_737_727_017, 745_546_000), "2025-01-24 13:56:57.745546");
        assert_eq!(fmt_time_full(1_737_727_017, 0), "2025-01-24 13:56:57");
        assert_eq!(fmt_time(NO_TIME, 0, 3), "");
        assert_eq!(iso_time(1_737_727_017, 745_546_000), "2025-01-24T13:56:57.745546Z");
        assert_eq!(iso_time(NO_TIME, 0), "");
        // what etcdump's own writer says of the same instant
        assert_eq!(iso_time(1_737_727_017, 745_546_000), evidencefs::time::Timestamp::from_unix(1_737_727_017, 745_546_000).to_rfc3339_micros());
    }

    #[test]
    fn a_file_that_is_not_there_is_table_not_found() {
        let e = try_load(Path::new("/no/such/folder/timeline.csv")).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableNotFound);
        assert!(e.to_string().starts_with("ED730_TABLE_NOT_FOUND: "), "{e}");
    }

    #[test]
    fn a_folder_is_table_is_directory() {
        let d = dir("isdir");
        let e = try_load(&d).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableIsDirectory);
        assert!(e.to_string().contains("ED732_TABLE_IS_DIRECTORY"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_opened_is_table_unreadable() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("unreadable");
        let p = write(&d, "t.csv", &body(3, "\n"));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
        // root reads anything: the test says nothing there
        if std::fs::File::open(&p).is_err() {
            assert_eq!(code(try_load(&p)), ErrorCode::TableUnreadable);
            assert_eq!(check_file(&p).unwrap_err().code(), ErrorCode::TableUnreadable);
        }
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_empty_file_is_table_empty() {
        let d = dir("empty");
        assert_eq!(code(try_load(&write(&d, "t.csv", ""))), ErrorCode::TableEmpty);
        assert_eq!(code(try_load(&write(&d, "blank.csv", "\n\n\n"))), ErrorCode::TableEmpty, "only blank lines: no header");
        assert_eq!(check_file(&write(&d, "blank2.csv", "\r\n")).unwrap_err().code(), ErrorCode::TableEmpty);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_timeline_of_another_tool_is_table_not_etcdump() {
        let d = dir("other");
        let masstin = "time_created,dst_computer,event_type,event_id,logon_type,target_user_name,target_domain_name,src_computer,src_ip,subject_user_name,subject_domain_name,logon_id,detail,log_filename,hunt,hunt_score,hunt_why,verdict,notes\n";
        let e = try_load(&write(&d, "m.csv", masstin)).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableNotEtcdump);
        assert!(e.to_string().contains("`time_created` where `timestamp` goes"), "{e}");
        // caarea's: the same first columns, another after them
        let caarea = "timestamp,computer,artifact,event_id,state,target_username,reserved_1,processname,parentprocessname,subject_username,reserved_2,pid,commandline,source_file,hunt,hunt_score,hunt_why,verdict,notes\n";
        let e = try_load(&write(&d, "c.csv", caarea)).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableNotEtcdump);
        assert!(e.to_string().contains("`target_username` where `user` goes"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_header_of_another_length_is_table_column_count() {
        let d = dir("count");
        let e = try_load(&write(&d, "t.csv", "time,host,what\n1,2,3\n")).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableColumnCount);
        assert!(e.to_string().contains("3 column(s)"), "{e}");
        let more = format!("{},\"extra\"\n", header());
        assert_eq!(code(try_load(&write(&d, "more.csv", &more))), ErrorCode::TableColumnCount);
        let whole = header();
        let fewer = whole.rsplit_once(',').unwrap().0;
        assert_eq!(code(try_load(&write(&d, "fewer.csv", fewer))), ErrorCode::TableColumnCount);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_table_written_from_a_timeline_given_as_one_is_table_is_summary() {
        use crate::sheet::summary::{GroupBy, DENSITY_HEADER};
        let d = dir("summary");
        for (i, h) in [DENSITY_HEADER, GroupBy::Files(crate::sheet::summary::Level::File).header(), GroupBy::Areas.header(), GroupBy::Rules.header()].iter().enumerate() {
            let e = try_load(&write(&d, &format!("s{i}.csv"), &format!("{h}\n"))).unwrap_err();
            assert_eq!(e.code(), ErrorCode::TableIsSummary, "{h}");
            assert!(e.to_string().contains("--ui-timeline"));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_json_lines_output_given_as_a_timeline_is_table_is_json() {
        let d = dir("json");
        let r = written("2026-01-02T03:04:05.250000Z", crate::timeline::State::Live, "etc/x", "Path", "directive", 1, "x");
        let p = d.join("timeline.jsonl");
        crate::timeline::write_json(std::fs::File::create(&p).unwrap(), &[r]).unwrap();
        let e = try_load(&p).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableIsJson);
        assert!(e.to_string().contains("--json"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_binary_file_is_table_binary() {
        let d = dir("binary");
        let p = d.join("t.csv");
        std::fs::write(&p, b"regf\x00\x03\x00\x00\xff\xfe\x00\n").unwrap();
        assert_eq!(code(try_load(&p)), ErrorCode::TableBinary);
        std::fs::write(&p, b"timestamp,\xff\xfe\n").unwrap();
        assert_eq!(code(try_load(&p)), ErrorCode::TableBinary, "not UTF-8");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_without_the_columns_are_left_out_and_counted_as_table_row_columns() {
        let d = dir("rows");
        let mut b = body(4, "\n");
        b.push_str("\"2026-11-03T05:00:00Z\",\"WS01\",\"cut short\"\n");
        b.push_str("another line that is no row\n");
        let (t, warnings) = try_load(&write(&d, "t.csv", &b)).unwrap();
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.files[0].skipped, 2);
        assert_eq!(warnings.len(), 1);
        assert_eq!((warnings[0].code, warnings[0].count), (ErrorCode::TableRowColumns, 2));
        assert!(warnings[0].to_string().starts_with("ED737_TABLE_ROW_COLUMNS: "), "{}", warnings[0]);
        // none good: the file is not a timeline any more
        let none = format!("{}\nno,row,here\nnor,here\n", header());
        assert_eq!(code(try_load(&write(&d, "none.csv", &none))), ErrorCode::TableRowColumns);
        // a header alone is a timeline with no rows, and no error: what etcdump writes of
        // evidence that holds no root
        let (t, w) = try_load(&write(&d, "header.csv", &format!("{}\n", header()))).unwrap();
        assert!(t.rows.is_empty() && w.is_empty() && t.span.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_row_without_a_readable_time_is_kept_and_counted_as_table_row_time() {
        let d = dir("notime");
        let mut b = body(3, "\n");
        b.push_str(&row("", &R { path: "etc/no-time", ..Default::default() }));
        b.push('\n');
        b.push_str(&row("not a time", &R { path: "etc/bad-time", ..Default::default() }));
        b.push('\n');
        let (t, warnings) = try_load(&write(&d, "t.csv", &b)).unwrap();
        assert_eq!(t.rows.len(), 5);
        assert_eq!((warnings.len(), warnings[0].code, warnings[0].count), (1, ErrorCode::TableRowTime, 1), "the empty time is no problem, the unreadable one is");
        assert_eq!((t.files[0].no_time, t.files[0].bad_time), (2, 1));
        // without a time they sort before every other row and are in no time range
        assert!(!t.rows[0].has_time() && !t.rows[1].has_time());
        assert_eq!(t.cell(0, Col::Path), "etc/no-time");
        assert_eq!(t.cell(0, Col::Time), "");
        assert_eq!(t.time_range(Some(0), None), 2..5);
        assert_eq!(t.time_range(None, None), 0..5);
        assert!(t.span.is_some(), "the span is of the rows that have a time");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn more_rows_than_a_table_holds_is_table_too_large() {
        let d = dir("large");
        let p = write(&d, "t.csv", &body(10, "\n"));
        let e = load(&[p], &Progress::default(), &LoadOptions { max_rows: 3 }).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableTooLarge);
        assert!(e.to_string().contains("--filter-out"), "it says what to do: {e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_same_timeline_twice_is_table_given_twice() {
        let d = dir("twice");
        let p = write(&d, "t.csv", &body(3, "\n"));
        let other_way = d.join(".").join("t.csv");
        let e = load(&[p, other_way], &Progress::default(), &LoadOptions::default()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableGivenTwice);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_read_stopped_from_outside_is_table_load_cancelled() {
        let d = dir("cancel");
        let p = write(&d, "t.csv", &body(10_000, "\n"));
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        assert_eq!(load(&[p], &progress, &LoadOptions::default()).unwrap_err().code(), ErrorCode::TableLoadCancelled);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_timelines_become_one_table_in_time_order_and_marks_follow_their_rows() {
        let d = dir("two");
        let mut a = format!("{}\n", header());
        let mut b = a.clone();
        for (body, host, minutes) in [(&mut a, "WS01", [1, 3, 5]), (&mut b, "SRV01", [0, 2, 4])] {
            for m in minutes {
                let object = format!("etc/f{m}");
                let mut r = row(&format!("2026-11-03T10:{:02}:00.000000Z", m), &R { computer: host, path: &object, ..Default::default() });
                if m == 4 || m == 1 {
                    r = format!("{},\"suspicious\",\"with a note\"", r.strip_suffix(",,").unwrap());
                }
                body.push_str(&r);
                body.push('\n');
            }
        }
        let t = read(&[write(&d, "a.csv", &a), write(&d, "b.csv", &b)]);
        let names: Vec<String> = (0..6).map(|i| t.cell(i, Col::Path).into_owned()).collect();
        assert_eq!(names, ["etc/f0", "etc/f1", "etc/f2", "etc/f3", "etc/f4", "etc/f5"]);
        assert!(!t.in_order);
        assert_eq!(t.rows.iter().map(|r| r.file).collect::<Vec<_>>(), [1, 0, 1, 0, 1, 0]);
        assert_eq!(t.mark(1), Mark { verdict: "suspicious".into(), notes: "with a note".into() });
        assert_eq!(t.mark(4), Mark { verdict: "suspicious".into(), notes: "with a note".into() });
        assert!(t.mark(0).is_empty() && t.mark(2).is_empty());
        assert_eq!(t.marked(), 2);
        assert_eq!(t.cell(4, Col::Verdict), "suspicious");
        assert_eq!(t.cell(4, Col::Notes), "with a note");
        // each row still knows where it was in its own file
        assert_eq!((t.rows[4].file, t.rows[4].record), (1, 3));
        assert_eq!(t.find_record(1, 3, t.rows[4].key), Some(4));
        assert_eq!(t.find_record(1, 9, t.rows[4].key), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_mark_set_is_read_back_and_an_empty_one_takes_it_off() {
        let d = dir("setmark");
        let t = read(&[write(&d, "t.csv", &body(5, "\n"))]);
        t.set_mark(2, Mark { verdict: "benign".into(), notes: String::new() });
        assert_eq!((t.marked(), t.mark(2).verdict.as_str()), (1, "benign"));
        assert_eq!(t.marks().len(), 1);
        t.set_mark(2, Mark::default());
        assert_eq!(t.marked(), 0);
        assert!(Mark::default().is_empty() && !Mark { verdict: String::new(), notes: "n".into() }.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn progress_reaches_the_end_of_the_file() {
        let d = dir("progress");
        let p = write(&d, "t.csv", &body(9000, "\r\n"));
        let progress = Progress::default();
        assert_eq!(progress.share(), 0.0, "nothing read yet");
        let (t, _) = load(std::slice::from_ref(&p), &progress, &LoadOptions::default()).unwrap();
        assert_eq!(progress.bytes.load(Ordering::Relaxed), std::fs::metadata(&p).unwrap().len());
        assert_eq!(progress.rows.load(Ordering::Relaxed), 9000);
        assert_eq!(progress.share(), 1.0);
        assert_eq!(t.rows.len(), 9000);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_header_a_spreadsheet_rewrote_is_still_the_header() {
        let d = dir("bom");
        // a byte order mark, and the names without their quotes
        let b = format!("\u{feff}{}\r\n{}\r\n", plain_header(), row("2026-11-03T10:00:00Z", &R::default()));
        let t = read(&[write(&d, "t.csv", &b)]);
        assert_eq!(t.rows.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_path_is_cut_at_a_depth_and_split_at_its_file() {
        let unit = "etc/systemd/system/sync.service";
        assert_eq!(path_prefix(unit, 1), "etc");
        assert_eq!(path_prefix(unit, 2), "etc/systemd");
        assert_eq!(path_prefix(unit, 4), unit);
        assert_eq!(path_prefix(unit, 9), unit, "a file higher than the depth is itself");
        assert_eq!(path_prefix(unit, 0), unit);
        assert_eq!(path_prefix("", 2), "", "a row with no file");
        assert_eq!(path_prefix("ñandú/año/día", 2), "ñandú/año");
        // a name may hold a backslash on Linux: only the slash parts a path
        assert_eq!(path_prefix("home/a\\b/c/d", 2), "home/a\\b");
        assert_eq!(path_split(unit), ("etc/systemd/system/", "sync.service"));
        assert_eq!(path_split("passwd"), ("", "passwd"));
        assert_eq!(path_split(""), ("", ""));
        assert_eq!((path_depth(""), path_depth("passwd"), path_depth(unit)), (0, 1, 4));
    }

    #[test]
    fn sizes_and_counts_are_said_in_words() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_text_longer_than_a_megabyte_is_cut_at_a_character_and_the_row_kept() {
        let d = dir("long");
        let long = "ñ".repeat(600_000);
        let b = format!("{}\n{}\n", header(), row("2026-11-03T10:00:00Z", &R { path: &long, detail: "kept", ..Default::default() }));
        let t = read(&[write(&d, "t.csv", &b)]);
        assert_eq!(t.rows.len(), 1);
        let name = t.cell(0, Col::Path);
        assert!(name.len() <= LEN_MAX && name.chars().all(|c| c == 'ñ') && name.len() > 1_000_000);
        assert_eq!(t.cell(0, Col::Detail), "kept");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_record_is_read_again_as_the_file_has_it_or_table_changed_on_disk() {
        let d = dir("record");
        let p = write(&d, "t.csv", &body(5, "\r\n"));
        let t = read(std::slice::from_ref(&p));
        let line = record_text(&p, t.rows[2].record, t.rows[2].key).unwrap();
        assert!(line.starts_with("\"2026-11-03T00:02:00.000000Z\",\"WS01\","), "{line}");
        // another program wrote the file: the record at that place is another row
        write(&d, "t.csv", &body(5, "\r\n").replace("key0002", "other"));
        assert_eq!(record_text(&p, t.rows[2].record, t.rows[2].key).unwrap_err().code(), ErrorCode::TableChangedOnDisk);
        assert_eq!(record_text(&p, 99, 1).unwrap_err().code(), ErrorCode::TableChangedOnDisk);
        std::fs::remove_file(&p).unwrap();
        assert_eq!(record_text(&p, 1, 1).unwrap_err().code(), ErrorCode::TableNotFound);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_stamp_of_a_file_tells_a_write_of_another_program() {
        let d = dir("stamp");
        let p = write(&d, "t.csv", &body(2, "\n"));
        let before = stamp(&p).unwrap();
        assert_eq!(read(std::slice::from_ref(&p)).files[0].stamp, Some(before));
        write(&d, "t.csv", &body(3, "\n"));
        assert_ne!(stamp(&p).unwrap().0, before.0, "its length changed");
        assert!(stamp(&d.join("none.csv")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
