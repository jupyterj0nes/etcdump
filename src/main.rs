//! etcdump: the configuration of every Linux root, as text and as a timeline.

use std::path::PathBuf;

use clap::{CommandFactory, Parser};
use etcdump::run::{code, Options};

/// The exit codes, documented in `--help` and docs/CLI.md.
pub mod exit {
    /// Rows were written (or a listing, --codes, --explain, --measure succeeded).
    pub const OK: i32 = 0;
    /// Nothing to write: no Linux root, no configuration, or the filters excluded every row.
    pub const NO_ROWS: i32 = 1;
    /// The command line was wrong.
    pub const USAGE: i32 = 2;
    /// The output folder or the timeline could not be written.
    pub const OUTPUT: i32 = 3;
}

const LONG_ABOUT: &str = "\
etcdump finds every Linux root in the inputs (a folder that plays / because it holds \
etc/passwd or etc/hostname: a mounted or copied volume, a UAC, CyLR or KAPE-style triage \
package, a zip or tar archive, or a disk image E01/raw/VHD/VHDX/VMDK with ext4, XFS or LVM \
volumes inside) and reads the configuration an investigation looks at, area by area: \
accounts (passwd, group, the state of each shadow password and its scheme, never the hash), \
sudo, SSH (daemon and client configuration, authorized keys, known hosts of every user), \
network, mounts, cron and at, systemd units, drop-ins, timers and generators, init scripts \
and rc.local, system and per-user shell profiles, ld.so.preload, kernel modules, udev rules, \
PAM, APT/yum/dnf sources and APT hooks, XDG autostart, motd scripts, environment and \
/etc/default, firewall rules, logrotate scripts, web server sites and installed packages \
(dpkg, dated by their file lists). Deleted configuration files and previous versions the file \
system still describes (the ext4 journal) are read too, with state deleted. Every item is \
checked against persistence and hardening rules (built in, plus your YAML files with \
--rules); a hit fills the row's hunt columns: significant for a high rule, candidate for a \
medium or low one, habitual when a clean reference host holds the same item, and a score that \
is the rule's measured rarity.\n\n\
The output folder gets timeline.csv in the c00pr 19-column format (one row per item at its \
file's modification time, or the item's own time where it has one: a password's last change, \
a package's install), one text dump per root and area that any grep can read, files.txt (one \
line per configuration file) and roots.txt.\n\n\
A timeline written before is worked on without reading evidence again: --ui opens a window on \
it (rows over time, the table with filters and the row picked in full, the areas, the rules \
that fired, the accounts and the files), and every thing the window does is an option with no \
window (--filter-out, --density-out, --areas-out, --rules-out, --users-out, --files-out, \
--mark, --note, --state, --to-agentc00pr). docs/window.md explains them.\n\n\
Exit codes: 0 rows were written, or what was asked of a timeline was done; 1 nothing to write \
(no Linux root, no configuration, or the filters excluded every row), or what was asked of a \
timeline could not be done; 2 the command line was wrong; 3 the output folder, the timeline, \
a table or a picture could not be written.\n\n\
Environment: ETCDUMP_PROGRESS_PIPE=1 makes the progress plain stderr lines \
`@@pb <done>/<total> <message>` for a program that runs etcdump as a child (agentc00pr). \
ETCDUMP_UI_RENDERER=glow|software says how the window is drawn when --ui-renderer does not. \
ETCDUMP_UI_MEMORY_CHECK=off reads a timeline whatever the memory that is free (a number of \
bytes, or one with k, m or g, is taken as the memory that is free). AGENTC00PR_EXE names \
agentc00pr when it is neither next to etcdump nor on the PATH.";

#[derive(Parser, Debug)]
#[command(name = "etcdump", version, about = "The configuration of every Linux root, as text and as a timeline.", long_about = LONG_ABOUT)]
pub struct Cli {
    /// Evidence to read, a folder: a mounted or copied volume, a triage package (UAC keeps the
    /// root under `[root]`, it is found by its etc/passwd), or any folder holding one or more
    /// Linux roots. Archives inside it are opened as mounts of their own, two levels deep.
    /// Repeat for several; each is read on its own thread and every row names its item first
    /// in source_file when more than one is given.
    #[arg(short = 'd', long = "dir", value_name = "FOLDER", help_heading = "Input")]
    pub dirs: Vec<PathBuf>,

    /// Evidence to read, a file: a disk image (E01 or its first segment, raw .dd/.raw/.img,
    /// split .001, VHD, VHDX, VMDK; every ext4, XFS and LVM volume inside is walked), a .zip
    /// (read in place) or a .tar/.tgz/.tar.gz (unpacked to a temporary folder). Repeat for
    /// several. A loose configuration file on its own holds no root and gives nothing: copy it
    /// under an etc/ folder and give that folder with -d.
    #[arg(short = 'f', long = "file", value_name = "FILE", help_heading = "Input")]
    pub files: Vec<PathBuf>,

    /// The computer name written in every row's `computer` column. Without it the name comes
    /// from the evidence (etc/hostname of the root, the triage package name), else from the
    /// input's file or folder name.
    #[arg(long, value_name = "NAME", help_heading = "Input")]
    pub hostname: Option<String>,

    /// Do not read deleted configuration files and previous versions. By default the deleted
    /// entries the file system still describes (the ext4 journal's copies of inodes and
    /// directory blocks, NTFS records) whose original path is a configuration file are read
    /// back and written with the `deleted` state and the `:deleted` artifact segment, so a
    /// sudoers line or a cron job removed after use is still seen.
    #[arg(long, help_heading = "Input")]
    pub no_deleted: bool,

    /// Do not read snapshot mounts (Volume Shadow Copies of an image, LVM snapshots). By
    /// default their configuration is read too, with the `vss` state.
    #[arg(long, help_heading = "Input")]
    pub no_vss: bool,

    /// Configuration files larger than this many bytes are listed as one file item and not
    /// parsed (a huge package database, a log someone named like a config). Default 32 MiB.
    #[arg(long, value_name = "BYTES", default_value_t = 32 << 20, help_heading = "Input")]
    pub max_file_bytes: u64,

