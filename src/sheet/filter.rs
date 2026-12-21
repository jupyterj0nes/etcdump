//! Narrowing the rows of a table: a time range, the rows agentc00pr named, and terms, all
//! of which a row must pass. The window and the command line build the same filter, so
//! what is seen in one is what the other writes.
//!
//! A term is `column:text` (the column contains the text, letters in any case),
//! `column=text` (it is that text), `column!=text`, `path^folder` (the row is of that file,
//! or of a file under that folder), or for `size` and `hunt_score` a comparison
//! (`size>10k`, `hunt_score>=50`). `rule=NAME`, `severity=high` and `technique=T1053.003`
//! ask about the rules that fired on the row, which `hunt_why` names. A `-` before a term
//! leaves out the rows that pass it. `a|b` after the operator is either of the two. A word
//! alone is looked for in the three texts a configuration row is read by: the path, the key
//! and the detail. Quotes keep spaces together: `value:"NOPASSWD: ALL"`.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};

use super::agentlink::Named;
use super::table::{rule_hits, Col, Mark, Row, Table, NO_SCORE, VERDICTS};
use crate::sheet::err::{ErrorCode, Result, SheetError};

/// The states of the hunt, as the `hunt` column says them.
pub const HUNT_STATES: [&str; 3] = ["significant", "candidate", "habitual"];

/// How a row was obtained, as the `state` column says it.
pub const STATES: [&str; 3] = [STATE_LIVE, STATE_VSS, STATE_DELETED];

/// The words of the `state` column, as `timeline::State::text` writes them.
pub const STATE_LIVE: &str = "live";
pub const STATE_VSS: &str = "vss";
pub const STATE_DELETED: &str = "deleted";

/// The most terms and the most characters of a filter.
pub const MOST_TERMS: usize = 64;
pub const MOST_CHARS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `:` the column contains the text.
    Has,
    /// `=` the column is the text.
    Is,
    Gt,
    Ge,
    Lt,
    Le,
    /// `^` the path is this file, or a file under this folder.
    Under,
    /// A word alone: the path, the key or the detail contains it.
    Any,
    /// `rule=NAME`: a rule of that name fired on the row; `rule:TEXT`: one whose name
    /// contains the text. Read out of `hunt_why`.
    RuleIs,
    RuleHas,
    /// `severity=high`: a rule of that severity fired on the row.
    SeverityIs,
    /// `technique=T1053.003`: a rule of that technique fired on the row;
    /// `technique:T1053`: one whose technique contains the text.
    TechniqueIs,
    TechniqueHas,
}

/// The severities a rule has, as `hunt_why` writes them.
pub const SEVERITIES: [&str; 3] = ["high", "medium", "low"];

impl Op {
    fn text(self) -> &'static str {
        match self {
            Op::Has => ":",
            Op::Is => "=",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Under => "^",
            Op::Any => "",
            Op::RuleIs | Op::SeverityIs | Op::TechniqueIs => "=",
            Op::RuleHas | Op::TechniqueHas => ":",
        }
    }

    /// What the term is written with before its operator when it is not the name of its
    /// column: `rule`, `severity` and `technique` are read out of `hunt_why`.
    fn part(self) -> Option<&'static str> {
        match self {
            Op::RuleIs | Op::RuleHas => Some("rule"),
            Op::SeverityIs => Some("severity"),
            Op::TechniqueIs | Op::TechniqueHas => Some("technique"),
            _ => None,
        }
    }
}

/// One term of a filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub col: Col,
    pub op: Op,
    /// Any of these passes.
    pub values: Vec<String>,
    /// Leaves out the rows that pass.
    pub not: bool,
}

impl Clause {
    pub fn new(col: Col, op: Op, value: &str) -> Clause {
        Clause { col, op, values: vec![value.to_string()], not: false }
    }

    /// The term as it is typed: what parses back to this clause.
    pub fn text(&self) -> String {
        let quote = |v: &String| if v.is_empty() || v.contains(char::is_whitespace) || v.contains('"') { format!("\"{}\"", v.replace('"', "")) } else { v.clone() };
        if self.op == Op::Any {
            // a word alone, in quotes when it could be read as a term or as two words
            let v = self.values.first().cloned().unwrap_or_default().replace('"', "");
            let plain = !v.is_empty() && !v.starts_with('-') && !v.contains(char::is_whitespace) && !v.contains([':', '=', '<', '>', '^', '!']);
            return format!("{}{}", if self.not { "-" } else { "" }, if plain { v } else { format!("\"{v}\"") });
        }
        let values = self.values.iter().map(quote).collect::<Vec<_>>().join("|");
        format!("{}{}{}{}", if self.not { "-" } else { "" }, self.op.part().unwrap_or(self.col.name()), self.op.text(), values)
    }
}

fn bad(code: ErrorCode, term: &str, message: impl Into<String>) -> SheetError {
    SheetError::filter(code, term, message)
}

/// A size with its unit: `1000`, `10k`, `5M`, `2g` (powers of 1024).
fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (digits, mult) = match s.as_bytes().last()?.to_ascii_lowercase() {
        b'k' => (&s[..s.len() - 1], 1u64 << 10),
        b'm' => (&s[..s.len() - 1], 1 << 20),
        b'g' => (&s[..s.len() - 1], 1 << 30),
        b't' => (&s[..s.len() - 1], 1 << 40),
        _ => (s, 1),
    };
    digits.parse::<u64>().ok()?.checked_mul(mult)
}

