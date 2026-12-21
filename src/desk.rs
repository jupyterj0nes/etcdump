//! What etcdump does with a timeline it wrote before, as the command line asks for it:
//! the window (`--ui`), the tables of a timeline with no window (`--filter-out`, `--mark`
//! and the rest), what is remembered of it (`--state`) and the hand-over to agentc00pr
//! (`--to-agentc00pr`). None of them reads evidence. What was asked is checked whole before anything is opened or written.

use std::path::PathBuf;

use crate::sheet::err::{ErrorCode, Result, SheetError};
use crate::sheet::ops::Ask;

/// What a command line asks for.
#[derive(Debug)]
pub enum Plan {
    /// Evidence to read and a timeline to write: what etcdump always did.
    Evidence,
    /// The window.
    Window(Box<WindowAsk>),
    /// Tables of a timeline, with no window.
    Tables(Box<Ask>),
    /// The timelines, to a case of agentc00pr.
    Agent { folder: PathBuf, name: Option<String>, timelines: Vec<PathBuf> },
    /// What is remembered of a timeline: said, written out, or its saved filters changed.
    State(Box<StateAsk>),
}

/// What was asked of what is remembered of a timeline (`--state`).
#[derive(Debug, Default, Clone)]
pub struct StateAsk {
    pub timeline: PathBuf,
    pub part: Option<String>,
    pub out: Option<PathBuf>,
    pub list_filters: bool,
    pub save_filter: Option<String>,
    pub rename_filter: Option<String>,
    pub delete_filter: Option<String>,
    pub add: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub filters: Vec<String>,
}

/// Every option of the command line that is about a timeline written before, as given,
/// and the names of the options given that read evidence.
#[derive(Debug, Default, Clone)]
pub struct Asked {
    pub ui: bool,
    pub ui_timeline: Vec<PathBuf>,
    pub ui_view: Option<String>,
    pub ui_from: Option<String>,
    pub ui_to: Option<String>,
    pub ui_filter: Vec<String>,
    pub ui_event: Vec<String>,
    pub ui_events_file: Option<PathBuf>,
    pub ui_row: Option<u64>,
    pub ui_columns: Option<String>,
    pub ui_newest_first: bool,
    pub ui_agentc00pr: bool,
    pub ui_shortcuts: bool,
    pub ui_renderer: Option<String>,
    pub ui_shot: Option<PathBuf>,
    pub ui_shot_after: Option<f64>,
    pub ui_shot_scale: Option<f32>,
    pub ui_shot_size: Option<String>,
    pub ui_motion: bool,
    pub ui_fresh: bool,
    pub use_filter: Option<String>,
    pub state: Option<PathBuf>,
    pub state_part: Option<String>,
    pub state_out: Option<PathBuf>,
    pub list_filters: bool,
    pub save_filter: Option<String>,
    pub rename_filter: Option<String>,
    pub delete_filter: Option<String>,
    pub state_add: Option<String>,
    pub ui_max_rows: Option<u64>,
    pub files_depth: Option<String>,
    pub filter_out: Option<PathBuf>,
    pub density_out: Option<PathBuf>,
    pub density_bucket: Option<String>,
    pub areas_out: Option<PathBuf>,
    pub rules_out: Option<PathBuf>,
    pub users_out: Option<PathBuf>,
    pub files_out: Option<PathBuf>,
    pub mark: Option<String>,
    pub note: Option<String>,
    pub mark_all: bool,
    pub mark_limit: Option<u64>,
    pub to_agentc00pr: Option<PathBuf>,
    pub agentc00pr_name: Option<String>,
    /// The options given that read evidence or say how a timeline is written (`-d`, `-o`…).
    pub evidence: Vec<&'static str>,
    pub quiet: bool,
}

/// The options of the window, as given.
#[derive(Debug, Default, Clone)]
pub struct WindowAsk {
    pub timelines: Vec<PathBuf>,
    pub view: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub filters: Vec<String>,
    pub events: Vec<String>,
    pub events_file: Option<PathBuf>,
    pub row: Option<u64>,
    pub columns: Option<String>,
    pub newest_first: bool,
    pub files_depth: Option<String>,
    pub agent: bool,
    pub keys: bool,
    pub max_rows: Option<u64>,
    pub renderer: Option<String>,
    pub shot: Option<PathBuf>,
    pub shot_after: Option<f64>,
    pub shot_scale: Option<f32>,
    pub shot_size: Option<String>,
    pub motion: bool,
    pub fresh: bool,
    pub use_filter: Option<String>,
}