    /// At most this many items are taken from one file; the rest of the file is not read and
    /// ED205 says so. 0 means no limit. Default 200000.
    #[arg(long, value_name = "N", default_value_t = 200_000, help_heading = "Input")]
    pub max_items: usize,

    /// More rules, as a YAML file or a folder of .yaml/.yml files, added to the built-in set
    /// (a rule with the name of a built-in one replaces it). Each rule names an area, a path
    /// glob, a key and a value wildcard, texts the value must or must not contain, a
    /// severity, a reason and a technique: `--list-rules` prints the built-in ones in that
    /// format. Repeat for several.
    #[arg(long, value_name = "PATH", help_heading = "Rules")]
    pub rules: Vec<PathBuf>,

    /// Do not run the built-in rules; only those of --rules. With neither, no row is judged.
    #[arg(long, help_heading = "Rules")]
    pub no_builtin_rules: bool,

    /// A reference list (the reference.tsv that --measure writes) of items a clean host of
    /// yours holds: rule hits on the very same items are habitual, not findings. Added to the
    /// built-in reference (stock RangeForge lab hosts). Repeat for several.
    #[arg(long, value_name = "FILE", help_heading = "Rules")]
    pub reference: Vec<PathBuf>,

    /// Do not run any rule: the hunt columns stay empty and the run is a little faster.
    #[arg(long, help_heading = "Rules")]
    pub no_hunt: bool,

    /// Print the rules that would run (built-in, plus --rules) as YAML, with their measured
    /// rarity, then exit.
    #[arg(long, help_heading = "Rules")]
    pub list_rules: bool,

    /// Measure the rules instead of writing a timeline: the inputs are taken as stock, clean
    /// hosts, every rule is run over every item, and rarity.tsv (per rule: hits, items,
    /// points) and reference.tsv (the items a rule fired on) are written into -o. Copy them
    /// into src/builtin/ to ship them, or give reference.tsv with --reference.
    #[arg(long, help_heading = "Rules")]
    pub measure: bool,

    /// The output folder, created if missing: timeline.csv (19 columns, UTF-8, RFC 4180,
    /// fixed-width UTC timestamps, sorted by time, duplicates collapsed), one
    /// `<mount>[_<root>]_<area>.txt` text dump per root and area (the item's name first when
    /// several inputs were given), files.txt (one line per configuration file: source, area,
    /// parser, state, size, modified, status, items, rows, rule hits), roots.txt, and with
    /// --json timeline.jsonl.
    #[arg(short = 'o', long = "output", value_name = "DIR", help_heading = "Output")]
    pub output: Option<PathBuf>,

    /// Also write timeline.jsonl: one JSON object per row with the same fields as the CSV and
    /// the hunt columns, for tools that prefer JSON lines.
    #[arg(long, help_heading = "Output")]
    pub json: bool,

    /// Do not write the text dumps; only timeline.csv, files.txt and roots.txt.
    #[arg(long, help_heading = "Output")]
    pub no_dumps: bool,

    /// Print a summary to standard output after the run: per input its computer and roots,
    /// per area the files, rows and rule hits, and the ten rows to read first.
    #[arg(long, help_heading = "Output")]
    pub summary: bool,

    /// Keep only the rows whose path, key or detail contains this text, ignoring case. Repeat
    /// for several texts: any of them matches. Applies to the timeline; the dumps keep every
    /// item so the context stays readable.
    #[arg(long, value_name = "TEXT", help_heading = "Filter")]
    pub grep: Vec<String>,

    /// Drop the rows whose path, key or detail contains this text, ignoring case. Repeat for
    /// several. Applied after --grep.
    #[arg(long = "grep-not", value_name = "TEXT", help_heading = "Filter")]
    pub grep_not: Vec<String>,

    /// Read only these areas, comma-separated or repeated: accounts, sudo, ssh, keys,
    /// network, mounts, cron, at, systemd, init, shell, preload, modules, udev, pam, sources,
    /// autostart, motd, environment, firewall, logrotate, web, packages (`--list-areas`
    /// explains each). Other files are not even read.
    #[arg(long, value_name = "AREA", help_heading = "Filter")]
    pub area: Vec<String>,

    /// Keep only rows at or after this UTC time: `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM:SS` or the
    /// full `YYYY-MM-DDTHH:MM:SS.ffffffZ`. Rows without a time are dropped when a bound is
    /// given.
    #[arg(long, value_name = "UTC", help_heading = "Filter")]
    pub since: Option<String>,

    /// Keep only rows before this UTC time (exclusive), same formats as --since.
    #[arg(long, value_name = "UTC", help_heading = "Filter")]
    pub until: Option<String>,

    /// Keep only the rows a rule made significant or candidate (not habitual, not unjudged):
    /// the findings alone.
    #[arg(long, help_heading = "Filter")]
    pub only_hunted: bool,

    /// Worker threads: inputs are opened in parallel up to this many, and files are parsed
    /// and judged on a pool of this size. 0 (the default) uses every core. The output is
    /// identical whatever the count.
    #[arg(long, value_name = "N", default_value_t = 0, help_heading = "Run")]
    pub threads: usize,

    /// More console detail: -v shows informational diagnostics (roots found, files, counts),
    /// -vv also every decision of etcdump and of evidencefs underneath. Errors and warnings
    /// always show.
    #[arg(short = 'v', long = "verbose", action = clap::ArgAction::Count, help_heading = "Run")]
    pub verbose: u8,

    /// Nothing on standard error: no progress bar, no diagnostics. The exit code still says
    /// how the run went and files.txt says what was read.
    #[arg(short = 'q', long, help_heading = "Run")]
    pub quiet: bool,

    /// List the configuration areas etcdump reads and what each holds, then exit.
    #[arg(long, help_heading = "Help")]
    pub list_areas: bool,

    /// List every diagnostic code etcdump can print (ED000 to ED879) with what it means and
    /// what to do about it, as a Markdown table, then exit. Codes starting with EF
    /// (evidencefs) are explained in that crate's docs/codes.md.
    #[arg(long, help_heading = "Help")]
    pub codes: bool,

