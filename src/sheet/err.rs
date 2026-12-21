//! What can go wrong with a timeline written before: reading it as a table, narrowing it,
//! marking it, handing it to agentc00pr, drawing the window, writing a table from it,
//! keeping what is remembered of it. Every
//! failure has a code of etcdump's catalogue (`ED730`-`ED879`, see `--codes`), declared
//! here once: the name used in the code ([`ErrorCode`]) and the constant the catalogue
//! lists ([`code`]).

use std::fmt;

use crate::diag::Code;

macro_rules! window_codes {
    ($( $variant:ident / $konst:ident = $id:literal, $help:literal; )*) => {
        /// The codes as the catalogue lists them.
        pub mod code {
            $crate::codes! { $( $konst = $id, $help; )* }
        }

        /// The codes of the window and of the table operations.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ErrorCode { $( $variant ),* }

        impl ErrorCode {
            /// Every one of them.
            pub const ALL: &'static [ErrorCode] = &[ $( ErrorCode::$variant ),* ];

            /// The code as the catalogue has it.
            pub fn code(self) -> Code {
                match self { $( ErrorCode::$variant => code::$konst ),* }
            }
        }
    };
}

window_codes! {
    // 730-759: a timeline read as a table
    TableNotFound / TABLE_NOT_FOUND = 730, "the timeline named with --ui-timeline (or opened in the window) does not exist";
    TableUnreadable / TABLE_UNREADABLE = 731, "the timeline exists and cannot be opened (permissions, a lock of another program)";
    TableIsDirectory / TABLE_IS_DIRECTORY = 732, "a folder was given where a timeline CSV goes; name the timeline.csv inside the folder etcdump wrote (-o)";
    TableEmpty / TABLE_EMPTY = 733, "the file has no bytes, or no header line";
    TableNotEtcdump / TABLE_NOT_ETCDUMP = 734, "the header has 19 columns and they are not etcdump's: this is the timeline of another tool of the family";
    TableColumnCount / TABLE_COLUMN_COUNT = 735, "the header does not have the 19 columns of a timeline";
    TableIsSummary / TABLE_IS_SUMMARY = 736, "the file is a table written from a timeline (--density-out, --areas-out, --rules-out, --users-out, --files-out), given where the timeline itself goes";
    TableRowColumns / TABLE_ROW_COLUMNS = 737, "rows without the 19 columns: left out and counted when some rows are good, an error when none is (the file is damaged or was cut)";
    TableReadFailed / TABLE_READ_FAILED = 738, "reading failed after the file was opened (a disk or network error halfway)";
    TableChangedOnDisk / TABLE_CHANGED_ON_DISK = 739, "another program wrote the timeline after it was read; read it again";
    TableTooLarge / TABLE_TOO_LARGE = 740, "more rows than one table holds (4,294,967,294, or --ui-max-rows); narrow the timeline first with --filter-out";
    TableBinary / TABLE_BINARY = 741, "the first line is not text (NUL bytes or not UTF-8): the file is not a CSV";
    TableIsJson / TABLE_IS_JSON = 742, "the file is the JSON lines output (timeline.jsonl, --json), given where the CSV timeline (timeline.csv) goes";
    TableRowTime / TABLE_ROW_TIME = 743, "rows whose timestamp is not empty and cannot be read: kept as rows with no time, counted, and left out of any time range";
    TableGivenTwice / TABLE_GIVEN_TWICE = 744, "the same timeline was named twice; its rows would be in the table twice";
    TableNoneGiven / TABLE_NONE_GIVEN = 745, "an option that works on timelines was given without --ui-timeline";
    TableLoadCancelled / TABLE_LOAD_CANCELLED = 746, "the reading of a timeline was stopped before its end (another one was opened, the window closed)";
    TableMemory / TABLE_MEMORY = 747, "the timelines would take more memory than is free: they are not read (ETCDUMP_UI_MEMORY_CHECK=off reads them whatever the memory; --filter-out writes a smaller timeline first)";

    // 760-779: the filter
    FilterUnknownColumn / FILTER_UNKNOWN_COLUMN = 760, "--ui-filter names a column the timeline does not have; the message lists the columns";
    FilterUnterminatedQuote / FILTER_UNTERMINATED_QUOTE = 761, "a quote of the filter is opened and never closed";
    FilterBadNumber / FILTER_BAD_NUMBER = 762, "a comparison (size>, hunt_score>=) with something that is not a number";
    FilterEmptyValue / FILTER_EMPTY_VALUE = 763, "a column with nothing after its `:` or `=`; an empty cell is asked for with `=none`";
    FilterBadOperator / FILTER_BAD_OPERATOR = 764, "`>` or `<` on a column that is not a number (only size and hunt_score are), or `^` (a folder and everything under it) on a column that is not path";
    FilterBadTime / FILTER_BAD_TIME = 765, "--ui-from or --ui-to is not a UTC time (YYYY-MM-DD, with HH:MM or HH:MM:SS after it)";
    FilterTimeOrder / FILTER_TIME_ORDER = 766, "--ui-from is later than --ui-to";
    FilterBadEvent / FILTER_BAD_EVENT = 767, "--ui-event (or a line of --ui-events-file) names no row: every field empty, or a time that is not one";
    FilterEventsFile / FILTER_EVENTS_FILE = 768, "the file of --ui-events-file cannot be read";
    FilterBadState / FILTER_BAD_STATE = 769, "`state=` with a word that is not live, vss, deleted or none";
    FilterBadHunt / FILTER_BAD_HUNT = 770, "`hunt=` with a word that is not a state of the hunt (significant, candidate, flagged, habitual, none)";
    FilterBadVerdict / FILTER_BAD_VERDICT = 771, "`verdict=` with a word that is not confirmed, suspicious, benign, marked, unmarked or none";
    FilterTooLong / FILTER_TOO_LONG = 772, "a filter of more than 64 terms or 4096 characters";
    FilterTimeColumn / FILTER_TIME_COLUMN = 773, "`timestamp` used as a term of --ui-filter: a time range goes in --ui-from and --ui-to";
    FilterBadSeverity / FILTER_BAD_SEVERITY = 774, "`severity=` with a word that is not high, medium or low (the severity of a rule that fired, as hunt_why says it)";

    // 780-799: the analyst's marks
    MarksBadVerdict / MARKS_BAD_VERDICT = 780, "--mark with a word that is not confirmed, suspicious, benign or none";
    MarksNoteTooLong / MARKS_NOTE_TOO_LONG = 781, "a note of more than 4000 characters";
    MarksNoteLineBreak / MARKS_NOTE_LINE_BREAK = 782, "a note given with --note has a line break: a note is one line of the CSV";
    MarksFileChanged / MARKS_FILE_CHANGED = 783, "the row to mark is not where it was when the timeline was read: another program wrote the file. Nothing is written";
    MarksSaveFailed / MARKS_SAVE_FAILED = 784, "the marks could not be written (disk full, the file locked); the timeline is as it was";
    MarksReadOnly / MARKS_READ_ONLY = 785, "the timeline or its folder cannot be written to; in the window the marks are kept until they can be saved";
    MarksNoFilter / MARKS_NO_FILTER = 786, "--mark or --note with no filter: marking every row needs --mark-all";
    MarksNoRows / MARKS_NO_ROWS = 787, "no row passes the filters: nothing was marked";
    MarksTooMany / MARKS_TOO_MANY = 788, "more rows pass the filters than --mark-limit allows in one go; nothing was marked";
    MarksNothingAsked / MARKS_NOTHING_ASKED = 789, "--mark-all or --mark-limit without --mark or --note";

    // 800-819: agentc00pr
    AgentNotFound / AGENT_NOT_FOUND = 800, "agentc00pr is not where AGENTC00PR_EXE says, nor next to etcdump, nor on the PATH";
    AgentStartFailed / AGENT_START_FAILED = 801, "agentc00pr was found and could not be started";
    AgentRefused / AGENT_REFUSED = 802, "agentc00pr did not take the timeline; its own last line says why";
    AgentCaseOpenElsewhere / AGENT_CASE_OPEN_ELSEWHERE = 803, "the case is open in a window of agentc00pr, which is the one that saves it; add the timeline from there";
    AgentTimelineMissing / AGENT_TIMELINE_MISSING = 804, "a timeline to take to agentc00pr does not exist";
    AgentCaseName / AGENT_CASE_NAME = 805, "a new case needs a name and the folder gives none (--agentc00pr-name)";
    AgentTooManyRows / AGENT_TOO_MANY_ROWS = 806, "more than 2000 rows handed to agentc00pr at once; narrow them or take the whole timeline";
    AgentEventsWrite / AGENT_EVENTS_WRITE = 807, "the file that names the rows to agentc00pr could not be written in the temporary folder";
    AgentCasesFailed / AGENT_CASES_FAILED = 808, "agentc00pr could not list its cases (agentc00pr --cases failed)";
    AgentFolderIsFile / AGENT_FOLDER_IS_FILE = 809, "--to-agentc00pr names a file: a case of agentc00pr is a folder";
    AgentNoRows / AGENT_NO_ROWS = 810, "none of the rows named by agentc00pr (--ui-event, --ui-events-file) is in the timelines opened";

    // 820-839: the window
    WindowNotBuilt / WINDOW_NOT_BUILT = 820, "this etcdump was built without the window (--no-default-features); the table options do the same with no window";
    WindowPictureNeedsShot / WINDOW_PICTURE_NEEDS_SHOT = 821, "--ui-renderer picture opens no window: it needs --ui-shot <PNG>";
    WindowShotWrite / WINDOW_SHOT_WRITE = 822, "the picture of --ui-shot could not be written (its folder does not exist, or it names a folder)";
    WindowBadRenderer / WINDOW_BAD_RENDERER = 823, "--ui-renderer is not glow, software or picture";
    WindowOpenFailed / WINDOW_OPEN_FAILED = 824, "neither OpenGL nor the CPU renderer could open a window (no display); --ui-renderer picture draws without one";
    WindowBadView / WINDOW_BAD_VIEW = 825, "--ui-view is not timeline, areas, rules, users or files";
    WindowBadShotSize / WINDOW_BAD_SHOT_SIZE = 826, "--ui-shot-size is not WIDTHxHEIGHT between 800x500 and 7680x4320, --ui-shot-scale is not between 1 and 3, or --ui-shot-after is not between 0 and 600";
    WindowShotTimeout / WINDOW_SHOT_TIMEOUT = 827, "the picture was not taken in fifteen minutes: what was opening did not end";
    WindowBadColumns / WINDOW_BAD_COLUMNS = 828, "--ui-columns names a column the timeline does not have";
    WindowOptionNeedsUi / WINDOW_OPTION_NEEDS_UI = 829, "an option of the window was given without --ui, or rows were chosen and nothing was asked of them";
    WindowRowNotFound / WINDOW_ROW_NOT_FOUND = 830, "--ui-row names a row the rows shown do not have (rows are counted from 1)";
    WindowConflict / WINDOW_CONFLICT = 831, "--ui, a table option or --to-agentc00pr together with evidence to read, or with each other";
    WindowFellBack / WINDOW_FELL_BACK = 832, "OpenGL could not open the window: the same command is started again drawn by the CPU (a warning: the window opens)";
    WindowSlowFrames / WINDOW_SLOW_FRAMES = 833, "frames came slowly for a while: the effects of the window were turned off so it answers at once (a warning; --ui-motion keeps them on)";
    WindowStartAgain / WINDOW_START_AGAIN = 834, "OpenGL could not open the window, and etcdump could not be started again drawn by the CPU (--ui-renderer software asks for the CPU from the start)";

    // 840-859: tables written from a timeline
    ExportWriteFailed / EXPORT_WRITE_FAILED = 840, "a table (--filter-out, --density-out, --areas-out, --rules-out, --users-out, --files-out) could not be written";
    ExportOverInput / EXPORT_OVER_INPUT = 841, "an output names one of the timelines being read: it would be overwritten while it is read";
    ExportBadBucket / EXPORT_BAD_BUCKET = 842, "--density-bucket is not a span of time (auto, 90s, 15m, 1h, 1d)";
    ExportBadDepth / EXPORT_BAD_DEPTH = 843, "--files-depth is not `file` or a number from 1 to 32";

    // 860-879: what is remembered of a timeline, in one file
    StateCorrupt / STATE_CORRUPT = 860, "the file etcdump keeps of a timeline (BASE.etcdump next to it, or the case.agentc00pr of its agentc00pr case) is there and is not a JSON object: it is left as it is and never written over";
    StateWrite / STATE_WRITE = 861, "that file could not be written (a folder without write permission, a full disk): what is remembered stays in the window until it closes";
    StateBusy / STATE_BUSY = 863, "another program held that file for more than 5 seconds: the change is written at the next one, or when the window closes";
    StatePart / STATE_PART = 864, "--state-part names a part that is not kept of the timeline";
    StateOther / STATE_OTHER = 865, "the file under the name this timeline would use is the one of another timeline: nothing is written to it";
    StateNoLock / STATE_NO_LOCK = 866, "the folder gives no file locks (a network share): what is kept is written and read back to check it, but two programs saving in the same instant could lose a change (a warning)";
    StateOptions / STATE_OPTIONS = 867, "an option of --state given without what it goes with or with something it cannot go with, or --state-out naming a file that exists";
    SavedFilterName / STATE_FILTER_NAME = 868, "the name of a saved filter is empty, longer than 80 characters or has a line break, or --rename-filter gives the name of another saved filter";
    SavedFilterNotFound / STATE_FILTER_NOT_FOUND = 869, "no filter is saved under that name for the timeline (--state <CSV> --list-filters lists them)";
    SavedFilterEmpty / STATE_FILTER_EMPTY = 870, "--save-filter with no filter to save: give --ui-filter, --ui-from or --ui-to with it";
    StateUnread / STATE_UNREAD = 871, "one part of what is kept of a timeline is not of the kind this etcdump reads (a value of another type, a word a later etcdump added): that part alone is not used, it is left in the file and written back as found with every writing, and the rest is used (a warning)";
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

/// A failure of the window or of a table operation: its code, what it is about, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetError {
    /// A timeline written before, read as a table.
    Table { code: ErrorCode, path: String, message: String },
    /// A filter over the rows of a table.
    Filter { code: ErrorCode, text: String, message: String },
    /// The analyst's verdict and notes, written into a timeline.
    Marks { code: ErrorCode, path: String, message: String },
    /// The hand-over with agentc00pr.
    Agent { code: ErrorCode, message: String },
    /// The window itself.
    Window { code: ErrorCode, message: String },
    /// A table written from a timeline.
    Export { code: ErrorCode, path: String, message: String },
    /// What etcdump keeps of a timeline, in one file.
    State { code: ErrorCode, message: String },
}