/// One term as typed, checked against what its column can be asked.
fn parse_term(raw: &str) -> Result<Clause> {
    let (not, body) = match raw.strip_prefix('-') {
        // a lone `-`, or `-` before a quote or a column: the term is left out
        Some(rest) if !rest.is_empty() => (true, rest),
        _ => (false, raw),
    };
    let unquote = |s: &str| s.replace('"', "");
    // the column: letters and `_` right before an operator
    let name_len = body.bytes().take_while(|c| c.is_ascii_alphabetic() || *c == b'_').count();
    let after = &body[name_len..];
    let op = [("!=", Op::Is, true), (">=", Op::Ge, false), ("<=", Op::Le, false), (":", Op::Has, false), ("=", Op::Is, false), (">", Op::Gt, false), ("<", Op::Lt, false), ("^", Op::Under, false)].into_iter().find(|(text, _, _)| after.starts_with(text));
    let (name, op) = (&body[..name_len], op);
    // no column before an operator, or a single letter (the drive of `C:\Users`): a word
    // looked for in the path, the key and the detail
    let Some((op_text, op, negates)) = op.filter(|_| name_len >= 2) else {
        let word = unquote(if not { body } else { raw });
        if word.is_empty() {
            return Err(bad(ErrorCode::FilterEmptyValue, raw, "nothing to look for"));
        }
        return Ok(Clause { col: Col::Path, op: Op::Any, values: vec![word], not });
    };
    let not = not != negates;
    // what is read out of hunt_why: the rules that fired, their severity, their technique
    if let Some(part) = ["rule", "severity", "technique"].into_iter().find(|p| name.eq_ignore_ascii_case(p)) {
        let values: Vec<String> = after[op_text.len()..].split('|').map(unquote).collect();
        if values.iter().any(|v| v.is_empty()) {
            return Err(bad(ErrorCode::FilterEmptyValue, raw, format!("nothing after `{part}{op_text}`; the rows no rule fired on are asked for with `hunt_why=none`")));
        }
        let op = match (part, op) {
            ("rule", Op::Is) => Op::RuleIs,
            ("rule", Op::Has) => Op::RuleHas,
            ("severity", Op::Is | Op::Has) => {
                if let Some(v) = values.iter().find(|v| !SEVERITIES.contains(&v.to_ascii_lowercase().as_str())) {
                    return Err(bad(ErrorCode::FilterBadSeverity, raw, format!("`{v}` is not a severity: {} (what the rule that fired says of itself; `hunt=significant` asks for the rows a high rule flagged)", SEVERITIES.join(", "))));
                }
                Op::SeverityIs
            }
            ("technique", Op::Is) => Op::TechniqueIs,
            ("technique", Op::Has) => Op::TechniqueHas,
            _ => return Err(bad(ErrorCode::FilterBadOperator, raw, format!("`{}` cannot be asked of `{part}`: write {part}=TEXT or {part}:TEXT", op.text()))),
        };
        return Ok(Clause { col: Col::Why, op, values, not });
    }
    let col = Col::parse(name).ok_or_else(|| {
        let names: Vec<&str> = Col::ALL.iter().map(|c| c.name()).collect();
        bad(ErrorCode::FilterUnknownColumn, raw, format!("`{name}` is not a column. The columns: {}; and the shorter names {}. A text with `:` or `=` in it goes in quotes", names.join(", "), Col::ALIASES))
    })?;
    if col == Col::Time {
        return Err(bad(ErrorCode::FilterTimeColumn, raw, "a time range is not a term of the filter: it goes in --ui-from and --ui-to (in the window, the two boxes of the time range or a drag over the strip)"));
    }
    let value = &after[op_text.len()..];
    let values: Vec<String> = value.split('|').map(unquote).collect();
    if values.iter().any(|v| v.is_empty()) {
        return Err(bad(ErrorCode::FilterEmptyValue, raw, format!("nothing after `{name}{op_text}`; a column that is empty is asked for with `{name}=none`")));
    }
    let numeric = matches!(col, Col::Size | Col::Score);
    if matches!(op, Op::Gt | Op::Ge | Op::Lt | Op::Le) && !numeric {
        return Err(bad(ErrorCode::FilterBadOperator, raw, format!("`{}` compares numbers, and `{}` is text: only size and hunt_score are numbers", op.text(), col.name())));
    }
    if op == Op::Under && col != Col::Path {
        return Err(bad(ErrorCode::FilterBadOperator, raw, format!("`^` asks for a folder and every file under it, and `{}` is not the path: write path^{}", col.name(), &after[op_text.len()..])));
    }
    let lower = |v: &String| v.to_ascii_lowercase();
    match col {
        Col::Size => {
            if let Some(v) = values.iter().find(|v| parse_size(v).is_none()) {
                return Err(bad(ErrorCode::FilterBadNumber, raw, format!("`{v}` is not a size: a number of bytes, or one with k, m, g (size>10k)")));
            }
        }
        Col::Score => {
            if let Some(v) = values.iter().find(|v| v.parse::<u8>().map_or(true, |n| n > 100) && lower(v) != "none") {
                return Err(bad(ErrorCode::FilterBadNumber, raw, format!("`{v}` is not a score: a number from 0 to 100, or none")));
            }
        }
        Col::State if op == Op::Is => {
            if let Some(v) = values.iter().find(|v| !STATES.contains(&lower(v).as_str()) && lower(v) != "none") {
                return Err(bad(ErrorCode::FilterBadState, raw, format!("`{v}` is not a state: {} (read from the file as it is, from a snapshot, from a deleted file or a previous version), or none", STATES.join(", "))));
            }
        }
        Col::Hunt if op == Op::Is => {
            if let Some(v) = values.iter().find(|v| !HUNT_STATES.contains(&lower(v).as_str()) && !["flagged", "none"].contains(&lower(v).as_str())) {
                return Err(bad(ErrorCode::FilterBadHunt, raw, format!("`{v}` is not a state of the hunt: {}, flagged (significant or candidate) or none", HUNT_STATES.join(", "))));
            }
        }
        Col::Verdict if op == Op::Is => {
            if let Some(v) = values.iter().find(|v| !VERDICTS.contains(&lower(v).as_str()) && !["marked", "unmarked", "none"].contains(&lower(v).as_str())) {
                return Err(bad(ErrorCode::FilterBadVerdict, raw, format!("`{v}` is not a verdict: {}, marked (any of them) or none", VERDICTS.join(", "))));
            }
        }
        _ => {}
    }
    // a folder is asked for without the `/` a path typed may start or end with
    let values = if op == Op::Under { values.into_iter().map(|v| v.trim_matches('/').to_string()).collect() } else { values };
    Ok(Clause { col, op: if numeric && op == Op::Has { Op::Is } else { op }, values, not })
}

/// The terms of a filter as typed.
pub fn parse_expr(text: &str) -> Result<Vec<Clause>> {
    if text.chars().count() > MOST_CHARS {
        return Err(bad(ErrorCode::FilterTooLong, &text.chars().take(40).collect::<String>(), format!("a filter of more than {MOST_CHARS} characters")));
    }
    let mut terms: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    terms.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if quoted {
        return Err(bad(ErrorCode::FilterUnterminatedQuote, text, "a quote is opened and never closed"));
    }
    if !cur.is_empty() {
        terms.push(cur);
    }
    if terms.len() > MOST_TERMS {
        return Err(bad(ErrorCode::FilterTooLong, &text.chars().take(40).collect::<String>(), format!("{} terms; a filter has {MOST_TERMS} at most", terms.len())));
    }
    terms.iter().map(|t| parse_term(t)).collect()
}

/// A UTC time as typed: `2026-11-03`, `2026-11-03 14:00`, `2026-11-03 14:00:05`, with a `T`
/// and a `Z` allowed. As the end of a range (`end`), what was not said is its last second:
/// a day ends at 23:59:59, a minute at its second 59.
pub fn parse_time(text: &str, end: bool) -> Result<i64> {
    let t = text.trim().trim_end_matches('Z').replace('T', " ");
    let day = |d: chrono::NaiveDate, h, m, s| d.and_hms_opt(h, m, s).map(|d| d.and_utc().timestamp());
    let got = if let Ok(d) = chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M:%S%.f") {
        Some(d.and_utc().timestamp())
    } else if let Ok(d) = chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M") {
        Some(d.and_utc().timestamp() + if end { 59 } else { 0 })
    } else if let Ok(d) = chrono::NaiveDate::parse_from_str(&t, "%Y-%m-%d") {
        if end { day(d, 23, 59, 59) } else { day(d, 0, 0, 0) }
    } else {
        None
    };
    got.ok_or_else(|| bad(ErrorCode::FilterBadTime, text, "not a UTC time: YYYY-MM-DD, YYYY-MM-DD HH:MM or YYYY-MM-DD HH:MM:SS"))
}

/// What the rows are narrowed by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Seconds since 1970, both in.
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub clauses: Vec<Clause>,
    /// Only the rows that answer to one of these, when any is given.
    pub events: Vec<Named>,
}