    /// Explain one diagnostic code seen in a run, given as `ED210`, `ED210_NAME`, `210` or
    /// its bare name, then exit. Exit code 2 when the code does not exist.
    #[arg(long, value_name = "CODE", help_heading = "Help")]
    pub explain: Option<String>,

    /// Print the command-line reference (this help as Markdown, with the exit codes, the
    /// environment variables and examples), which is what docs/CLI.md holds, then exit.
    #[arg(long, help_heading = "Help")]
    pub cli_reference: bool,

    /// Open the window on timelines etcdump wrote before: a strip of rows over time to drag
    /// a range on, the table of the 19 columns with fast filters and the row picked in full
    /// (the path of the file with its name apart, the key, the value whole, each rule that
    /// fired with its severity and what it means), and four summaries (the areas of the
    /// configuration, the rules that fired, the accounts, the files), each with a jump to
    /// its rows. Your verdict and note on a row are written into the CSV itself (columns
    /// `verdict` and `notes`). Reads no evidence: it cannot go with -d, -f, -o or any option
    /// that reads evidence. docs/window.md explains it whole; what the window and the table
    /// options say when something is wrong has a code from ED730 to ED879 (--explain CODE).
    #[arg(long = "ui", help_heading = "Window")]
    pub ui: bool,

    /// A timeline.csv etcdump wrote (in the folder given with -o) to open in the window or
    /// to work on with the table options below. Repeatable: several timelines become one
    /// table in time order, each row knowing its file. Only a CSV with etcdump's 19
    /// columns is taken; anything else is refused with its own code (ED730 to ED747).
    #[arg(long = "ui-timeline", value_name = "CSV", help_heading = "Window")]
    pub ui_timeline: Vec<PathBuf>,

    /// The view the window opens on: `timeline` (every row, the default), `areas` (one line
    /// an area of each computer: rows, files, accounts, flagged, first and last change),
    /// `rules` (one line a rule that fired: severity, technique, rows, files, computers),
    /// `users` (one line an account: its rows, its SSH keys, sudo rules, cron and shell
    /// files) or `files` (one line a file, or a folder at --files-depth). Needs --ui.
    #[arg(long = "ui-view", value_name = "VIEW", help_heading = "Window")]
    pub ui_view: Option<String>,

    /// Only the rows dated at or after this UTC time: `2026-11-03`, `2026-11-03 14:00`,
    /// `2026-11-03 14:00:05`, or the same with a T and a Z. The time of a row is its file's
    /// modification time, or the item's own where it has one (time_source says which). For
    /// the window and for the table options. Rows with no time are outside any range.
    #[arg(long = "ui-from", value_name = "TIME", help_heading = "Window")]
    pub ui_from: Option<String>,

    /// Only the rows dated at or before this UTC time, written as --ui-from. The end is
    /// included: a day alone ends at its last second, a minute at its second 59. For the
    /// window and for the table options.
    #[arg(long = "ui-to", value_name = "TIME", help_heading = "Window")]
    pub ui_to: Option<String>,

    /// Narrow the rows; every term must pass, and the option is repeatable. A word is looked
    /// for in the path, the key and the detail, letters in any case (`nopasswd`,
    /// `"curl http"`). `column:text` contains, `column=text` is exactly, `column!=text`
    /// or a `-` before a term leaves out, `a|b` is either, `=none` an empty cell.
    /// `path^FOLDER` is every file under that folder (`path^etc/cron.d`; a path tells
    /// capital letters apart). The rules that fired, read out of hunt_why: `rule=NAME`,
    /// `rule:TEXT`, `severity=high|medium|low`, `technique=T1053.003`, `technique:T1053`.
    /// Numbers compare: `size>1k` (k, m, g, t), `hunt_score>=50`. Words checked:
    /// `state=live|vss|deleted`, `hunt=flagged|significant|candidate|habitual`,
    /// `verdict=marked|unmarked|confirmed|suspicious|benign`. Columns: the 19 of the CSV
    /// (timestamp excepted: use --ui-from and --ui-to), and the shorter names host, kind,
    /// id, file, item, name, type, value, data, source, score, why, note. A text with `:`
    /// or `=` in it goes in quotes or after its column (`artifact=etc:cron`).
    /// Example: --ui-filter "area=cron|systemd path^etc severity=high -value:run-parts".
    #[arg(long = "ui-filter", allow_hyphen_values = true, value_name = "FILTER", help_heading = "Window")]
    pub ui_filter: Vec<String>,

    /// Only this row, named as agentc00pr names rows: six fields between commas,
    /// TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL (the columns timestamp, path, key, computer,
    /// artifact and detail). An empty field asks nothing; the time is compared to the
    /// digits given (`2026-11-03 09:14:31` names every row of that second); the detail is
    /// everything after the fifth comma, commas and all. Repeatable. It is how agentc00pr
    /// opens this window on the rows picked there.
    /// Example: --ui-event "2026-11-03 09:14:31.250000,etc/cron.d/sync,job,web01,etc:cron,* * * * * root /tmp/.s | line=1 | file_modified=2026-11-03T09:14:31.250000Z"
    #[arg(long = "ui-event", allow_hyphen_values = true, value_name = "ROW", help_heading = "Window")]
    pub ui_event: Vec<String>,

    /// A file of rows as --ui-event takes them, one a line; empty lines and lines starting
    /// with # are skipped. What agentc00pr passes when the rows are many or carry quotes.
    #[arg(long = "ui-events-file", value_name = "FILE", help_heading = "Window")]
    pub ui_events_file: Option<PathBuf>,

    /// Open the window with this row picked and its detail shown: the Nth of the rows the
    /// filters leave, counted from 1 in the order shown. Needs --ui.
    #[arg(long = "ui-row", value_name = "N", help_heading = "Window")]
    pub ui_row: Option<u64>,

    /// The columns of the table: `default` (timestamp, computer, state, user, area, path,
    /// key, item_type, detail, hunt, verdict, notes; a column with nothing in any row is
    /// left out), `all` (the 19), or names between commas. Shown in the order of the CSV
    /// whatever the order given. Needs --ui.
    #[arg(long = "ui-columns", value_name = "LIST", help_heading = "Window")]
    pub ui_columns: Option<String>,