fn given(pairs: &[(bool, &'static str)]) -> Vec<&'static str> {
    pairs.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect()
}

/// The options given that only the window takes.
fn window_only(cli: &Asked) -> Vec<&'static str> {
    given(&[
        (cli.ui_view.is_some(), "--ui-view"),
        (cli.ui_row.is_some(), "--ui-row"),
        (cli.ui_columns.is_some(), "--ui-columns"),
        (cli.ui_newest_first, "--ui-newest-first"),
        (cli.ui_agentc00pr, "--ui-agentc00pr"),
        (cli.ui_shortcuts, "--ui-shortcuts"),
        (cli.ui_renderer.is_some(), "--ui-renderer"),
        (cli.ui_shot.is_some(), "--ui-shot"),
        (cli.ui_shot_after.is_some(), "--ui-shot-after"),
        (cli.ui_shot_scale.is_some(), "--ui-shot-scale"),
        (cli.ui_shot_size.is_some(), "--ui-shot-size"),
        (cli.ui_motion, "--ui-motion"),
        (cli.ui_fresh, "--ui-fresh"),
    ])
}

/// The options given that go with `--state`.
fn state_options(cli: &Asked) -> Vec<&'static str> {
    given(&[
        (cli.state_part.is_some(), "--state-part"),
        (cli.state_out.is_some(), "--state-out"),
        (cli.list_filters, "--list-filters"),
        (cli.save_filter.is_some(), "--save-filter"),
        (cli.rename_filter.is_some(), "--rename-filter"),
        (cli.delete_filter.is_some(), "--delete-filter"),
        (cli.state_add.is_some(), "--state-add"),
    ])
}

/// The options given that ask for a table of a timeline, or go with one.
fn table_options(cli: &Asked) -> Vec<&'static str> {
    given(&[
        (cli.filter_out.is_some(), "--filter-out"),
        (cli.density_out.is_some(), "--density-out"),
        (cli.density_bucket.is_some(), "--density-bucket"),
        (cli.areas_out.is_some(), "--areas-out"),
        (cli.rules_out.is_some(), "--rules-out"),
        (cli.users_out.is_some(), "--users-out"),
        (cli.files_out.is_some(), "--files-out"),
        (cli.mark.is_some(), "--mark"),
        (cli.note.is_some(), "--note"),
        (cli.mark_all, "--mark-all"),
        (cli.mark_limit.is_some(), "--mark-limit"),
    ])
}

/// The options given that say which rows of a timeline: for the window and the tables.
fn row_options(cli: &Asked) -> Vec<&'static str> {
    given(&[
        (!cli.ui_timeline.is_empty(), "--ui-timeline"),
        (cli.ui_from.is_some(), "--ui-from"),
        (cli.ui_to.is_some(), "--ui-to"),
        (!cli.ui_filter.is_empty(), "--ui-filter"),
        (!cli.ui_event.is_empty(), "--ui-event"),
        (cli.ui_events_file.is_some(), "--ui-events-file"),
        (cli.ui_max_rows.is_some(), "--ui-max-rows"),
        (cli.files_depth.is_some(), "--files-depth"),
        (cli.use_filter.is_some(), "--use-filter"),
    ])
}

/// The options that ask something of a timeline written before, for a message.
const WAYS: &str = "open the window (--ui), write a table (--filter-out, --density-out, --areas-out, --rules-out, --users-out, --files-out), mark them (--mark, --note) or take the timeline to agentc00pr (--to-agentc00pr)";

fn conflict(what: &str, with: &[&str], why: &str) -> SheetError {
    SheetError::window(ErrorCode::WindowConflict, format!("{what} cannot go with {}: {why}", with.join(", ")))
}