impl Filter {
    /// A filter from what the command line gives: `--ui-from`, `--ui-to`, every
    /// `--ui-filter`, and the rows named.
    pub fn from_args(from: Option<&str>, to: Option<&str>, exprs: &[String], events: Vec<Named>) -> Result<Filter> {
        let from = from.map(|s| parse_time(s, false)).transpose()?;
        let to = to.map(|s| parse_time(s, true)).transpose()?;
        match (from, to) {
            (Some(a), Some(b)) if a > b => return Err(bad(ErrorCode::FilterTimeOrder, &format!("{} .. {}", super::table::fmt_time(a, 0, 0), super::table::fmt_time(b, 0, 0)), "the range starts after it ends")),
            _ => {}
        }
        let mut clauses = Vec::new();
        for e in exprs {
            clauses.extend(parse_expr(e)?);
        }
        if clauses.len() > MOST_TERMS {
            return Err(bad(ErrorCode::FilterTooLong, "", format!("{} terms; a filter has {MOST_TERMS} at most", clauses.len())));
        }
        Ok(Filter { from, to, clauses, events })
    }

    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.to.is_none() && self.clauses.is_empty() && self.events.is_empty()
    }

    /// The terms as one text, as `--ui-filter` takes them.
    pub fn expr(&self) -> String {
        self.clauses.iter().map(Clause::text).collect::<Vec<_>>().join(" ")
    }

    /// The same filter as options of the command line (the rows named apart: they go in a
    /// file).
    pub fn args(&self) -> Vec<String> {
        let mut a = Vec::new();
        if let Some(t) = self.from {
            a.extend(["--ui-from".to_string(), super::table::fmt_time(t, 0, 0)]);
        }
        if let Some(t) = self.to {
            a.extend(["--ui-to".to_string(), super::table::fmt_time(t, 0, 0)]);
        }
        if !self.clauses.is_empty() {
            a.extend(["--ui-filter".to_string(), self.expr()]);
        }
        a
    }
}

/// The fast filters of the window: what its buttons and menus hold, turned into the terms
/// the command line would be given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quick {
    pub computers: BTreeSet<String>,
    pub areas: BTreeSet<String>,
    /// The types of item (`account`, `sudo_rule`, `directive`, `cron_job`...).
    pub types: BTreeSet<String>,
    pub users: BTreeSet<String>,
    /// `live`, `vss`, `deleted`; none asks nothing.
    pub states: BTreeSet<String>,
    /// `flagged`, `significant` or `candidate`; empty asks nothing.
    pub hunt: String,
    /// `marked`, `none` or a verdict; empty asks nothing.
    pub verdict: String,
}

impl Quick {
    pub fn is_empty(&self) -> bool {
        *self == Quick::default()
    }

    /// The values chosen of one of the columns with a menu.
    pub fn set(&mut self, col: Col) -> Option<&mut BTreeSet<String>> {
        Some(match col {
            Col::Computer => &mut self.computers,
            Col::Area => &mut self.areas,
            Col::ItemType => &mut self.types,
            Col::User => &mut self.users,
            Col::State => &mut self.states,
            _ => return None,
        })
    }

    pub fn clauses(&self) -> Vec<Clause> {
        let mut out = Vec::new();
        let set = |col, values: &BTreeSet<String>| Clause { col, op: Op::Is, values: values.iter().map(|v| if v.is_empty() { "none".to_string() } else { v.clone() }).collect(), not: false };
        for (col, values) in [(Col::Computer, &self.computers), (Col::Area, &self.areas), (Col::State, &self.states), (Col::User, &self.users), (Col::ItemType, &self.types)] {
            if !values.is_empty() {
                out.push(set(col, values));
            }
        }
        if !self.hunt.is_empty() {
            out.push(Clause::new(Col::Hunt, Op::Is, &self.hunt));
        }
        if !self.verdict.is_empty() {
            out.push(Clause::new(Col::Verdict, Op::Is, &self.verdict));
        }
        out
    }
}

/// Whether `hay` has `needle` in it, letters of ASCII in any case. `needle` in lower case.
pub fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else { return true };
    if hay.len() < needle.len() {
        return false;
    }
    let last = hay.len() - needle.len();
    let mut from = 0;
    while from <= last {
        match memchr::memchr2(first, first.to_ascii_uppercase(), &hay[from..=last]) {
            Some(i) => {
                let at = from + i;
                if hay[at..at + needle.len()].eq_ignore_ascii_case(needle) {
                    return true;
                }
                from = at + 1;
            }
            None => return false,
        }
    }
    false
}

/// Whether a path is the file `folder` or a file under that folder: the same bytes (a
/// Linux path tells capital letters apart), and then nothing or a `/`.
pub fn is_under(path: &[u8], folder: &[u8]) -> bool {
    path.len() >= folder.len() && path[..folder.len()] == *folder && (path.len() == folder.len() || folder.is_empty() || path[folder.len()] == b'/')
}

enum Test {
    /// A column of texts held once: whether each of them passes, worked out once.
    Syms(Col, Vec<bool>),
    /// Passes every row.
    Any,
    NameHas(Vec<Vec<u8>>),
    NameIs(Vec<String>),
    /// The path is one of these files, or under one of these folders.
    NameUnder(Vec<Vec<u8>>),
    ValueHas(Vec<Vec<u8>>),
    ValueIs(Vec<String>),
    /// The path, the key or the detail has one of these in it.
    AnyHas(Vec<Vec<u8>>),
    DetailHas(Vec<Vec<u8>>),
    DetailIs(Vec<String>),
    Size(Op, Vec<u64>),
    /// `None` asks for a row with no score.
    Score(Op, Vec<Option<u8>>),
    Verdict(Op, Vec<String>),
    Notes(Op, Vec<String>),
}

fn compare<T: PartialOrd>(op: Op, have: T, want: T) -> bool {
    match op {
        Op::Gt => have > want,
        Op::Ge => have >= want,
        Op::Lt => have < want,
        Op::Le => have <= want,
        _ => have == want,
    }
}

/// A filter made ready for one table.
pub struct Compiled<'a> {
    t: &'a Table,
    tests: Vec<(Test, bool)>,
    events: &'a [Named],
    marks: &'a HashMap<u32, Mark>,
}