    /// Show the newest row at the top of the table; the oldest is first otherwise. A click on
    /// the timestamp header does the same in the window. Needs --ui.
    #[arg(long = "ui-newest-first", help_heading = "Window")]
    pub ui_newest_first: bool,

    /// Open the window on the dialog that takes the timeline to a case of agentc00pr (what
    /// its agentc00pr button does). Needs --ui. With no window: --to-agentc00pr.
    #[arg(long = "ui-agentc00pr", help_heading = "Window")]
    pub ui_agentc00pr: bool,

    /// Open the window on the list of what each key of the keyboard does in it (what the
    /// `?` key shows): moving, marking, the views, the filter box. Needs --ui.
    #[arg(long = "ui-shortcuts", help_heading = "Window")]
    pub ui_shortcuts: bool,

    /// How the window is drawn: `glow` (OpenGL), `software` (the CPU, for a VM without a GPU
    /// or a remote desktop) or `picture` (no window at all: draws in memory and writes
    /// --ui-shot, on a host with no screen). Chosen by itself when not given: the CPU on a
    /// remote desktop or with no GPU driver, and when OpenGL cannot open the window the
    /// same command is started again drawn by the CPU (ED832). Needs --ui.
    #[arg(long = "ui-renderer", value_name = "NAME", help_heading = "Window")]
    pub ui_renderer: Option<String>,

    /// Write a picture (PNG) of the window once everything has opened, then close it. With
    /// --ui-renderer picture no window is opened. A picture writes nothing else: what is
    /// remembered of the timeline is left as it is. For documentation and tests. Needs --ui.
    #[arg(long = "ui-shot", value_name = "PNG", help_heading = "Window")]
    pub ui_shot: Option<PathBuf>,

    /// Seconds to wait after everything has opened before the picture is taken, from 0 to
    /// 600 (0.4 when not given). Needs --ui-shot.
    #[arg(long = "ui-shot-after", value_name = "SECONDS", help_heading = "Window")]
    pub ui_shot_after: Option<f64>,

    /// Pixels for each point of the picture, from 1 to 3 (1 when not given): 2 gives a
    /// picture twice as wide and tall, as a high-density screen shows it. Needs --ui-shot.
    #[arg(long = "ui-shot-scale", value_name = "N", help_heading = "Window")]
    pub ui_shot_scale: Option<f32>,

    /// The size of the window in the picture, WIDTHxHEIGHT in points, from 800x500 to
    /// 7680x4320 (1500x940 when not given). Needs --ui-shot.
    #[arg(long = "ui-shot-size", value_name = "WxH", help_heading = "Window")]
    pub ui_shot_size: Option<String>,

    /// Keep the effects of the window (the fade of a tip, the slide of a menu) when the CPU
    /// draws it. They are off then, because each frame of an effect is drawn whole by the
    /// processor; with OpenGL they are on, until frames come slowly for a while (ED833).
    /// Needs --ui.
    #[arg(long = "ui-motion", help_heading = "Window")]
    pub ui_motion: bool,

    /// Open the window as if it had never been opened on this timeline: the view, filter,
    /// range, columns and row remembered from the last time are not put back. What is
    /// remembered stays in its file until something is changed in the window. Needs --ui.
    #[arg(long = "ui-fresh", help_heading = "Window")]
    pub ui_fresh: bool,

    /// Narrow the rows with a filter saved under this name for the first timeline given
    /// (saved in the window with Saved > Save the filter as..., or with --save-filter): its
    /// filter text is added to --ui-filter, and its range is used at each end --ui-from or
    /// --ui-to does not give. Capital letters in the name do not matter. For the window and
    /// for the table options.
    /// Example: --ui-timeline out/timeline.csv --use-filter "what runs" --filter-out rows.csv
    #[arg(long = "use-filter", value_name = "NAME", help_heading = "Window")]
    pub use_filter: Option<String>,

    /// Refuse a table of more rows than this (ED740) instead of reading it into memory: a
    /// guard for a machine with little of it. One table holds 4,294,967,294 rows at most.
    /// For the window and for the table options.
    #[arg(long = "ui-max-rows", value_name = "N", help_heading = "Window")]
    pub ui_max_rows: Option<u64>,

    /// What the files are summed at, in the Files view and in --files-out: `file` (each
    /// file by itself, the default), or a number from 1 to 32 (so many components of the
    /// path from the root, each line a folder with every file under it: etc/systemd is 2,
    /// home/alice/.ssh is 3).
    #[arg(long = "files-depth", value_name = "DEPTH", help_heading = "Window")]
    pub files_depth: Option<String>,

    /// Write the rows the filters leave (--ui-from, --ui-to, --ui-filter, --ui-event) to this
    /// CSV, byte for byte as the timelines have them, under the 19-column header, in time
    /// order: itself a timeline. `-` writes to standard output. Needs --ui-timeline; no
    /// window is opened.
    #[arg(long = "filter-out", value_name = "CSV", help_heading = "Tables of a timeline")]
    pub filter_out: Option<PathBuf>,

    /// Write the rows over time (the strip of the window) to this CSV: one line a bucket of
    /// time with rows in it, columns bucket_start_utc, bucket_seconds, rows, live, vss,
    /// deleted, flagged. `-` writes to standard output. Needs --ui-timeline.
    #[arg(long = "density-out", value_name = "CSV", help_heading = "Tables of a timeline")]
    pub density_out: Option<PathBuf>,

    /// The length of a bucket of --density-out: a number with s, m, h or d (`90s`, `15m`,
    /// `1h`, `1d`), or `auto` (the default: the shortest that gives 400 buckets at most).
    #[arg(long = "density-bucket", value_name = "SPAN", help_heading = "Tables of a timeline")]
    pub density_bucket: Option<String>,

    /// Write what each area of the configuration holds (the Areas view) to this CSV, one
    /// line an area of a computer, most rows first: computer, area, rows, files (how many
    /// different files), users (how many different accounts its rows concern), deleted
    /// (rows read from deleted files and previous versions), flagged (rows a rule made
    /// significant or candidate), significant, first_utc, last_utc. `-` is standard output.
    /// Needs --ui-timeline.
    #[arg(long = "areas-out", value_name = "CSV", help_heading = "Tables of a timeline")]
    pub areas_out: Option<PathBuf>,