impl SheetError {
    pub fn code(&self) -> ErrorCode {
        match self {
            SheetError::Table { code, .. } | SheetError::Filter { code, .. } | SheetError::Marks { code, .. } | SheetError::Agent { code, .. } | SheetError::Window { code, .. } | SheetError::Export { code, .. } | SheetError::State { code, .. } => *code,
        }
    }

    pub fn table(code: ErrorCode, path: &std::path::Path, message: impl Into<String>) -> Self {
        SheetError::Table { code, path: path.display().to_string(), message: message.into() }
    }

    pub fn filter(code: ErrorCode, text: &str, message: impl Into<String>) -> Self {
        SheetError::Filter { code, text: text.to_string(), message: message.into() }
    }

    pub fn marks(code: ErrorCode, path: &std::path::Path, message: impl Into<String>) -> Self {
        SheetError::Marks { code, path: path.display().to_string(), message: message.into() }
    }

    pub fn agent(code: ErrorCode, message: impl Into<String>) -> Self {
        SheetError::Agent { code, message: message.into() }
    }

    pub fn window(code: ErrorCode, message: impl Into<String>) -> Self {
        SheetError::Window { code, message: message.into() }
    }

    pub fn state(code: ErrorCode, message: impl Into<String>) -> Self {
        SheetError::State { code, message: message.into() }
    }