/// Reads what a command line asks for, and refuses what does not go together.
pub fn plan(cli: &Asked) -> Result<Plan> {
    let (window, tables, rows, evidence) = (window_only(cli), table_options(cli), row_options(cli), cli.evidence.clone());
    let agent = cli.to_agentc00pr.is_some();
    let state = state_options(cli);
    let options = |why: String| SheetError::state(ErrorCode::StateOptions, why);
    if let Some(timeline) = &cli.state {
        let mut others: Vec<&str> = Vec::new();
        if cli.ui {
            others.push("--ui");
        }
        if agent {
            others.push("--to-agentc00pr");
        }
        if cli.agentc00pr_name.is_some() {
            others.push("--agentc00pr-name");
        }
        others.extend(window.iter().chain(tables.iter()).chain(evidence.iter()).copied());
        // the filter options say what --save-filter saves; the rest ask for rows, and no row is read
        others.extend(rows.iter().copied().filter(|o| !(cli.save_filter.is_some() && ["--ui-filter", "--ui-from", "--ui-to"].contains(o))));
        if !others.is_empty() {
            return Err(options(format!("--state cannot go with {}: it says what is remembered of one timeline (--state <CSV>) and reads neither rows nor evidence{}", others.join(", "), if cli.save_filter.is_none() && others.iter().any(|o| o.starts_with("--ui-f") || *o == "--ui-to") { ". --ui-filter, --ui-from and --ui-to go with it only to say what --save-filter saves" } else { "" })));
        }
        let actions: Vec<&str> = state.iter().copied().filter(|o| *o != "--state-out").collect();
        if actions.len() > 1 {
            return Err(options(format!("{} were given together: one of them at a time", actions.join(", "))));
        }
        if cli.state_out.is_some() && cli.state_part.is_none() {
            return Err(options("--state-out says where --state-part is written: it needs --state-part <NAME>".to_string()));
        }
        return Ok(Plan::State(Box::new(StateAsk {
            timeline: timeline.clone(),
            part: cli.state_part.clone(),
            out: cli.state_out.clone(),
            list_filters: cli.list_filters,
            save_filter: cli.save_filter.clone(),
            rename_filter: cli.rename_filter.clone(),
            delete_filter: cli.delete_filter.clone(),
            add: cli.state_add.clone(),
            from: cli.ui_from.clone(),
            to: cli.ui_to.clone(),
            filters: cli.ui_filter.clone(),
        })));
    }
    if !state.is_empty() {
        return Err(options(format!("{} works on what is remembered of a timeline: it needs --state <CSV>, the timeline", state.join(", "))));
    }
    if !cli.ui && !agent && tables.is_empty() {
        if !window.is_empty() {
            return Err(SheetError::window(ErrorCode::WindowOptionNeedsUi, format!("{} is an option of the window: it needs --ui", window.join(", "))));
        }
        if cli.agentc00pr_name.is_some() {
            return Err(SheetError::window(ErrorCode::WindowOptionNeedsUi, "--agentc00pr-name names the case --to-agentc00pr makes: it needs --to-agentc00pr <FOLDER>"));
        }
        if !rows.is_empty() {
            return Err(SheetError::window(ErrorCode::WindowOptionNeedsUi, format!("{} says which rows of a timeline, and nothing was asked of them: {WAYS}", rows.join(", "))));
        }
        return Ok(Plan::Evidence);
    }
    let what = if cli.ui {
        "--ui"
    } else if agent {
        "--to-agentc00pr"
    } else {
        tables[0]
    };
    if !evidence.is_empty() {
        return Err(conflict(what, &evidence, "it works on a timeline written before (--ui-timeline) and reads no evidence. Write the timeline first (-d ... -o DIR writes DIR/timeline.csv), then open it"));
    }
    if cli.ui {
        if agent {
            return Err(conflict("--ui", &["--to-agentc00pr"], "--to-agentc00pr opens no window of etcdump. In the window, the agentc00pr button (or --ui-agentc00pr) does the same"));
        }
        if !tables.is_empty() {
            return Err(conflict("--ui", &tables, "the tables are written with no window. Run them without --ui"));
        }
        if cli.agentc00pr_name.is_some() {
            return Err(conflict("--ui", &["--agentc00pr-name"], "the name of a new case is typed in the dialog of the window"));
        }
        return Ok(Plan::Window(Box::new(WindowAsk {
            timelines: cli.ui_timeline.clone(),
            view: cli.ui_view.clone(),
            from: cli.ui_from.clone(),
            to: cli.ui_to.clone(),
            filters: cli.ui_filter.clone(),
            events: cli.ui_event.clone(),
            events_file: cli.ui_events_file.clone(),
            row: cli.ui_row,
            columns: cli.ui_columns.clone(),
            newest_first: cli.ui_newest_first,
            files_depth: cli.files_depth.clone(),
            agent: cli.ui_agentc00pr,
            keys: cli.ui_shortcuts,
            max_rows: cli.ui_max_rows,
            renderer: cli.ui_renderer.clone(),
            shot: cli.ui_shot.clone(),
            shot_after: cli.ui_shot_after,
            shot_scale: cli.ui_shot_scale,
            shot_size: cli.ui_shot_size.clone(),
            motion: cli.ui_motion,
            fresh: cli.ui_fresh,
            use_filter: cli.use_filter.clone(),
        })));
    }
    if !window.is_empty() {
        return Err(SheetError::window(ErrorCode::WindowOptionNeedsUi, format!("{} is an option of the window: it needs --ui", window.join(", "))));
    }
    if agent {
        if !tables.is_empty() {
            return Err(conflict("--to-agentc00pr", &tables, "it takes the timeline whole. Write the tables in a run of their own"));
        }
        let narrowing: Vec<&str> = rows.iter().copied().filter(|o| *o != "--ui-timeline").collect();
        if !narrowing.is_empty() {
            return Err(conflict("--to-agentc00pr", &narrowing, "it takes the timeline whole, every row of it. To open agentc00pr on some rows, pick them in the window (--ui)"));
        }
        return Ok(Plan::Agent { folder: cli.to_agentc00pr.clone().unwrap_or_default(), name: cli.agentc00pr_name.clone(), timelines: cli.ui_timeline.clone() });
    }
    if cli.agentc00pr_name.is_some() {
        return Err(SheetError::window(ErrorCode::WindowOptionNeedsUi, "--agentc00pr-name names the case --to-agentc00pr makes: it needs --to-agentc00pr <FOLDER>"));
    }
    Ok(Plan::Tables(Box::new(Ask {
        timelines: cli.ui_timeline.clone(),
        from: cli.ui_from.clone(),
        to: cli.ui_to.clone(),
        filters: cli.ui_filter.clone(),
        events: cli.ui_event.clone(),
        events_file: cli.ui_events_file.clone(),
        filter_out: cli.filter_out.clone(),
        density_out: cli.density_out.clone(),
        density_bucket: cli.density_bucket.clone(),
        files_out: cli.files_out.clone(),
        files_depth: cli.files_depth.clone(),
        areas_out: cli.areas_out.clone(),
        rules_out: cli.rules_out.clone(),
        users_out: cli.users_out.clone(),
        mark: cli.mark.clone(),
        note: cli.note.clone(),
        mark_all: cli.mark_all,
        mark_limit: cli.mark_limit,
        max_rows: cli.ui_max_rows,
        use_filter: cli.use_filter.clone(),
    })))
}