    /// Write the rules that fired (the Rules view) to this CSV, one line a rule over every
    /// computer, most rows first: rule, severity, technique, rows, files, computers,
    /// flagged, habitual (rows the clean reference also has), deleted, first_utc, last_utc,
    /// why (what the rule means). A row two rules fired on is counted in both lines; a row
    /// no rule fired on is in none. `-` is standard output. Needs --ui-timeline.
    #[arg(long = "rules-out", value_name = "CSV", help_heading = "Tables of a timeline")]
    pub rules_out: Option<PathBuf>,

    /// Write what is configured for each account (the Users view) to this CSV, one line an
    /// account of a computer, most rows first: computer, user, rows, files, keys (rows of
    /// the area keys: authorized_keys and known_hosts), sudo (rows of the area sudo), cron
    /// (rows of the areas cron and at), shell (rows of the area shell), deleted, flagged,
    /// first_utc, last_utc. Rows with an empty user column are in no line. `-` is standard
    /// output. Needs --ui-timeline.
    #[arg(long = "users-out", value_name = "CSV", help_heading = "Tables of a timeline")]
    pub users_out: Option<PathBuf>,

    /// Write the files the rows came from (the Files view) to this CSV, most rows first:
    /// computer, area (empty when the rows of a folder are of several), path, rows, files
    /// (1 for a file; for a folder, how many different files under it), deleted, flagged,
    /// significant, first_utc, last_utc. --files-depth sums folders in the place of files.
    /// `-` is standard output. Needs --ui-timeline.
    #[arg(long = "files-out", value_name = "CSV", help_heading = "Tables of a timeline")]
    pub files_out: Option<PathBuf>,

    /// Give a verdict to every row the filters leave, written into the `verdict` column of
    /// the timelines themselves: `confirmed`, `suspicious`, `benign`, or `none` to take it
    /// off. The file is rewritten through a temporary file beside it; no other byte changes.
    /// Refused with no filter unless --mark-all. Needs --ui-timeline.
    #[arg(long = "mark", value_name = "VERDICT", help_heading = "Tables of a timeline")]
    pub mark: Option<String>,

    /// Write this note on every row the filters leave, in the `notes` column of the
    /// timelines themselves: one line of 4000 characters at most; an empty text takes the
    /// note off. Goes alone or with --mark. Refused with no filter unless --mark-all.
    #[arg(long = "note", allow_hyphen_values = true, value_name = "TEXT", help_heading = "Tables of a timeline")]
    pub note: Option<String>,

    /// Let --mark and --note write on every row of the timelines when no filter is given.
    /// Without it a run with no filter marks nothing and ends with ED786.
    #[arg(long = "mark-all", help_heading = "Tables of a timeline")]
    pub mark_all: bool,

    /// The most rows --mark and --note write in one run (100000 when not given): when more
    /// rows pass the filters nothing is marked and the run ends with ED788.
    #[arg(long = "mark-limit", value_name = "N", help_heading = "Tables of a timeline")]
    pub mark_limit: Option<u64>,

    /// Take the timelines given with --ui-timeline into a case of agentc00pr (the case
    /// workbench of the family) and open its window on it. FOLDER is a case, or a folder
    /// where one is made. agentc00pr is found through the variable AGENTC00PR_EXE, beside
    /// etcdump, or on the PATH. It runs `agentc00pr --case FOLDER [--new-case NAME] --add
    /// CSV --scan`, then `agentc00pr --case FOLDER --panel investigate --load-all`.
    #[arg(long = "to-agentc00pr", value_name = "FOLDER", help_heading = "agentc00pr")]
    pub to_agentc00pr: Option<PathBuf>,

    /// The name of the case --to-agentc00pr makes when FOLDER is not a case yet; the name of
    /// the folder when not given. Needs --to-agentc00pr.
    #[arg(long = "agentc00pr-name", value_name = "NAME", help_heading = "agentc00pr")]
    pub agentc00pr_name: Option<String>,

    /// Say where etcdump keeps what it remembers of this timeline (how the window was
    /// left, the saved filters, the agentc00pr case it was taken to), why there, and what
    /// it holds, one line a part; nothing is read but that file and nothing is written.
    /// Outside a case it is BASE.etcdump next to the timeline (timeline.csv ->
    /// timeline.etcdump, web01.etcdump.csv -> web01.etcdump), made only when there is
    /// something to remember. Inside a case of agentc00pr (a folder above the timeline
    /// holds case.json) it is the case.agentc00pr of the case, under timelines["<path of
    /// the timeline from the case folder>"].etcdump, and nothing is written next to the
    /// timeline. Goes alone, or with one of the options under this heading.
    /// Example: --state cases/intrusion/processed/web01/etcdump/timeline.csv
    #[arg(long = "state", value_name = "CSV", help_heading = "What is remembered of a timeline")]
    pub state: Option<PathBuf>,

    /// With --state: write one part of what is kept as JSON to standard output: `window`
    /// (how the window was left: view, filter, fast filters, range, order, columns and
    /// their widths, the detail, the row picked), `filters` (the saved filters),
    /// `agentc00pr` (the case the timeline was taken to), any other key the file has, or
    /// `all`. A part that is not kept ends with ED864.
    /// Example: --state out/timeline.csv --state-part window
    #[arg(long = "state-part", value_name = "NAME", help_heading = "What is remembered of a timeline")]
    pub state_part: Option<String>,

    /// With --state-part: write the part to this file and not to standard output. A file
    /// that exists is not written over (ED867): name a new one.
    #[arg(long = "state-out", value_name = "FILE", help_heading = "What is remembered of a timeline")]
    pub state_out: Option<PathBuf>,

    /// With --state: list the filters saved for the timeline on standard output, one a
    /// line: name, filter, from, to, separated by tabs. What the Saved menu of the window
    /// lists.
    #[arg(long = "list-filters", help_heading = "What is remembered of a timeline")]
    pub list_filters: bool,