    pub fn export(code: ErrorCode, path: &std::path::Path, message: impl Into<String>) -> Self {
        SheetError::Export { code, path: path.display().to_string(), message: message.into() }
    }

    /// Whether the mistake is in what was asked (an option, a filter): exit code 2, as
    /// every wrong command line of etcdump.
    pub fn is_usage(&self) -> bool {
        use ErrorCode::*;
        matches!(self, SheetError::Filter { .. })
            || matches!(
                self.code(),
                TableGivenTwice | TableNoneGiven | MarksBadVerdict | MarksNoteTooLong | MarksNoteLineBreak | MarksNoFilter | MarksNothingAsked | AgentCaseName | AgentFolderIsFile | WindowPictureNeedsShot | WindowBadRenderer | WindowBadView | WindowBadShotSize | WindowBadColumns | WindowOptionNeedsUi | WindowConflict | ExportOverInput | ExportBadBucket | ExportBadDepth | StatePart | StateOptions | SavedFilterName | SavedFilterNotFound | SavedFilterEmpty
            )
    }

    /// Whether something could not be written (a table, the marks, a picture): exit code 3,
    /// as a timeline that could not be written.
    pub fn is_write(&self) -> bool {
        use ErrorCode::*;
        matches!(self.code(), ExportWriteFailed | MarksSaveFailed | MarksReadOnly | WindowShotWrite | AgentEventsWrite | StateWrite)
    }