impl<'a> Compiled<'a> {
    pub fn new(t: &'a Table, f: &'a Filter, marks: &'a HashMap<u32, Mark>) -> Compiled<'a> {
        let lower = |c: &Clause| -> Vec<String> { c.values.iter().map(|v| v.to_ascii_lowercase()).collect() };
        let bytes = |c: &Clause| -> Vec<Vec<u8>> { lower(c).into_iter().map(String::into_bytes).collect() };
        let tests = f
            .clauses
            .iter()
            .map(|c| {
                let test = match c.col {
                    Col::Path if c.op == Op::Any => Test::AnyHas(bytes(c)),
                    Col::Path if c.op == Op::Has => Test::NameHas(bytes(c)),
                    Col::Path if c.op == Op::Under => Test::NameUnder(c.values.iter().map(|v| v.clone().into_bytes()).collect()),
                    Col::Path => Test::NameIs(c.values.clone()),
                    Col::Key if c.op == Op::Has => Test::ValueHas(bytes(c)),
                    Col::Key => Test::ValueIs(c.values.clone()),
                    Col::Detail if c.op == Op::Has => Test::DetailHas(bytes(c)),
                    Col::Detail => Test::DetailIs(c.values.clone()),
                    Col::Size => Test::Size(c.op, c.values.iter().filter_map(|v| parse_size(v)).collect()),
                    Col::Score => Test::Score(c.op, c.values.iter().map(|v| v.parse().ok()).collect()),
                    Col::Verdict => Test::Verdict(c.op, lower(c)),
                    Col::Notes => Test::Notes(c.op, lower(c)),
                    // the time is not a term: a clause on it passes every row
                    Col::Time => Test::Any,
                    col => {
                        let wants = lower(c);
                        let passes = |text: &str| -> bool {
                            // the rules that fired on the row, read out of its hunt_why
                            match c.op {
                                Op::RuleIs => return rule_hits(text).any(|h| wants.iter().any(|w| h.name.eq_ignore_ascii_case(w))),
                                Op::RuleHas => return rule_hits(text).any(|h| wants.iter().any(|w| contains_ci(h.name.as_bytes(), w.as_bytes()))),
                                Op::SeverityIs => return rule_hits(text).any(|h| wants.iter().any(|w| h.severity.eq_ignore_ascii_case(w))),
                                Op::TechniqueIs => return rule_hits(text).any(|h| wants.iter().any(|w| h.technique.eq_ignore_ascii_case(w))),
                                Op::TechniqueHas => return rule_hits(text).any(|h| wants.iter().any(|w| contains_ci(h.technique.as_bytes(), w.as_bytes()))),
                                _ => {}
                            }
                            let text_l = text.to_ascii_lowercase();
                            wants.iter().any(|w| match (c.op, col, w.as_str()) {
                                (Op::Has, _, w) => contains_ci(text.as_bytes(), w.as_bytes()),
                                (_, _, "none") => text.is_empty(),
                                (_, Col::Hunt, "flagged") => matches!(text, "significant" | "candidate"),
                                (_, _, w) => text_l == w,
                            })
                        };
                        Test::Syms(col, t.syms.iter().map(|(_, s)| passes(s)).collect())
                    }
                };
                (test, c.not)
            })
            .collect();
        Compiled { t, tests, events: &f.events, marks }
    }

    /// Whether a row passes everything but the time range.
    pub fn passes(&self, row: u32, r: &Row) -> bool {
        for (test, not) in &self.tests {
            let ok = match test {
                Test::Syms(col, allowed) => allowed.get(r.sym(*col) as usize).copied().unwrap_or(false),
                Test::Any => true,
                Test::NameHas(needles) => {
                    let hay = self.t.name_bytes(r);
                    needles.iter().any(|n| contains_ci(hay, n))
                }
                Test::NameIs(wants) => {
                    let name = self.t.name(r);
                    // (a Linux path tells capital letters apart)
                    wants.iter().any(|w| if w.eq_ignore_ascii_case("none") { name.is_empty() } else { name.trim_end() == w.trim_matches('/') })
                }
                Test::NameUnder(keys) => {
                    let name = self.t.name_bytes(r);
                    keys.iter().any(|k| is_under(name, k))
                }
                Test::ValueHas(needles) => {
                    let hay = self.t.value_bytes(r);
                    needles.iter().any(|n| contains_ci(hay, n))
                }
                Test::ValueIs(wants) => {
                    let value = self.t.value(r);
                    wants.iter().any(|w| if w.eq_ignore_ascii_case("none") { value.is_empty() } else { value.eq_ignore_ascii_case(w) })
                }
                Test::AnyHas(needles) => needles.iter().any(|n| contains_ci(self.t.name_bytes(r), n) || contains_ci(self.t.value_bytes(r), n) || contains_ci(self.t.detail_bytes(r), n)),
                Test::DetailHas(needles) => {
                    let hay = self.t.detail_bytes(r);
                    needles.iter().any(|n| contains_ci(hay, n))
                }
                Test::DetailIs(wants) => {
                    let detail = self.t.detail(r);
                    wants.iter().any(|w| if w.eq_ignore_ascii_case("none") { detail.is_empty() } else { detail.eq_ignore_ascii_case(w) })
                }
                Test::Size(op, wants) => wants.iter().any(|w| compare(*op, r.size, *w)),
                Test::Score(op, wants) => wants.iter().any(|w| match w {
                    None => r.score == NO_SCORE,
                    Some(w) => r.score != NO_SCORE && compare(*op, r.score, *w),
                }),
                Test::Verdict(op, wants) => {
                    let v = self.marks.get(&row).map_or("", |m| m.verdict.as_str());
                    wants.iter().any(|w| match (op, w.as_str()) {
                        (Op::Has, w) => contains_ci(v.as_bytes(), w.as_bytes()),
                        (_, "marked") => !v.is_empty(),
                        (_, "unmarked" | "none") => v.is_empty(),
                        (_, w) => v.eq_ignore_ascii_case(w),
                    })
                }
                Test::Notes(op, wants) => {
                    let n = self.marks.get(&row).map_or("", |m| m.notes.as_str());
                    wants.iter().any(|w| match (op, w.as_str()) {
                        (Op::Has, w) => contains_ci(n.as_bytes(), w.as_bytes()),
                        (_, "none") => n.is_empty(),
                        (_, w) => n.eq_ignore_ascii_case(w),
                    })
                }
            };
            if ok == *not {
                return false;
            }
        }
        self.events.is_empty() || self.events.iter().any(|e| e.matches(self.t, r))
    }
}

/// The rows a filter leaves.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Applied {
    /// The rows that pass everything but the time range, in time order: what the strip of
    /// activity over time is drawn from, so the range chosen shows among the rest.
    pub base: Vec<u32>,
    /// The part of `base` inside the time range: the rows shown.
    pub lo: usize,
    pub hi: usize,
}

impl Applied {
    pub fn shown(&self) -> &[u32] {
        &self.base[self.lo..self.hi]
    }
}

/// The part of `base` (rows in time order) from `from` to `to`, both in.
pub fn range_of(t: &Table, base: &[u32], from: Option<i64>, to: Option<i64>) -> (usize, usize) {
    if from.is_none() && to.is_none() {
        return (0, base.len());
    }
    let secs = |i: &u32| t.rows[*i as usize].secs;
    // a row without a time is in no range
    let lo = base.partition_point(|i| secs(i) < from.unwrap_or(i64::MIN + 1).max(i64::MIN + 1));
    let hi = match to {
        Some(to) => base.partition_point(|i| secs(i) <= to),
        None => base.len(),
    };
    (lo, hi.max(lo))
}