    /// With --state: save the filter given with --ui-filter, --ui-from and --ui-to under
    /// this name for the timeline (80 characters at most, one line). A filter already saved
    /// under the name is written over. What Saved > Save the filter as... does in the
    /// window. With nothing to save it ends with ED870.
    /// Example: --state out/timeline.csv --save-filter "what runs" --ui-filter "area=cron|systemd|init severity=high"
    #[arg(long = "save-filter", value_name = "NAME", help_heading = "What is remembered of a timeline")]
    pub save_filter: Option<String>,

    /// With --state: give a saved filter another name, as OLD=NEW. Refused (ED868) when NEW
    /// is the name of another saved filter. Example: --rename-filter "runs=what runs as root"
    #[arg(long = "rename-filter", value_name = "OLD=NEW", help_heading = "What is remembered of a timeline")]
    pub rename_filter: Option<String>,

    /// With --state: delete the filter saved under this name for the timeline. The rows and
    /// the marks of the timeline are not touched: only the saved filter goes. A name that is
    /// not saved ends with ED869.
    #[arg(long = "delete-filter", value_name = "NAME", help_heading = "What is remembered of a timeline")]
    pub delete_filter: Option<String>,

    /// With --state: add one to a counter kept under a key of a tool, so many times
    /// (TOOL:KEY:TIMES): what the tests of the lossless writing run in several processes.
    #[arg(long = "state-add", value_name = "TOOL:KEY:TIMES", hide = true)]
    pub state_add: Option<String>,
}

/// The options about a timeline written before, and which options that read evidence
/// were given with them.
fn asked(cli: &Cli) -> etcdump::desk::Asked {
    let evidence: Vec<&'static str> = [
        (!cli.dirs.is_empty(), "-d"),
        (!cli.files.is_empty(), "-f"),
        (cli.output.is_some(), "-o"),
        (cli.json, "--json"),
        (cli.no_dumps, "--no-dumps"),
        (cli.summary, "--summary"),
        (cli.hostname.is_some(), "--hostname"),
        (cli.no_deleted, "--no-deleted"),
        (cli.no_vss, "--no-vss"),
        (!cli.rules.is_empty(), "--rules"),
        (cli.no_builtin_rules, "--no-builtin-rules"),
        (!cli.reference.is_empty(), "--reference"),
        (cli.no_hunt, "--no-hunt"),
        (cli.measure, "--measure"),
        (!cli.grep.is_empty(), "--grep"),
        (!cli.grep_not.is_empty(), "--grep-not"),
        (!cli.area.is_empty(), "--area"),
        (cli.since.is_some(), "--since"),
        (cli.until.is_some(), "--until"),
        (cli.only_hunted, "--only-hunted"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, name)| name)
    .collect();
    etcdump::desk::Asked {
        ui: cli.ui,
        ui_timeline: cli.ui_timeline.clone(),
        ui_view: cli.ui_view.clone(),
        ui_from: cli.ui_from.clone(),
        ui_to: cli.ui_to.clone(),
        ui_filter: cli.ui_filter.clone(),
        ui_event: cli.ui_event.clone(),
        ui_events_file: cli.ui_events_file.clone(),
        ui_row: cli.ui_row,
        ui_columns: cli.ui_columns.clone(),
        ui_newest_first: cli.ui_newest_first,
        ui_agentc00pr: cli.ui_agentc00pr,
        ui_shortcuts: cli.ui_shortcuts,
        ui_renderer: cli.ui_renderer.clone(),
        ui_shot: cli.ui_shot.clone(),
        ui_shot_after: cli.ui_shot_after,
        ui_shot_scale: cli.ui_shot_scale,
        ui_shot_size: cli.ui_shot_size.clone(),
        ui_motion: cli.ui_motion,
        ui_fresh: cli.ui_fresh,
        use_filter: cli.use_filter.clone(),
        state: cli.state.clone(),
        state_part: cli.state_part.clone(),
        state_out: cli.state_out.clone(),
        list_filters: cli.list_filters,
        save_filter: cli.save_filter.clone(),
        rename_filter: cli.rename_filter.clone(),
        delete_filter: cli.delete_filter.clone(),
        state_add: cli.state_add.clone(),
        ui_max_rows: cli.ui_max_rows,
        files_depth: cli.files_depth.clone(),
        filter_out: cli.filter_out.clone(),
        density_out: cli.density_out.clone(),
        density_bucket: cli.density_bucket.clone(),
        areas_out: cli.areas_out.clone(),
        rules_out: cli.rules_out.clone(),
        users_out: cli.users_out.clone(),
        files_out: cli.files_out.clone(),
        mark: cli.mark.clone(),
        note: cli.note.clone(),
        mark_all: cli.mark_all,
        mark_limit: cli.mark_limit,
        to_agentc00pr: cli.to_agentc00pr.clone(),
        agentc00pr_name: cli.agentc00pr_name.clone(),
        evidence,
        quiet: cli.quiet,
    }
}