/// The options of the window, read: every one checked before the window is opened.
#[cfg(feature = "ui")]
pub fn start_options(ask: &WindowAsk) -> Result<crate::ui::StartOptions> {
    use crate::sheet::{agentlink, filter, ops, summary, table};
    use crate::ui;
    let view = ask.view.as_deref().map(ui::View::parse).transpose()?.unwrap_or_default();
    let columns = ask.columns.as_deref().map(ui::parse_columns).transpose()?;
    let shot_size = ask.shot_size.as_deref().map(ui::parse_shot_size).transpose()?;
    let files_level = ask.files_depth.as_deref().map(summary::Level::parse).transpose()?;
    let events = agentlink::named(&ask.events, ask.events_file.as_deref())?;
    // the filter is read here so that a mistake in it is said on the command line, with
    // its code, and not in a window that opens on nothing
    filter::Filter::from_args(ask.from.as_deref(), ask.to.as_deref(), &ask.filters, Vec::new())?;
    // a saved filter asked for by name is read now, so that a name that is not saved is
    // said here and not in a window that opens on every row
    let (mut from, mut to, mut filters) = (ask.from.clone(), ask.to.clone(), ask.filters.clone());
    if let Some(name) = &ask.use_filter {
        let saved = ops::saved_filter(&ask.timelines, name)?;
        ops::add_saved(&saved, &mut from, &mut to, &mut filters);
        filter::Filter::from_args(from.as_deref(), to.as_deref(), &filters, Vec::new())?;
    }
    let shot_given = ask.shot_after.is_some() || ask.shot_scale.is_some() || ask.shot_size.is_some();
    if shot_given && ask.shot.is_none() {
        return Err(SheetError::window(ErrorCode::WindowOptionNeedsUi, "--ui-shot-after, --ui-shot-scale and --ui-shot-size say how the picture is taken: they need --ui-shot <PNG>"));
    }
    if let Some(after) = ask.shot_after.filter(|a| !(0.0..=600.0).contains(a)) {
        return Err(SheetError::window(ErrorCode::WindowBadShotSize, format!("--ui-shot-after {after}: seconds to wait before the picture, from 0 to 600")));
    }
    let start = ui::StartOptions {
        timelines: ask.timelines.clone(),
        view,
        from,
        to,
        filters,
        events,
        row: ask.row,
        columns,
        newest_first: ask.newest_first,
        files_level,
        agent: ask.agent,
        keys: ask.keys,
        max_rows: ask.max_rows,
        renderer: ask.renderer.clone(),
        shot: ask.shot.clone(),
        shot_after: ask.shot_after,
        shot_scale: ask.shot_scale.unwrap_or(1.0),
        shot_size,
        motion: ask.motion,
        fresh: ask.fresh,
        on_cpu: false,
        // an option given on the command line is what the window opens with, whatever
        // was remembered of that part
        given: ui::Given { view: ask.view.is_some(), filter: !ask.filters.is_empty() || ask.use_filter.is_some() || !ask.events.is_empty() || ask.events_file.is_some(), range: ask.from.is_some() || ask.to.is_some() || ask.use_filter.is_some(), columns: ask.columns.is_some(), order: ask.newest_first, row: ask.row.is_some(), files_depth: ask.files_depth.is_some() },
    };
    ui::check(&start)?;
    if ask.row == Some(0) {
        return Err(SheetError::window(ErrorCode::WindowRowNotFound, "--ui-row 0: rows are counted from 1"));
    }
    // a timeline that cannot be opened is said here: the window would open empty
    let mut seen: Vec<PathBuf> = Vec::new();
    for t in &ask.timelines {
        table::check_file(t)?;
        let whole = std::fs::canonicalize(t).unwrap_or_else(|_| t.clone());
        if seen.contains(&whole) {
            return Err(SheetError::table(ErrorCode::TableGivenTwice, t, "given twice: its rows would be in the table twice"));
        }
        seen.push(whole);
    }
    if ask.timelines.is_empty() && (ask.row.is_some() || ask.from.is_some() || ask.to.is_some() || !ask.filters.is_empty() || !ask.events.is_empty() || ask.events_file.is_some() || ask.use_filter.is_some()) {
        return Err(SheetError::table(ErrorCode::TableNoneGiven, std::path::Path::new(""), "the options given say which rows of a timeline to show, and no timeline was given: add --ui-timeline <CSV>"));
    }
    // a picture needs a folder to be written in: said before the window is drawn
    if let Some(shot) = &ask.shot {
        let dir = shot.parent().filter(|d| !d.as_os_str().is_empty()).map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        if !dir.is_dir() || shot.is_dir() {
            return Err(SheetError::window(ErrorCode::WindowShotWrite, format!("--ui-shot {}: {}", shot.display(), if shot.is_dir() { "is a folder; name a PNG file" } else { "its folder does not exist" })));
        }
    }
    Ok(start)
}

/// Opens the window.
#[cfg(feature = "ui")]
fn window(ask: &WindowAsk) -> Result<()> {
    crate::ui::run(start_options(ask)?)
}

#[cfg(not(feature = "ui"))]
fn window(_ask: &WindowAsk) -> Result<()> {
    Err(SheetError::window(ErrorCode::WindowNotBuilt, "this etcdump was built without the window (cargo build --no-default-features). Everything the window does is on the command line: --filter-out, --density-out, --areas-out, --rules-out, --users-out, --files-out, --mark, --note, --to-agentc00pr"))
}