/// Narrows a table. Every processor works on it; `cancel` set from outside ends it early,
/// and what comes back then is not to be used.
pub fn apply(t: &Table, f: &Filter, marks: &HashMap<u32, Mark>, cancel: &AtomicBool) -> Applied {
    use rayon::prelude::*;
    let c = Compiled::new(t, f, marks);
    let base: Vec<u32> = if c.tests.is_empty() && c.events.is_empty() {
        (0..t.rows.len() as u32).collect()
    } else {
        (0..t.rows.len() as u32).into_par_iter().with_min_len(4096).filter(|&i| !cancel.load(Ordering::Relaxed) && c.passes(i, &t.rows[i as usize])).collect()
    };
    let (lo, hi) = range_of(t, &base, f.from, f.to);
    Applied { base, lo, hi }
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::*;
    use super::*;

    fn code(text: &str) -> ErrorCode {
        parse_expr(text).unwrap_err().code()
    }

    fn rows(t: &Table, expr: &str) -> Vec<u32> {
        let f = Filter { clauses: parse_expr(expr).unwrap(), ..Default::default() };
        apply(t, &f, &t.marks(), &AtomicBool::new(false)).shown().to_vec()
    }

    #[test]
    fn terms_are_read_as_typed_and_written_back_the_same() {
        let c = parse_expr(r#"computer=WS01|SRV01 -path:"my folder" artifact=etc:cron:deleted size>10k hunt_score>=50 updater "curl http://x y" state=deleted notes!=none path^/etc/systemd/system/ -nopasswd"#).unwrap();
        assert_eq!(c.len(), 11);
        assert_eq!(c[0], Clause { col: Col::Computer, op: Op::Is, values: vec!["WS01".into(), "SRV01".into()], not: false });
        assert_eq!(c[1], Clause { col: Col::Path, op: Op::Has, values: vec!["my folder".into()], not: true });
        assert_eq!(c[2], Clause::new(Col::Artifact, Op::Is, "etc:cron:deleted"), "the value keeps its colons");
        assert_eq!(c[3], Clause::new(Col::Size, Op::Gt, "10k"));
        assert_eq!(c[4], Clause::new(Col::Score, Op::Ge, "50"));
        assert_eq!(c[5], Clause::new(Col::Path, Op::Any, "updater"), "a word alone is looked for in the path, the key and the detail");
        assert_eq!(c[6], Clause::new(Col::Path, Op::Any, "curl http://x y"), "in quotes a text with a colon is a text");
        assert_eq!(c[8], Clause { col: Col::Notes, op: Op::Is, values: vec!["none".into()], not: true });
        assert_eq!(c[9], Clause::new(Col::Path, Op::Under, "etc/systemd/system"), "a folder is asked for without the / it may start or end with");
        assert_eq!(c[10], Clause { col: Col::Path, op: Op::Any, values: vec!["nopasswd".into()], not: true });
        // what a clause says of itself parses back to it
        for clause in &c {
            assert_eq!(parse_expr(&clause.text()).unwrap(), std::slice::from_ref(clause), "{}", clause.text());
        }
        assert_eq!(c[9].text(), "path^etc/systemd/system");
        assert_eq!(c[6].text(), "\"curl http://x y\"", "a word with a colon or a space goes back in quotes");
        assert_eq!(parse_expr("  ").unwrap(), []);
        assert_eq!(parse_expr("/tmp/.x").unwrap()[0].values, ["/tmp/.x"]);
        assert_eq!(parse_expr("systemd/system").unwrap()[0], Clause::new(Col::Path, Op::Any, "systemd/system"), "a path is a word");
        assert_eq!(parse_expr("size:100").unwrap()[0].op, Op::Is, "a number is not contained: it is");
        assert_eq!(parse_expr("path^\"home/alice/my folder\"").unwrap()[0], Clause::new(Col::Path, Op::Under, "home/alice/my folder"), "a folder with a space, in quotes");
        // the shorter names are the columns
        for (short, col) in [("host=WS01", Col::Computer), ("file:cron", Col::Path), ("path:cron", Col::Path), ("key=Port", Col::Key), ("item=Port", Col::Key), ("name:Exec", Col::Key), ("type=directive", Col::ItemType), ("value:tmp", Col::Detail), ("data:tmp", Col::Detail), ("kind:deleted", Col::Artifact), ("why:rare", Col::Why), ("note:x", Col::Notes), ("source:tar", Col::SourceFile), ("evidence:tar", Col::SourceFile), ("score=40", Col::Score), ("id=0", Col::EventId)] {
            assert_eq!(parse_expr(short).unwrap()[0].col, col, "{short}");
        }
    }

    #[test]
    fn a_column_that_is_not_one_is_filter_unknown_column() {
        assert_eq!(code("usr=bob"), ErrorCode::FilterUnknownColumn);
        assert_eq!(code("command:whoami"), ErrorCode::FilterUnknownColumn);
        assert_eq!(code("etc:cron"), ErrorCode::FilterUnknownColumn, "a text with a colon goes in quotes, or after its column");
        assert_eq!(code("http://example.com/x"), ErrorCode::FilterUnknownColumn);
        let e = parse_expr("usr=bob").unwrap_err().to_string();
        assert!(e.starts_with("ED760_FILTER_UNKNOWN_COLUMN: ") && e.contains("item_type") && e.contains("file (path)") && e.contains("rule, severity, technique"), "{e}");
        // in quotes it is a text to look for
        assert_eq!(parse_expr("\"usr=bob\"").unwrap()[0].values, ["usr=bob"]);
        assert_eq!(parse_expr("\"etc:cron\"").unwrap()[0].op, Op::Any);
    }

    #[test]
    fn a_quote_never_closed_is_filter_unterminated_quote() {
        assert_eq!(code("path:\"my folder"), ErrorCode::FilterUnterminatedQuote);
        assert_eq!(code("\""), ErrorCode::FilterUnterminatedQuote);
    }

    #[test]
    fn a_comparison_with_no_number_is_filter_bad_number() {
        assert_eq!(code("size>big"), ErrorCode::FilterBadNumber);
        assert_eq!(code("size=12kb"), ErrorCode::FilterBadNumber);
        assert_eq!(code("hunt_score>=101"), ErrorCode::FilterBadNumber);
        assert_eq!(code("score<x"), ErrorCode::FilterBadNumber);
        assert_eq!(code("size=-1"), ErrorCode::FilterBadNumber);
        assert_eq!(code("size=1.5"), ErrorCode::FilterBadNumber);
        assert!(parse_expr("size>=2g size<1t size<=0 score=none").is_ok());
    }

    #[test]
    fn a_column_with_nothing_after_it_is_filter_empty_value() {
        assert_eq!(code("computer="), ErrorCode::FilterEmptyValue);
        assert_eq!(code("path:"), ErrorCode::FilterEmptyValue);
        assert_eq!(code("path^"), ErrorCode::FilterEmptyValue);
        assert_eq!(code("rule="), ErrorCode::FilterEmptyValue);
        assert_eq!(code("technique:"), ErrorCode::FilterEmptyValue);
        assert_eq!(code("user=bob|"), ErrorCode::FilterEmptyValue);
        assert_eq!(code("\"\""), ErrorCode::FilterEmptyValue);
        assert_eq!(code("-\"\""), ErrorCode::FilterEmptyValue);
    }

    #[test]
    fn a_comparison_on_a_text_column_is_filter_bad_operator() {
        assert_eq!(code("computer>WS01"), ErrorCode::FilterBadOperator);
        assert_eq!(code("path<=x"), ErrorCode::FilterBadOperator);
        assert_eq!(code("event_id>4000"), ErrorCode::FilterBadOperator, "an event id is a name, not an amount");
        // a folder and what is under it is asked of the path alone
        assert_eq!(code("area^cron"), ErrorCode::FilterBadOperator);
        let e = parse_expr("key^etc").unwrap_err().to_string();
        assert!(e.contains("path^etc"), "{e}");
        // the rules that fired are a name, a part of one, or a word
        assert_eq!(code("rule>LNX"), ErrorCode::FilterBadOperator);
        assert_eq!(code("rule^LNX"), ErrorCode::FilterBadOperator);
        assert_eq!(code("severity>low"), ErrorCode::FilterBadOperator);
        assert_eq!(parse_expr("technique!=T1053.003").unwrap()[0].text(), "-technique=T1053.003", "!= leaves out, as on a column");
    }

    #[test]
    fn a_time_that_is_not_one_is_filter_bad_time() {
        for bad in ["yesterday", "03/11/2026", "2026-13-01", "2026-11-03 25:00", ""] {
            assert_eq!(parse_time(bad, false).unwrap_err().code(), ErrorCode::FilterBadTime, "{bad}");
        }
        let day = parse_time("2026-11-03", false).unwrap();
        assert_eq!(parse_time("2026-11-03", true).unwrap(), day + 86_399, "a day given as the end of a range is its last second");
        assert_eq!(parse_time("2026-11-03 14:05", false).unwrap(), day + 14 * 3600 + 300);
        assert_eq!(parse_time("2026-11-03 14:05", true).unwrap(), day + 14 * 3600 + 359);
        assert_eq!(parse_time("2026-11-03T14:05:07Z", true).unwrap(), day + 14 * 3600 + 307);
        assert_eq!(parse_time("2026-11-03 14:05:07.250", false).unwrap(), day + 14 * 3600 + 307);
        assert_eq!(parse_time("2026-11-03T14:05:07.250000Z", false).unwrap(), day + 14 * 3600 + 307, "as the timeline writes it");
    }

    #[test]
    fn a_range_that_starts_after_it_ends_is_filter_time_order() {
        let e = Filter::from_args(Some("2026-11-04"), Some("2026-11-03"), &[], Vec::new()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::FilterTimeOrder);
        assert!(Filter::from_args(Some("2026-11-03"), Some("2026-11-03"), &[], Vec::new()).is_ok(), "one day is a range");
        assert_eq!(Filter::from_args(Some("x"), None, &[], Vec::new()).unwrap_err().code(), ErrorCode::FilterBadTime);
        assert_eq!(Filter::from_args(None, Some("x"), &[], Vec::new()).unwrap_err().code(), ErrorCode::FilterBadTime);
    }

    #[test]
    fn a_word_that_is_no_state_is_filter_bad_state() {
        assert_eq!(code("state=gone"), ErrorCode::FilterBadState);
        assert_eq!(code("state=live|carved"), ErrorCode::FilterBadState);
        for ok in ["live", "vss", "deleted", "none", "VSS", "live|deleted"] {
            assert!(parse_expr(&format!("state={ok}")).is_ok(), "{ok}");
        }
        assert!(parse_expr("state:del").is_ok(), "a part of the word is looked for with a colon");
        assert!(parse_expr("state=gone").unwrap_err().to_string().contains("live, vss, deleted"));
    }

    #[test]
    fn a_word_that_is_no_state_of_the_hunt_is_filter_bad_hunt() {
        assert_eq!(code("hunt=suspicious"), ErrorCode::FilterBadHunt);
        for ok in ["significant", "candidate", "flagged", "none", "habitual", "Significant"] {
            assert!(parse_expr(&format!("hunt={ok}")).is_ok(), "{ok}");
        }
    }

    #[test]
    fn a_word_that_is_no_verdict_is_filter_bad_verdict() {
        assert_eq!(code("verdict=guilty"), ErrorCode::FilterBadVerdict);
        for ok in ["confirmed", "suspicious", "benign", "marked", "unmarked", "none"] {
            assert!(parse_expr(&format!("verdict={ok}")).is_ok(), "{ok}");
        }
    }

    #[test]
    fn a_filter_too_long_is_filter_too_long() {
        assert_eq!(code(&"a ".repeat(MOST_TERMS + 1)), ErrorCode::FilterTooLong);
        assert_eq!(code(&"x".repeat(MOST_CHARS + 1)), ErrorCode::FilterTooLong);
        assert!(parse_expr(&"ab ".repeat(MOST_TERMS)).is_ok());
        let many = vec!["ab ".repeat(40); 2];
        assert_eq!(Filter::from_args(None, None, &many, Vec::new()).unwrap_err().code(), ErrorCode::FilterTooLong, "over several --ui-filter too");
    }

    #[test]
    fn the_time_as_a_term_is_filter_time_column() {
        assert_eq!(code("timestamp>2026-11-03"), ErrorCode::FilterTimeColumn);
        let e = parse_expr("time=2026").unwrap_err().to_string();
        assert!(e.contains("--ui-from"), "{e}");
    }

    #[test]
    fn rows_are_narrowed_by_every_kind_of_term() {
        let d = dir("filter");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        assert_eq!(rows(&t, "").len(), 100);
        assert_eq!(rows(&t, "computer=WS01").len(), 50);
        assert_eq!(rows(&t, "computer=ws01"), rows(&t, "computer=WS01"), "letters in any case");
        assert_eq!(rows(&t, "host=WS01|SRV01").len(), 100);
        assert_eq!(rows(&t, "-computer=WS01").len(), 50);
        assert_eq!(rows(&t, "computer!=WS01"), rows(&t, "-computer=WS01"));
        assert_eq!(rows(&t, "computer:srv").len(), 50);
        assert_eq!(rows(&t, "computer=WS").len(), 0, "= is the whole text");
        // the area, and how the row was obtained: as it is, deleted or from a snapshot
        assert_eq!(rows(&t, "artifact=etc:systemd").len(), 26);
        assert_eq!(rows(&t, "artifact=etc:cron|etc:cron:deleted").len(), 17);
        assert_eq!(rows(&t, "kind:vss").len(), 12);
        assert_eq!(rows(&t, "artifact:cron").len(), 20);
        assert_eq!(rows(&t, "artifact:etc").len(), 100);
        assert_eq!(rows(&t, "event_id=0").len(), 100);
        assert_eq!(rows(&t, "item_type=directive").len(), 40);
        assert_eq!(rows(&t, "type=COMMAND|cron_job").len(), 40);
        assert_eq!(rows(&t, "-type=setting").len(), 90);
        assert_eq!(rows(&t, "type=none").len(), 10, "the rows with no type");
        assert_eq!(rows(&t, "state=deleted").len(), 25);
        assert_eq!(rows(&t, "state=live").len(), 63);
        assert_eq!(rows(&t, "state=vss").len(), 12);
        assert_eq!(rows(&t, "state=live|deleted").len(), 88);
        assert_eq!(rows(&t, "user=alice").len(), 34);
        assert_eq!(rows(&t, "user=bob").len(), 66);
        assert_eq!(rows(&t, "area=systemd").len(), 40);
        assert_eq!(rows(&t, "area=SHELL").len(), 20);
        assert_eq!(rows(&t, "area:s").len(), 80, "systemd, ssh and shell");
        assert_eq!(rows(&t, "time_source=changed").len(), 20);
        assert_eq!(rows(&t, "key=Enabled").len(), 10);
        assert_eq!(rows(&t, "key=execstart").len(), 80);
        assert_eq!(rows(&t, "key=none").len(), 10, "the rows with no key");
        assert_eq!(rows(&t, "name:exec").len(), 80);
        assert_eq!(rows(&t, "hunt=flagged").len(), 20);
        assert_eq!(rows(&t, "hunt=significant").len(), 10);
        assert_eq!(rows(&t, "hunt=none").len(), 80);
        assert_eq!(rows(&t, "hunt_score>=50").len(), 10);
        assert_eq!(rows(&t, "score<50").len(), 10, "a row with no score is in no comparison");
        assert_eq!(rows(&t, "score=none").len(), 80);
        assert_eq!(rows(&t, "score=41|87").len(), 20);
        assert_eq!(rows(&t, "why:\"has a crontab\"").len(), 10);
        assert_eq!(rows(&t, "size>=190").len(), 9);
        assert_eq!(rows(&t, "size=100"), [0]);
        assert_eq!(rows(&t, "size=0").len(), 10);
        assert_eq!(rows(&t, "size<1k").len(), 100);
        assert_eq!(rows(&t, "path:.RUN").len(), 34, "letters in any case");
        assert_eq!(rows(&t, "file:key0042"), [42]);
        assert_eq!(rows(&t, "path=etc/vendor/suite/conf.d/key0042.run"), [42]);
        assert_eq!(rows(&t, "path=/etc/vendor/suite/conf.d/key0042.run"), [42], "with the / of the root or without it");
        assert_eq!(rows(&t, "path=etc/vendor/suite/conf.d/KEY0042.run"), [] as [u32; 0], "a path that is asked for whole tells capital letters apart");
        assert_eq!(rows(&t, "detail:target_id=1042"), [42]);
        assert_eq!(rows(&t, "value:target_id=104").len(), 9, "1040 to 1048: 1049 has no value");
        assert_eq!(rows(&t, "detail=\"target_id=1042; machine=ws01\""), [42]);
        assert_eq!(rows(&t, "data:empty").len(), 10);
        assert_eq!(rows(&t, "source_file:systemd evidence:web01").len(), 40);
        assert_eq!(rows(&t, "computer=WS01 type=directive .run -state=deleted hunt=none").len(), rows(&t, "computer=WS01").iter().filter(|r| rows(&t, "type=directive").contains(r) && rows(&t, ".run").contains(r) && !rows(&t, "state=deleted").contains(r) && rows(&t, "hunt=none").contains(r)).count());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_word_alone_is_looked_for_in_the_path_the_key_and_the_detail() {
        let d = dir("anyword");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        assert_eq!(rows(&t, ".RUN").len(), 34, "in the path, letters in any case");
        assert_eq!(rows(&t, "key0042"), [42]);
        assert_eq!(rows(&t, "execstart").len(), 80, "in the key");
        assert_eq!(rows(&t, "\"target_id=1042\""), [42], "in the detail; a text with an = goes in quotes");
        assert_eq!(rows(&t, "\"machine=ws01\"").len(), 90, "in the detail");
        assert_eq!(rows(&t, "empty").len(), 10);
        assert_eq!(rows(&t, "-execstart").len(), 20, "left out when any of the three has it");
        assert_eq!(rows(&t, "-key0042").len(), 99);
        // it is not looked for in the other columns: the area and the user have their own
        assert_eq!(rows(&t, "systemd").len(), 0);
        assert_eq!(rows(&t, "alice").len(), 0);
        assert_eq!(rows(&t, "nothing-has-this").len(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_and_what_is_under_it_is_asked_for_with_a_caret() {
        let d = dir("under");
        let mut b = format!("{}\n", header());
        let paths = ["etc/cron.d", "etc/cron.d/sync", "etc/cron.daily/sync", "etc/cron.d/old/deep", "etc/crontab", "", "cron.d", "etc/Cron.d/x"];
        for (i, path) in paths.iter().enumerate() {
            b.push_str(&row(&format!("2026-11-03T10:{i:02}:00.000000Z"), &R { path, ..Default::default() }));
            b.push('\n');
        }
        let t = read(&[write(&d, "t.csv", &b)]);
        assert_eq!(rows(&t, "path^etc/cron.d"), [0, 1, 3], "the folder and what is under it; cron.daily is another folder, and Cron.d another: a path tells capital letters apart");
        assert_eq!(rows(&t, "path^/etc/cron.d/"), [0, 1, 3], "with the / of the root and the one at its end, or without them");
        assert_eq!(rows(&t, "file^etc"), [0, 1, 2, 3, 4, 7]);
        assert_eq!(rows(&t, "path^cron.d"), [6], "from the root, not anywhere in the path");
        assert_eq!(rows(&t, "-path^etc/cron.d"), [2, 4, 5, 6, 7]);
        assert_eq!(rows(&t, "path^etc/cron.d|cron.d"), [0, 1, 3, 6], "either folder");
        assert_eq!(rows(&t, "path^etc/cron"), [] as [u32; 0], "a part of a name is not a folder");
        assert_eq!(rows(&t, "path^etc/crontab"), [4], "a file is asked for the same way");
        assert_eq!(rows(&t, "path=none"), [5]);
        assert!(is_under(b"a/b/c", b"a/b") && is_under(b"a/b", b"a/b") && !is_under(b"a/bc", b"a/b") && !is_under(b"a", b"a/b") && !is_under(b"A/b/c", b"a/b"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_rules_that_fired_are_asked_for_by_name_severity_and_technique() {
        let d = dir("rulesfilter");
        let mut b = body(100, "\n");
        // a row two rules fired on, and one whose hunt_why is not written as etcdump writes it
        let both = format!("{WHY_LOW}; rule LNX-SUDO-NOPASSWD-ALL (medium): a sudo rule lets someone run anything as root with no password [T1548.003] (noise on the reference)");
        b.push_str(&row("2026-11-03T03:00:00Z", &R { hunt: "candidate", score: "30", why: &both, ..Default::default() }));
        b.push('\n');
        b.push_str(&row("2026-11-03T03:01:00Z", &R { hunt: "significant", score: "80", why: "rare: high severity, says another tool", ..Default::default() }));
        b.push('\n');
        let t = read(&[write(&d, "t.csv", &b)]);
        assert_eq!(rows(&t, "rule=LNX-RUNS-FROM-TEMP").len(), 10);
        assert_eq!(rows(&t, "rule=lnx-runs-from-temp").len(), 10, "letters in any case");
        assert_eq!(rows(&t, "rule=LNX-RUNS").len(), 0, "= is the whole name");
        assert_eq!(rows(&t, "rule:runs").len(), 10);
        assert_eq!(rows(&t, "rule=LNX-USER-CRONTAB").len(), 11);
        assert_eq!(rows(&t, "rule=LNX-SUDO-NOPASSWD-ALL"), [100], "the second rule of a row");
        assert_eq!(rows(&t, "rule=LNX-RUNS-FROM-TEMP|LNX-SUDO-NOPASSWD-ALL").len(), 11);
        assert_eq!(rows(&t, "rule:LNX").len(), 21);
        assert_eq!(rows(&t, "-rule:LNX").len(), 81, "the rows no rule of that name fired on");
        assert_eq!(rows(&t, "rule:crontab -rule:sudo").len(), 10);
        // the name is looked for in the names, not in what the rules mean
        assert_eq!(rows(&t, "rule:temporary").len(), 0);
        assert_eq!(rows(&t, "why:temporary").len(), 10);
        assert_eq!(rows(&t, "severity=high").len(), 10, "what another tool wrote is no rule of etcdump");
        assert_eq!(rows(&t, "severity=HIGH").len(), 10);
        assert_eq!(rows(&t, "severity=low").len(), 11);
        assert_eq!(rows(&t, "severity=medium"), [100]);
        assert_eq!(rows(&t, "severity=high|medium").len(), 11);
        assert_eq!(rows(&t, "-severity=low").len(), 91);
        assert_eq!(rows(&t, "technique=T1053.003").len(), 21);
        assert_eq!(rows(&t, "technique=t1548.003"), [100]);
        assert_eq!(rows(&t, "technique=T1053").len(), 0, "= is the whole technique");
        assert_eq!(rows(&t, "technique:T1053").len(), 21, "a technique and what is under it");
        assert_eq!(rows(&t, "technique:T15"), [100]);
        // written back as they were typed
        for text in ["rule=LNX-USER-CRONTAB", "rule:crontab", "-rule=A|B", "severity=high|medium", "technique=T1053.003", "technique:T1053"] {
            let c = parse_expr(text).unwrap();
            assert_eq!(c[0].col, Col::Why, "{text}: read out of hunt_why");
            assert_eq!(c[0].text(), text);
            assert_eq!(parse_expr(&c[0].text()).unwrap(), c);
        }
        assert_eq!(parse_expr("RULE=x").unwrap()[0].op, Op::RuleIs);
        assert_eq!(parse_expr("severity:high").unwrap()[0].text(), "severity=high", "a severity is a word: contained is the same as being it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_word_that_is_no_severity_is_filter_bad_severity() {
        assert_eq!(code("severity=critical"), ErrorCode::FilterBadSeverity);
        assert_eq!(code("severity=high|urgent"), ErrorCode::FilterBadSeverity);
        assert_eq!(code("severity=none"), ErrorCode::FilterBadSeverity, "the rows no rule fired on are hunt_why=none");
        let e = parse_expr("severity=critical").unwrap_err().to_string();
        assert!(e.starts_with("ED774_FILTER_BAD_SEVERITY: ") && e.contains("high, medium, low"), "{e}");
        for ok in ["high", "medium", "low", "High", "low|medium"] {
            assert!(parse_expr(&format!("severity={ok}")).is_ok(), "{ok}");
        }
    }

    #[test]
    fn rows_are_narrowed_by_what_the_analyst_wrote() {
        let d = dir("marksfilter");
        let t = read(&[write(&d, "t.csv", &body(20, "\n"))]);
        t.set_mark(3, Mark { verdict: "confirmed".into(), notes: "Staged for the exfiltration".into() });
        t.set_mark(9, Mark { verdict: "benign".into(), notes: String::new() });
        t.set_mark(12, Mark { verdict: String::new(), notes: "ask the owner".into() });
        assert_eq!(rows(&t, "verdict=marked"), [3, 9]);
        assert_eq!(rows(&t, "verdict=confirmed"), [3]);
        assert_eq!(rows(&t, "verdict=confirmed|benign"), [3, 9]);
        assert_eq!(rows(&t, "verdict=none").len(), 18);
        assert_eq!(rows(&t, "verdict=unmarked").len(), 18);
        assert_eq!(rows(&t, "-verdict=marked").len(), 18);
        assert_eq!(rows(&t, "verdict:conf"), [3]);
        assert_eq!(rows(&t, "notes:staged"), [3]);
        assert_eq!(rows(&t, "notes!=none"), [3, 12]);
        assert_eq!(rows(&t, "notes=none").len(), 18);
        assert_eq!(rows(&t, "notes=\"ask the owner\""), [12]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_time_range_takes_both_its_ends_and_the_base_keeps_the_rest() {
        let d = dir("range");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        let f = Filter::from_args(Some("2026-11-03 00:10"), Some("2026-11-03 00:19"), &["computer=WS01".to_string()], Vec::new()).unwrap();
        let a = apply(&t, &f, &t.marks(), &AtomicBool::new(false));
        assert_eq!(a.base.len(), 50, "the base ignores the time range");
        assert_eq!(a.shown(), [10, 12, 14, 16, 18]);
        let only_from = Filter::from_args(Some("2026-11-03 01:00"), None, &[], Vec::new()).unwrap();
        assert_eq!(apply(&t, &only_from, &t.marks(), &AtomicBool::new(false)).shown().len(), 40);
        let only_to = Filter::from_args(None, Some("2026-11-03 00:00:00"), &[], Vec::new()).unwrap();
        assert_eq!(apply(&t, &only_to, &t.marks(), &AtomicBool::new(false)).shown(), [0]);
        let none = Filter::from_args(Some("2030-01-01"), None, &[], Vec::new()).unwrap();
        assert!(apply(&t, &none, &t.marks(), &AtomicBool::new(false)).shown().is_empty());
        assert_eq!(f.args(), ["--ui-from", "2026-11-03 00:10:00", "--ui-to", "2026-11-03 00:19:59", "--ui-filter", "computer=WS01"]);
        assert!(!f.is_empty() && Filter::default().is_empty() && Filter::default().args().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_without_a_time_are_in_no_range_and_in_every_filter_without_one() {
        let d = dir("notimerange");
        let mut b = body(10, "\n");
        b.push_str(&row("", &R { path: "etc/untimed", ..Default::default() }));
        b.push('\n');
        let t = read(&[write(&d, "t.csv", &b)]);
        assert_eq!(rows(&t, "untimed"), [0]);
        let all = Filter::from_args(Some("1601-01-01"), Some("2999-01-01"), &[], Vec::new()).unwrap();
        assert_eq!(apply(&t, &all, &t.marks(), &AtomicBool::new(false)).shown().len(), 10);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_rows_agentc00pr_named_are_the_only_ones_left() {
        let d = dir("eventsfilter");
        let t = read(&[write(&d, "t.csv", &body(30, "\n"))]);
        let events = vec![Named::parse("2026-11-03 00:07:00,,,SRV01").unwrap().unwrap(), Named::parse(",,,,,target_id=1012; machine=ws01").unwrap().unwrap()];
        let f = Filter { events, ..Default::default() };
        assert_eq!(apply(&t, &f, &t.marks(), &AtomicBool::new(false)).shown(), [7, 12]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_fast_filters_of_the_window_are_terms_of_the_command_line() {
        let d = dir("quick");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        let q = Quick { computers: ["SRV01".to_string()].into(), areas: ["systemd".to_string(), "cron".to_string()].into(), types: ["directive".to_string(), "cron_job".to_string()].into(), users: ["bob".to_string()].into(), states: ["live".to_string()].into(), hunt: "flagged".into(), verdict: "none".into() };
        let f = Filter { clauses: q.clauses(), ..Default::default() };
        assert_eq!(f.expr(), "computer=SRV01 area=cron|systemd state=live user=bob item_type=cron_job|directive hunt=flagged verdict=none");
        let typed = Filter { clauses: parse_expr(&f.expr()).unwrap(), ..Default::default() };
        assert_eq!(typed, f, "typed on the command line, it is the same filter");
        let got = apply(&t, &f, &t.marks(), &AtomicBool::new(false));
        assert!(!got.shown().is_empty());
        assert!(got.shown().iter().all(|&r| t.cell(r, Col::Computer) == "SRV01" && t.cell(r, Col::User) == "bob" && t.is_flagged(&t.rows[r as usize]) && t.cell(r, Col::State) == "live"));
        assert!(Quick::default().clauses().is_empty() && Quick::default().is_empty());
        // a row with nothing in the column is asked for as none
        let q = Quick { users: ["".to_string()].into(), ..Default::default() };
        assert_eq!(Filter { clauses: q.clauses(), ..Default::default() }.expr(), "user=none");
        let mut q = Quick::default();
        for c in [Col::Computer, Col::Area, Col::ItemType, Col::User, Col::State] {
            q.set(c).unwrap().insert("x".into());
        }
        assert!(q.set(Col::Path).is_none() && q.clauses().len() == 5);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_text_is_found_whatever_the_case_of_its_letters() {
        assert!(contains_ci(b"etc/systemd/SYSTEM/run.d", b"system/run.d"));
        assert!(contains_ci(b"run.sh", b"run.sh"));
        assert!(contains_ci(b"xxcmd", b"cmd"));
        assert!(!contains_ci(b"cm", b"cmd"));
        assert!(!contains_ci(b"c-m-d", b"cmd"));
        assert!(contains_ci(b"anything", b""));
        assert!(contains_ci("home/año/ñandú.txt".as_bytes(), "ñandú".as_bytes()));
        assert!(contains_ci(b"aab", b"ab"), "a first letter that repeats");
    }

    #[test]
    fn a_narrowing_stopped_from_outside_ends() {
        let d = dir("stop");
        let t = read(&[write(&d, "t.csv", &body(5000, "\n"))]);
        let f = Filter { clauses: parse_expr("computer=WS01").unwrap(), ..Default::default() };
        assert!(apply(&t, &f, &t.marks(), &AtomicBool::new(true)).base.is_empty(), "nothing is to be used of it");
        let _ = std::fs::remove_dir_all(&d);
    }
}