/// docs/CLI.md: the help as Markdown.
pub fn cli_reference() -> String {
    let mut cmd = Cli::command();
    cmd.build();
    let help = cmd.render_long_help().to_string();
    let mut s = String::from("# Command line\n\nGenerated from `etcdump --help` by `ETCDUMP_WRITE_DOCS=1 cargo test --release --bin etcdump cli_reference`; a test fails when this file is stale.\n\n```text\n");
    s.push_str(help.trim_end());
    s.push_str("\n```\n\n## Exit codes\n\n| Code | Meaning |\n|-----:|---------|\n| 0 | Rows were written (or a listing, --codes, --explain or --measure succeeded), or what was asked of a timeline was done |\n| 1 | Nothing to write (no Linux root, no configuration, or the filters excluded every row), or what was asked of a timeline could not be done |\n| 2 | The command line was wrong (no input, no output, a bad time or area, an unknown code to explain) |\n| 3 | The output folder, the timeline, a table, the marks, a picture or what is remembered of a timeline could not be written |\n\n## Environment\n\n| Variable | Effect |\n|----------|--------|\n| `ETCDUMP_PROGRESS_PIPE=1` | Progress as plain stderr lines `@@pb <done>/<total> <message>` (one per update, at most four a second, an empty `@@pb` at the end) for a parent program that draws the bar itself |\n| `ETCDUMP_UI_RENDERER=glow` or `=software` | How the window is drawn when `--ui-renderer` does not say. etcdump sets it to `software` itself when it starts again because OpenGL could not open the window |\n| `ETCDUMP_UI_MEMORY_CHECK=off` | Read a timeline whatever the memory that is free; a size (`8g`, `512m`, a number of bytes) is taken as the free memory in the place of what the system says |\n| `AGENTC00PR_EXE` | Where agentc00pr is, when it is neither next to etcdump nor on the `PATH` (`--to-agentc00pr`, the agentc00pr button) |\n| `AGENTC00PR_CASE` | Set by agentc00pr when it opens the window: the case the timeline goes back to |\n\n## Examples\n\n```text\netcdump -d D:\\cases\\LNX01-triage -o D:\\cases\\LNX01-etc\netcdump -f uac-lnx01-linux-20261028.tar.gz -o out --summary\netcdump -f disk.E01 --hostname WEB01 --json -o out\netcdump -d triage --area sudo,ssh,keys,cron,systemd --only-hunted -o out\netcdump -d triage --rules D:\\rules\\linux --reference clean\\reference.tsv -o out\netcdump -d triage --grep /tmp/ --since 2026-11-01 -o out\netcdump -d clean-host-1 -d clean-host-2 --measure -o measured\netcdump --list-rules\netcdump --list-areas\netcdump --explain ED215\netcdump --ui --ui-timeline out/timeline.csv\netcdump --ui --ui-timeline out/timeline.csv --ui-view rules\netcdump --ui-timeline out/timeline.csv --ui-filter \"path^etc/cron.d severity=high\" --filter-out cron.csv\netcdump --ui-timeline out/timeline.csv --areas-out areas.csv --rules-out rules.csv --users-out users.csv --files-out folders.csv --files-depth 2\netcdump --ui-timeline out/timeline.csv --ui-filter \"rule=LNX-RUNS-FROM-TEMP\" --mark suspicious --note \"to review\"\netcdump --state out/timeline.csv --save-filter \"what runs\" --ui-filter \"area=cron|systemd|init severity=high\"\netcdump --ui-timeline out/timeline.csv --to-agentc00pr cases/intrusion\netcdump --ui --ui-timeline out/timeline.csv --ui-renderer picture --ui-shot window.png\n```\n");
    s
}

fn main() {
    std::process::exit(real_main());
}

fn real_main() -> i32 {
    let cli = Cli::parse();
    etcdump::diag::set_quiet(cli.quiet);
    etcdump::diag::set_verbosity(cli.verbose);
    evidencefs::diag::set_quiet(true);
    if cli.cli_reference {
        print!("{}", cli_reference());
        return exit::OK;
    }
    if cli.codes {
        print!("{}", etcdump::diag::codes_markdown());
        return exit::OK;
    }
    if let Some(what) = &cli.explain {
        return match etcdump::diag::lookup(what) {
            Some(c) => {
                println!("{c}\n\n{}", c.help);
                exit::OK
            }
            None => {
                etcdump::diag::error(code::CLI_EXPLAIN_UNKNOWN, format!("'{what}' is not an etcdump code; see --codes"));
                exit::USAGE
            }
        };
    }
    if cli.list_areas {
        for (a, d) in etcdump::discover::AREAS {
            println!("{a:<12} {d}");
        }
        etcdump::diag::info(code::RUN_LIST_AREAS, "areas listed");
        return exit::OK;
    }
    if cli.list_rules {
        let set = etcdump::rules::RuleSet::load(!cli.no_builtin_rules, &cli.rules, &cli.reference);
        print!("{}", list_rules(&set));
        etcdump::diag::info(code::RUN_LIST_RULES, format!("{} rule(s)", set.rules.len()));
        return exit::OK;
    }
    // with the window asked for, one processor is left to draw it: the reading, the
    // narrowing and the summing up of a timeline run on the others (--threads N is N)
    if cli.ui || cli.threads > 0 {
        let workers = etcdump::sheet::machine::workers(cli.threads, etcdump::sheet::machine::processors(), cli.ui);
        let _ = rayon::ThreadPoolBuilder::new().num_threads(workers).build_global();
    }
    // a timeline written before: the window, its tables, what is remembered of it, the
    // hand-over to agentc00pr
    if let Some(code) = etcdump::desk::run(&asked(&cli)) {
        return i32::from(code);
    }
    let mut inputs = cli.dirs.clone();
    inputs.extend(cli.files.iter().cloned());
    if inputs.is_empty() {
        etcdump::diag::error(code::CLI_NO_INPUT, "give at least one -d FOLDER or -f FILE (--help explains them)");
        return exit::USAGE;
    }
    let Some(output) = cli.output.clone() else {
        etcdump::diag::error(code::CLI_NO_OUTPUT, "give the output folder with -o DIR");
        return exit::USAGE;
    };
    let filter = match etcdump::filter::Filter::new(&cli.grep, &cli.grep_not, &cli.area, cli.since.as_deref(), cli.until.as_deref(), cli.only_hunted) {
        Ok(f) => f,
        Err(_) => return exit::USAGE,
    };
    let opts = Options { inputs, hostname: cli.hostname.clone(), no_deleted: cli.no_deleted, no_vss: cli.no_vss, max_file_bytes: cli.max_file_bytes, max_items: cli.max_items, rules: cli.rules.clone(), no_builtin_rules: cli.no_builtin_rules, reference: cli.reference.clone(), no_hunt: cli.no_hunt, filter, threads: cli.threads };
    if cli.measure {
        etcdump::diag::info(code::RUN_MEASURE, output.display().to_string());
        return match etcdump::measure::measure(&opts).and_then(|t| etcdump::measure::write(&output, &t)) {
            Ok(()) => exit::OK,
            Err(e) if e.code == etcdump::measure::code::MEASURE_NO_ITEMS => exit::NO_ROWS,
            Err(_) => exit::OUTPUT,
        };
    }
    let reporter = etcdump::progress::Reporter::new(cli.quiet);
    let progress = |done: usize, total: usize, what: &str| reporter.set(done, total, what);
    let outcome = match etcdump::run::run(&opts, &progress) {
        Ok(o) => o,
        Err(_) => {
            reporter.finish();
            return exit::USAGE;
        }
    };
    reporter.finish();
    if let Err(e) = etcdump::output::write(&output, &outcome, cli.json, !cli.no_dumps) {
        let _ = e;
        return exit::OUTPUT;
    }
    if cli.summary {
        print!("{}", outcome.summary_text());
    }
    if outcome.rows.is_empty() {
        exit::NO_ROWS
    } else {
        exit::OK
    }
}