/// Standard output, for a table written to `-`. A reader that has what it wanted and
/// closed its end (`| head`) is no failure: what is written after that goes nowhere.
struct Piped<W: std::io::Write> {
    to: W,
    closed: bool,
}

impl<W: std::io::Write> std::io::Write for Piped<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.closed {
            return Ok(buf.len());
        }
        match self.to.write(buf) {
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(buf.len())
            }
            other => other,
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.closed {
            return Ok(());
        }
        match self.to.flush() {
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(())
            }
            other => other,
        }
    }
}

/// Whether this build has the window.
pub fn has_window() -> bool {
    cfg!(feature = "ui")
}

/// Does what the command line asks for when it is not reading evidence. `None`: evidence
/// is to be read, as always. `Some(code)`: done, with this exit code (0 done, 2 a mistake
/// in what was asked, 3 an output that could not be written, 1 anything else that could
/// not be done). Errors go to standard error, each with its code first; what was done is
/// said there too, unless `quiet`.
pub fn run(cli: &Asked) -> Option<u8> {
    let fail = |e: SheetError| {
        eprintln!("{e}");
        Some(e.exit_code())
    };
    let plan = match plan(cli) {
        Ok(Plan::Evidence) => return None,
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    match plan {
        Plan::Evidence => None,
        Plan::Window(ask) => match window(&ask) {
            Ok(()) => Some(0),
            Err(e) => fail(e),
        },
        Plan::Tables(ask) => {
            let stdout = std::io::stdout();
            let mut out = Piped { to: std::io::BufWriter::new(stdout.lock()), closed: false };
            match crate::sheet::ops::run(&ask, &mut out) {
                Ok(done) => {
                    for w in &done.warnings {
                        eprintln!("{w}");
                    }
                    if !cli.quiet {
                        for line in &done.said {
                            eprintln!("{line}");
                        }
                    }
                    Some(0)
                }
                Err(e) => fail(e),
            }
        }
        Plan::State(ask) => {
            let stdout = std::io::stdout();
            let mut out = Piped { to: std::io::BufWriter::new(stdout.lock()), closed: false };
            match state(&ask, &mut out) {
                Ok(said) => {
                    use std::io::Write;
                    let _ = out.flush();
                    if !cli.quiet {
                        for line in &said {
                            eprintln!("{line}");
                        }
                    }
                    Some(0)
                }
                Err(e) => fail(e),
            }
        }
        Plan::Agent { folder, name, timelines } => match crate::sheet::agentlink::take(&folder.to_string_lossy(), name.as_deref(), &timelines) {
            Ok(said) => {
                // the case the timelines were taken to is remembered with each of them
                for t in &timelines {
                    crate::sheet::ops::remember_case(t, &folder.to_string_lossy());
                }
                if !cli.quiet {
                    eprintln!("{said}");
                }
                Some(0)
            }
            Err(e) => fail(e),
        },
    }
}

/// Does what `--state` asks. What it answers goes to `out` (standard output); what it did
/// comes back, to be said on standard error.
pub fn state(ask: &StateAsk, out: &mut dyn std::io::Write) -> Result<Vec<String>> {
    use crate::sheet::remember::{self, Saved};
    use crate::sheet::{filter, statefile};
    let t = ask.timeline.as_path();
    let written = |e: std::io::Error| SheetError::export(ErrorCode::ExportWriteFailed, std::path::Path::new("-"), format!("standard output could not be written ({e})"));
    let problem = |p: remember::Problem| {
        let code = match &p {
            remember::Problem::Name(_) => ErrorCode::SavedFilterName,
            remember::Problem::NotFound(_) => ErrorCode::SavedFilterNotFound,
            remember::Problem::Empty(_) => ErrorCode::SavedFilterEmpty,
            remember::Problem::Unread(_) => ErrorCode::StateUnread,
        };
        SheetError::state(code, p.text().to_string())
    };
    // one change of the saved filters, made on the list as the file has it at that moment
    let change_filters = |with: &dyn Fn(&mut serde_json::Value) -> std::result::Result<String, remember::Problem>| -> Result<String> {
        let said: std::cell::RefCell<Option<std::result::Result<String, remember::Problem>>> = std::cell::RefCell::new(None);
        statefile::change(t, &|m| {
            let mut v = m.remove(remember::FILTERS).unwrap_or(serde_json::Value::Null);
            let before = v.clone();
            let done = with(&mut v);
            // (a change that was refused leaves the list as it was)
            let keep = if done.is_ok() { v } else { before };
            if !keep.is_null() {
                m.insert(remember::FILTERS.to_string(), keep);
            }
            *said.borrow_mut() = Some(done);
        })?;
        match said.into_inner() {
            Some(done) => done.map_err(problem),
            None => Err(SheetError::state(ErrorCode::StateWrite, "the saved filters were not changed")),
        }
    };
    if let Some(spec) = &ask.add {
        let parts: Vec<&str> = spec.split(':').collect();
        let times = parts.get(2).and_then(|n| n.parse::<u64>().ok());
        let (Some(tool), Some(key), Some(times)) = (parts.first().filter(|s| !s.is_empty()), parts.get(1).filter(|s| !s.is_empty()), times.filter(|_| parts.len() == 3)) else {
            return Err(SheetError::state(ErrorCode::StateOptions, format!("--state-add '{spec}': TOOL:KEY:TIMES, as in etcdump:n:200")));
        };
        for _ in 0..times {
            statefile::add_one(t, tool, key)?;
        }
        return Ok(vec![format!("{times} addition(s) to {key} of {tool} in {}", statefile::home_of(t))]);
    }
    if let Some(name) = &ask.save_filter {
        let f = filter::Filter::from_args(ask.from.as_deref(), ask.to.as_deref(), &ask.filters, Vec::new())?;
        let saved = Saved { name: name.clone(), filter: f.expr(), from: ask.from.clone().unwrap_or_default(), to: ask.to.clone().unwrap_or_default() };
        let said = change_filters(&|v| remember::save(v, &saved).map(|over| format!("filter `{}` {}: {}", saved.name.trim(), if over { "written over" } else { "saved" }, saved.said())))?;
        return Ok(vec![said, format!("kept in {}", statefile::home_of(t))]);
    }
    if let Some(spec) = &ask.rename_filter {
        let Some((old, new)) = spec.split_once('=') else {
            return Err(SheetError::state(ErrorCode::StateOptions, format!("--rename-filter '{spec}': OLD=NEW, the name it has and the name to give it")));
        };
        return Ok(vec![change_filters(&|v| remember::rename(v, old, new).map(|_| format!("filter `{}` is now `{}`", old.trim(), new.trim())))?]);
    }
    if let Some(name) = &ask.delete_filter {
        return Ok(vec![change_filters(&|v| remember::delete(v, name).map(|_| format!("filter `{}` deleted", name.trim())))?]);
    }
    if ask.list_filters {
        let all = remember::list(statefile::read_all(t)?.as_ref().and_then(|m| m.get(remember::FILTERS)));
        for f in &all {
            let cell = |s: &str| s.replace(['\t', '\n', '\r'], " ");
            writeln!(out, "{}\t{}\t{}\t{}", cell(&f.name), cell(&f.filter), cell(&f.from), cell(&f.to)).map_err(written)?;
        }
        return Ok(vec![format!("{} saved filter(s) of {}", all.len(), t.display())]);
    }
    if let Some(part) = &ask.part {
        let mut text = serde_json::to_string_pretty(&statefile::part(t, part)?).unwrap_or_default();
        text.push('\n');
        return match &ask.out {
            None => {
                out.write_all(text.as_bytes()).map_err(written)?;
                Ok(Vec::new())
            }
            Some(file) => {
                use std::io::Write;
                let failed = |e: std::io::Error| SheetError::state(ErrorCode::StateOptions, format!("--state-out {}: {}", file.display(), if e.kind() == std::io::ErrorKind::AlreadyExists { "the file exists and is not written over: name a new one".to_string() } else { format!("cannot be written ({e})") }));
                let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(file).map_err(failed)?;
                f.write_all(text.as_bytes()).map_err(failed)?;
                Ok(vec![format!("`{}` of {} written to {} ({} bytes)", part, t.display(), file.display(), text.len())])
            }
        };
    }
    let lines = statefile::describe(t);
    for line in &lines {
        writeln!(out, "{line}").map_err(written)?;
    }
    if statefile::describes_an_error(&lines) {
        // the line that says it is on standard output with the rest; the exit code says it too
        let other = format!("{}: ", ErrorCode::StateOther);
        let line = lines.iter().find(|l| l.starts_with("ED")).cloned().unwrap_or_default();
        let _ = out.flush();
        return Err(SheetError::state(if line.starts_with(&other) { ErrorCode::StateOther } else { ErrorCode::StateCorrupt }, line.split_once(": ").map(|(_, t)| t.to_string()).unwrap_or(line)));
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command line as `main` reads it into [`Asked`]: the options of this module, by name.
    fn cli(args: &[&str]) -> Asked {
        let mut a = Asked::default();
        let mut it = args.iter().copied();
        while let Some(arg) = it.next() {
            let mut val = || it.next().expect("a value").to_string();
            match arg {
                "--ui" => a.ui = true,
                "--ui-timeline" => a.ui_timeline.push(val().into()),
                "--ui-view" => a.ui_view = Some(val()),
                "--ui-from" => a.ui_from = Some(val()),
                "--ui-to" => a.ui_to = Some(val()),
                "--ui-filter" => a.ui_filter.push(val()),
                "--ui-event" => a.ui_event.push(val()),
                "--ui-events-file" => a.ui_events_file = Some(val().into()),
                "--ui-row" => a.ui_row = Some(val().parse().unwrap()),
                "--ui-columns" => a.ui_columns = Some(val()),
                "--ui-newest-first" => a.ui_newest_first = true,
                "--ui-agentc00pr" => a.ui_agentc00pr = true,
                "--ui-shortcuts" => a.ui_shortcuts = true,
                "--ui-renderer" => a.ui_renderer = Some(val()),
                "--ui-shot" => a.ui_shot = Some(val().into()),
                "--ui-shot-after" => a.ui_shot_after = Some(val().parse().unwrap()),
                "--ui-shot-scale" => a.ui_shot_scale = Some(val().parse().unwrap()),
                "--ui-shot-size" => a.ui_shot_size = Some(val()),
                "--ui-max-rows" => a.ui_max_rows = Some(val().parse().unwrap()),
                "--files-depth" => a.files_depth = Some(val()),
                "--filter-out" => a.filter_out = Some(val().into()),
                "--density-out" => a.density_out = Some(val().into()),
                "--density-bucket" => a.density_bucket = Some(val()),
                "--files-out" => a.files_out = Some(val().into()),
                "--areas-out" => a.areas_out = Some(val().into()),
                "--rules-out" => a.rules_out = Some(val().into()),
                "--users-out" => a.users_out = Some(val().into()),
                "--mark" => a.mark = Some(val()),
                "--note" => a.note = Some(val()),
                "--mark-all" => a.mark_all = true,
                "--mark-limit" => a.mark_limit = Some(val().parse().unwrap()),
                "--ui-motion" => a.ui_motion = true,
                "--ui-fresh" => a.ui_fresh = true,
                "--use-filter" => a.use_filter = Some(val()),
                "--state" => a.state = Some(val().into()),
                "--state-part" => a.state_part = Some(val()),
                "--state-out" => a.state_out = Some(val().into()),
                "--list-filters" => a.list_filters = true,
                "--save-filter" => a.save_filter = Some(val()),
                "--rename-filter" => a.rename_filter = Some(val()),
                "--delete-filter" => a.delete_filter = Some(val()),
                "--state-add" => a.state_add = Some(val()),
                "--to-agentc00pr" => a.to_agentc00pr = Some(val().into()),
                "--agentc00pr-name" => a.agentc00pr_name = Some(val()),
                "-d" => {
                    val();
                    a.evidence.push("-d")
                }
                "-f" => {
                    val();
                    a.evidence.push("-f")
                }
                "-o" => {
                    val();
                    a.evidence.push("-o")
                }
                "--stdout" => a.evidence.push("--stdout"),
                "--since" => {
                    val();
                    a.evidence.push("--since")
                }
                other => panic!("{other}: not an option of these tests"),
            }
        }
        a
    }

    fn code(args: &[&str]) -> ErrorCode {
        plan(&cli(args)).expect_err("refused").code()
    }

    #[test]
    fn evidence_alone_is_what_it_always_was() {
        assert!(matches!(plan(&cli(&["-d", "disk.E01", "-o", "t.csv"])).unwrap(), Plan::Evidence));
        assert!(matches!(plan(&cli(&[])).unwrap(), Plan::Evidence));
        assert_eq!(run(&cli(&["-d", "disk.E01", "-o", "t.csv"])), None, "evidence is read by the run it always was");
    }

    #[test]
    fn the_window_takes_its_options() {
        let Plan::Window(w) = plan(&cli(&["--ui", "--ui-timeline", "a.csv", "--ui-timeline", "b.csv", "--ui-view", "areas", "--ui-filter", "updater", "--ui-row", "3", "--files-depth", "2"])).unwrap() else { panic!("the window") };
        assert_eq!(w.timelines.len(), 2);
        assert_eq!(w.view.as_deref(), Some("areas"));
        assert_eq!(w.filters, vec!["updater"]);
        assert_eq!(w.row, Some(3));
        assert_eq!(w.files_depth.as_deref(), Some("2"));
        assert!(matches!(plan(&cli(&["--ui"])).unwrap(), Plan::Window(_)));
    }

    #[test]
    fn the_tables_take_theirs() {
        let Plan::Tables(a) = plan(&cli(&["--ui-timeline", "a.csv", "--ui-from", "2026-11-03", "--filter-out", "-", "--mark", "benign", "--note", "seen", "--mark-limit", "5", "--files-out", "o.csv", "--files-depth", "folder", "--areas-out", "p.csv", "--rules-out", "v.csv"])).unwrap() else { panic!("tables") };
        assert_eq!(a.from.as_deref(), Some("2026-11-03"));
        assert_eq!(a.filter_out.as_deref(), Some(std::path::Path::new("-")));
        assert_eq!((a.mark.as_deref(), a.note.as_deref(), a.mark_limit), (Some("benign"), Some("seen"), Some(5)));
        assert_eq!((a.files_depth.as_deref(), a.files_out.is_some(), a.areas_out.is_some(), a.rules_out.is_some()), (Some("folder"), true, true, true));
    }

    #[test]
    fn the_hand_over_takes_the_timeline_and_a_name() {
        let Plan::Agent { folder, name, timelines } = plan(&cli(&["--to-agentc00pr", "cases/one", "--agentc00pr-name", "one", "--ui-timeline", "a.csv"])).unwrap() else { panic!("the hand-over") };
        assert_eq!((folder, name.as_deref(), timelines.len()), (PathBuf::from("cases/one"), Some("one"), 1));
    }

    #[test]
    fn an_option_of_the_window_without_the_window_is_refused() {
        for args in [vec!["--ui-view", "areas"], vec!["--ui-row", "2"], vec!["--ui-columns", "all"], vec!["--ui-newest-first"], vec!["--ui-agentc00pr"], vec!["--ui-shortcuts"], vec!["--ui-renderer", "glow"], vec!["--ui-shot", "x.png"], vec!["--ui-shot-after", "1"], vec!["--ui-shot-scale", "2"], vec!["--ui-shot-size", "1280x720"]] {
            assert_eq!(code(&args), ErrorCode::WindowOptionNeedsUi, "{args:?}");
            // with a table asked for too: still the window's
            let mut with: Vec<&str> = vec!["--ui-timeline", "a.csv", "--filter-out", "-"];
            with.extend(&args);
            assert_eq!(code(&with), ErrorCode::WindowOptionNeedsUi, "{with:?}");
            // and with the hand-over
            let mut with: Vec<&str> = vec!["--ui-timeline", "a.csv", "--to-agentc00pr", "c"];
            with.extend(&args);
            assert_eq!(code(&with), ErrorCode::WindowOptionNeedsUi, "{with:?}");
        }
        for rows in [vec!["--ui-timeline", "a.csv"], vec!["--ui-filter", "updater"], vec!["--ui-from", "2026-11-03"], vec!["--ui-to", "2026-11-03"], vec!["--ui-event", ",,,WS01"], vec!["--ui-events-file", "rows.txt"], vec!["--ui-max-rows", "5"], vec!["--files-depth", "2"]] {
            assert_eq!(code(&rows), ErrorCode::WindowOptionNeedsUi, "{rows:?}");
        }
        assert_eq!(code(&["--agentc00pr-name", "x"]), ErrorCode::WindowOptionNeedsUi);
        assert_eq!(code(&["--agentc00pr-name", "x", "--ui-timeline", "a.csv", "--filter-out", "-"]), ErrorCode::WindowOptionNeedsUi);
        let e = plan(&cli(&["--ui-view", "areas", "--ui-shortcuts"])).unwrap_err();
        assert!(e.to_string().contains("--ui-view, --ui-shortcuts") && e.to_string().starts_with("ED829_WINDOW_OPTION_NEEDS_UI: "), "{e}");
        assert!(e.is_usage());
        let e = plan(&cli(&["--ui-filter", "x"])).unwrap_err().to_string();
        assert!(e.contains("--files-out") && e.contains("--to-agentc00pr"), "it says what can be asked: {e}");
    }

    #[test]
    fn what_does_not_go_together_is_refused() {
        for args in [
            vec!["--ui", "-d", "disk.E01"],
            vec!["--ui", "-f", "ssh"],
            vec!["--ui", "-o", "t.csv"],
            vec!["--ui", "--stdout"],
            vec!["--ui", "--since", "2026-11-01"],
            vec!["--ui", "--to-agentc00pr", "c"],
            vec!["--ui", "--ui-timeline", "a.csv", "--filter-out", "-"],
            vec!["--ui", "--ui-timeline", "a.csv", "--mark", "benign"],
            vec!["--ui", "--ui-timeline", "a.csv", "--files-out", "-"],
            vec!["--ui", "--agentc00pr-name", "x"],
            vec!["--ui-timeline", "a.csv", "--filter-out", "-", "-d", "disk.E01"],
            vec!["--ui-timeline", "a.csv", "--areas-out", "-", "-o", "t.csv"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "-d", "disk.E01"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "--filter-out", "-"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "--ui-filter", "updater"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "--files-depth", "2"],
        ] {
            assert_eq!(code(&args), ErrorCode::WindowConflict, "{args:?}");
        }
        let e = plan(&cli(&["--ui", "-d", "disk.E01", "-o", "t.csv"])).unwrap_err();
        assert!(e.to_string().contains("--ui cannot go with -d, -o"), "{e}");
        assert!(e.is_usage());
        assert_eq!(run(&cli(&["--ui", "-d", "disk.E01"])), Some(2), "a mistake in what was asked ends with 2");
    }

    #[test]
    fn a_run_ends_with_the_exit_code_of_what_went_wrong() {
        let d = std::env::temp_dir().join(format!("etcdump_desk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("taken")).unwrap();
        let t = d.join("t.csv");
        std::fs::write(&t, format!("{}\n", crate::timeline::header_line())).unwrap();
        let (t, taken, none) = (t.to_string_lossy().to_string(), d.join("taken").to_string_lossy().to_string(), d.join("none.csv").to_string_lossy().to_string());
        let mut quiet = cli(&["--ui-timeline", &t, "--files-out", &d.join("o.csv").to_string_lossy()]);
        quiet.quiet = true;
        assert_eq!(run(&quiet), Some(0));
        assert_eq!(run(&cli(&["--ui-timeline", &t, "--ui-filter", "usr=x", "--filter-out", "-"])), Some(2), "a filter that cannot be read");
        assert_eq!(run(&cli(&["--ui-timeline", &none, "--files-out", "-"])), Some(1), "a timeline that is not there");
        assert_eq!(run(&cli(&["--ui-timeline", &t, "--files-out", &taken])), Some(3), "an output that cannot be written");
        assert_eq!(run(&cli(&["--ui-timeline", &none, "--to-agentc00pr", &taken])), Some(1));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_reader_that_closed_its_end_is_no_failure() {
        use std::io::Write;
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }
        let mut p = Piped { to: Closed, closed: false };
        assert!(p.write_all(b"rows").is_ok() && p.flush().is_ok() && p.closed);
        // any other failure is still one
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert!(Piped { to: Full, closed: false }.write_all(b"rows").is_err());
    }

    #[cfg(not(feature = "ui"))]
    #[test]
    fn a_build_without_the_window_says_so() {
        let e = window(&WindowAsk::default()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::WindowNotBuilt);
        assert!(!has_window());
        assert_eq!(run(&cli(&["--ui"])), Some(1));
    }
}