    /// The exit code of a run that ended with this: 2 a mistake in what was asked, 3 an
    /// output that could not be written, 1 anything else that could not be done.
    pub fn exit_code(&self) -> u8 {
        if self.is_usage() {
            2
        } else if self.is_write() {
            3
        } else {
            1
        }
    }
}

impl fmt::Display for SheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SheetError::Table { code, path, message } => write!(f, "{code}: timeline '{path}': {message}"),
            SheetError::Filter { code, text, message } => write!(f, "{code}: filter '{text}': {message}"),
            SheetError::Marks { code, path, message } => write!(f, "{code}: marks of '{path}': {message}"),
            SheetError::Agent { code, message } => write!(f, "{code}: agentc00pr: {message}"),
            SheetError::Window { code, message } => write!(f, "{code}: window: {message}"),
            SheetError::Export { code, path, message } => write!(f, "{code}: output '{path}': {message}"),
            SheetError::State { code, message } => write!(f, "{code}: {message}"),
        }
    }
}

impl std::error::Error for SheetError {}

pub type Result<T> = std::result::Result<T, SheetError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_in_the_catalogue_once_and_in_its_family() {
        assert_eq!(ErrorCode::ALL.len(), code::CODES.len());
        let catalog = crate::diag::catalog();
        for c in ErrorCode::ALL {
            let k = c.code();
            assert_eq!(catalog.iter().filter(|x| x.id == k.id).count(), 1, "{k}");
            assert_eq!(crate::diag::lookup(&k.tag()), Some(k));
            let family = k.name.split('_').next().unwrap();
            let range = match family {
                "TABLE" => 730..=759,
                "FILTER" => 760..=779,
                "MARKS" => 780..=799,
                "AGENT" => 800..=819,
                "WINDOW" => 820..=839,
                "EXPORT" => 840..=859,
                "STATE" => 860..=879,
                other => panic!("{k}: family {other}"),
            };
            assert!(range.contains(&k.id), "{k} is outside the range of its family");
            assert_eq!(format!("{c}"), k.tag());
        }
    }

    #[test]
    fn an_error_says_its_code_first_and_ends_a_run_with_the_code_of_its_kind() {
        let e = SheetError::table(ErrorCode::TableNotFound, std::path::Path::new("t.csv"), "no such file");
        assert_eq!(e.to_string(), "ED730_TABLE_NOT_FOUND: timeline 't.csv': no such file");
        assert_eq!((e.is_usage(), e.exit_code()), (false, 1));
        let e = SheetError::filter(ErrorCode::FilterBadTime, "soon", "not a time");
        assert!(e.to_string().starts_with("ED765_FILTER_BAD_TIME: filter 'soon'"));
        assert_eq!(e.exit_code(), 2);
        assert_eq!(SheetError::export(ErrorCode::ExportWriteFailed, std::path::Path::new("o"), "x").exit_code(), 3);
        assert_eq!(SheetError::marks(ErrorCode::MarksSaveFailed, std::path::Path::new("o"), "x").exit_code(), 3);
        assert_eq!(SheetError::window(ErrorCode::WindowConflict, "x").exit_code(), 2);
        assert_eq!(SheetError::agent(ErrorCode::AgentRefused, "x").exit_code(), 1);
        assert_eq!(SheetError::agent(ErrorCode::AgentRefused, "x").to_string(), "ED802_AGENT_REFUSED: agentc00pr: x");
        // what is remembered: a part or a name that is not there is a mistake in what was asked,
        // a file that cannot be written is an output that could not be written
        let e2 = SheetError::state(ErrorCode::SavedFilterNotFound, "no filter is saved under `x`");
        assert_eq!(e2.to_string(), "ED869_STATE_FILTER_NOT_FOUND: no filter is saved under `x`");
        assert_eq!(e2.exit_code(), 2);
        for c in [ErrorCode::StatePart, ErrorCode::StateOptions, ErrorCode::SavedFilterName, ErrorCode::SavedFilterEmpty] {
            assert_eq!(SheetError::state(c, "x").exit_code(), 2, "{c}");
        }
        assert_eq!(SheetError::state(ErrorCode::StateWrite, "x").exit_code(), 3);
        for c in [ErrorCode::StateCorrupt, ErrorCode::StateBusy, ErrorCode::StateOther, ErrorCode::StateNoLock, ErrorCode::StateUnread] {
            assert_eq!(SheetError::state(c, "x").exit_code(), 1, "{c}");
        }
        assert_eq!(SheetError::table(ErrorCode::TableMemory, std::path::Path::new("t.csv"), "x").exit_code(), 1);
        for c in [ErrorCode::WindowFellBack, ErrorCode::WindowSlowFrames, ErrorCode::WindowStartAgain] {
            assert_eq!(SheetError::window(c, "x").exit_code(), 1, "{c}");
        }
        let b: Box<dyn std::error::Error> = Box::new(e);
        assert!(b.to_string().contains("ED765"));
    }

    #[test]
    fn a_read_that_fails_halfway_is_table_read_failed_and_no_usage_mistake() {
        // a disk or a network that fails under a file already open cannot be staged here:
        // what is checked is how the failure is said and how the run ends
        let e = SheetError::table(ErrorCode::TableReadFailed, std::path::Path::new("t.csv"), "reading failed (Input/output error)");
        assert_eq!(e.to_string(), "ED738_TABLE_READ_FAILED: timeline 't.csv': reading failed (Input/output error)");
        assert!(!e.is_usage() && !e.is_write());
        assert_eq!(e.exit_code(), 1);
    }
}