/// The rules as YAML with their rarity, for --list-rules.
fn list_rules(set: &etcdump::rules::RuleSet) -> String {
    let mut s = String::from("# etcdump rules (built-in and --rules); points = measured rarity on the clean reference\n");
    for r in &set.rules {
        let m = set.rarity.get(&r.name).map(|m| format!("{} points ({} of {} reference items)", m.points, m.hits, m.rows)).unwrap_or_else(|| "not measured".into());
        s.push_str(&format!("\n- name: {}\n  # {m}\n", r.name));
        let opt = |k: &str, v: &Option<String>, s: &mut String| {
            if let Some(v) = v {
                s.push_str(&format!("  {k}: {v:?}\n"));
            }
        };
        let list = |k: &str, v: &[String], s: &mut String| {
            if !v.is_empty() {
                s.push_str(&format!("  {k}: {v:?}\n"));
            }
        };
        opt("area", &r.area, &mut s);
        opt("path", &r.path, &mut s);
        list("not_path", &r.not_path, &mut s);
        opt("key", &r.key, &mut s);
        list("not_key", &r.not_key, &mut s);
        opt("value", &r.value, &mut s);
        list("data", &r.data, &mut s);
        list("and_data", &r.and_data, &mut s);
        list("not_data", &r.not_data, &mut s);
        s.push_str(&format!("  severity: {}\n  why: {:?}\n  technique: {}\n", r.level(), r.why, r.technique));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses() {
        Cli::command().debug_assert();
        let c = Cli::parse_from(["etcdump", "-d", "a", "-f", "b.tgz", "--hostname", "H", "-o", "out", "--json", "--summary", "--no-dumps", "--no-deleted", "--no-vss", "--max-file-bytes", "10", "--max-items", "5", "--rules", "r.yaml", "--no-builtin-rules", "--reference", "ref.tsv", "--no-hunt", "--grep", "x", "--grep-not", "y", "--area", "sudo,ssh", "--since", "2024-01-01", "--until", "2025-01-01", "--only-hunted", "--threads", "4", "-vv", "-q"]);
        assert_eq!(c.dirs, vec![PathBuf::from("a")]);
        assert_eq!(c.files, vec![PathBuf::from("b.tgz")]);
        assert_eq!(c.output, Some(PathBuf::from("out")));
        assert!(c.json && c.summary && c.no_dumps && c.no_deleted && c.no_vss && c.no_builtin_rules && c.no_hunt && c.only_hunted && c.quiet);
        assert_eq!((c.max_file_bytes, c.max_items, c.threads, c.verbose), (10, 5, 4, 2));
        assert_eq!(c.area, vec!["sudo,ssh"]);
        let d = Cli::parse_from(["etcdump", "--list-rules"]);
        assert!(d.list_rules && d.output.is_none());
        assert_eq!(d.max_file_bytes, 32 << 20);
        assert_eq!(d.max_items, 200_000);
    }

    #[test]
    fn list_rules_prints_every_rule() {
        etcdump::diag::set_quiet(true);
        let set = etcdump::rules::RuleSet::load(true, &[], &[]);
        let text = list_rules(&set);
        for r in &set.rules {
            assert!(text.contains(&format!("- name: {}", r.name)));
        }
        assert!(text.contains("points"));
    }

    /// docs/CLI.md is what --cli-reference prints; ETCDUMP_WRITE_DOCS=1 rewrites it.
    #[test]
    fn cli_reference_is_current() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs").join("CLI.md");
        let now = cli_reference().replace("\r\n", "\n");
        if std::env::var_os("ETCDUMP_WRITE_DOCS").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &now).unwrap();
        }
        let on_disk = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert_eq!(on_disk.trim_end(), now.trim_end(), "docs/CLI.md is not what --cli-reference prints: run `ETCDUMP_WRITE_DOCS=1 cargo test --release --bin etcdump cli_reference`");
    }

    /// Every visible option says what it does, what it takes and what it needs.
    #[test]
    fn every_option_is_explained() {
        for a in Cli::command().get_arguments().filter(|a| !a.is_hide_set() && !matches!(a.get_id().as_str(), "help" | "version")) {
            let help = a.get_long_help().or(a.get_help()).map(|s| s.to_string()).unwrap_or_default();
            assert!(help.len() >= 60, "--{}: help of {} chars is too short", a.get_long().unwrap_or(""), help.len());
            if a.get_action().takes_values() {
                assert!(a.get_value_names().is_some_and(|v| !v.is_empty()), "--{} takes a value but names none", a.get_long().unwrap_or(""));
            }
            assert!(a.get_help_heading().is_some(), "--{} is under no heading", a.get_long().unwrap_or(""));
        }
        let about = Cli::command().get_long_about().map(|s| s.to_string()).unwrap_or_default();
        assert!(about.contains("Exit codes"));
        assert!(about.contains("ETCDUMP_PROGRESS_PIPE"));
    }

    #[test]
    fn reference_mentions_every_option_and_the_codes() {
        let r = cli_reference();
        for a in Cli::command().get_arguments() {
            if a.is_hide_set() {
                continue;
            }
            if let Some(l) = a.get_long() {
                assert!(r.contains(&format!("--{l}")), "--{l} missing from the reference");
            }
        }
        assert!(r.contains("## Exit codes") && r.contains("## Environment") && r.contains("## Examples"));
    }
}
