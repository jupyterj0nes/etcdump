# Diagnostic codes

Every code etcdump can print, with what it means and what to do about it. The ranges are in `src/diag.rs`. Codes starting with `EF` come from [evidencefs](https://github.com/jupyterj0nes/evidencefs); they are printed as that crate records them and explained in its own `docs/codes.md`.

| Code | Meaning |
|---|---|
| `ED000_RUN_STARTED` | the run started; the message gives the inputs and the thread count (shown with -v) |
| `ED001_RUN_DONE` | the run finished; the message gives the roots, files, items and rows (shown with -v) |
| `ED002_CLI_NO_INPUT` | no -d or -f was given: name at least one evidence item (a folder, a triage package, an archive or a disk image) |
| `ED003_CLI_NO_OUTPUT` | no -o was given: name the output folder (it is created when missing) |
| `ED004_CLI_EXPLAIN_UNKNOWN` | --explain names no etcdump code; --codes lists them all |
| `ED005_RUN_INPUT_MISSING` | an input path does not exist; it is skipped and the run goes on with the others |
| `ED006_RUN_NO_ROOT_ANYWHERE` | no input held a Linux root: there is nothing to read (hivedump reads Windows registry hives) |
| `ED007_RUN_THREADS` | the worker pool size: --threads, or every core when it is 0 (shown with -v) |
| `ED008_RUN_FILE_UNREADABLE` | a configuration file could not be read; it is in files.txt as unreadable and gives no rows |
| `ED009_RUN_FILE_TOO_LARGE` | a configuration file is larger than --max-file-bytes; it is one file item in the timeline and not parsed |
| `ED010_RUN_DELETED_READ` | a deleted configuration file or a previous version was read back from the file system; its rows carry state deleted |
| `ED011_RUN_DELETED_EMPTY` | a deleted configuration file is described by the metadata but nothing can be read back; it is in files.txt with no rows |
| `ED012_RUN_HUNT` | rules were run over every item; the message gives the significant, candidate and habitual rows (shown with -v) |
| `ED013_RUN_LIST_RULES` | --list-rules printed the rules that would run (built-in and --rules), then exited |
| `ED014_RUN_LIST_AREAS` | --list-areas printed the configuration areas etcdump reads, then exited |
| `ED015_RUN_MEASURE` | --measure: instead of a timeline, the rules were measured on the inputs taken as clean reference evidence; rarity.tsv and reference.tsv were written |
| `ED016_RUN_ITEM_DONE` | an input was read; the message gives its roots and configuration files (shown with -v) |
| `ED100_DISC_OPENED` | an evidence item was opened; the message gives its kind and mounts (shown with -v) |
| `ED101_DISC_OPEN_FAILED` | an evidence item could not be opened (not an image, archive or folder evidencefs reads; damaged; missing); it is skipped and the run goes on with the others |
| `ED102_DISC_NO_ROOT` | no Linux root (a folder holding etc/passwd or etc/hostname) was found in an item; it gives no configuration |
| `ED103_DISC_ROOT` | a Linux root was found; the message gives the mount and the folder that plays / (shown with -v) |
| `ED104_DISC_FILE` | a configuration file was found and given its area and parser (shown with -vv) |
| `ED105_DISC_WALK_LIMIT` | a walk under a root stopped at its limit (entries or depth); some configuration may be missing; the message names the folder |
| `ED106_DISC_READ_FAILED` | a configuration file could not be read from the evidence (damaged extents, a decompression error); it is listed in the inventory as unreadable |
| `ED107_DISC_TOO_LARGE` | a configuration file is larger than --max-file-bytes; it is listed as one file item and not parsed |
| `ED108_DISC_DELETED_SCAN` | the deleted entries of a mount were listed (ext4 journal, NTFS $MFT); the message gives how many fall under a root's configuration folders |
| `ED109_DISC_DELETED_UNREADABLE` | a deleted configuration file is described by the metadata but its content cannot be read back; it is listed with no items |
| `ED110_DISC_DELETED_SKIPPED` | --no-deleted: the deleted entries and previous versions of the mounts were not looked at |
| `ED111_DISC_SNAPSHOT` | a mount is a snapshot (a Volume Shadow Copy, an LVM snapshot); its rows carry state vss |
| `ED112_DISC_DPKG_LISTS` | the file lists under var/lib/dpkg/info were read for their times (one per installed package) to date the package rows |
| `ED113_DISC_HOSTNAME` | the computer name was taken from the evidence (etc/hostname, the triage package name) (shown with -v) |
| `ED114_DISC_HOSTNAME_FROM_NAME` | the computer name was taken from the item's file or folder name: no --hostname and nothing in the evidence names the host |
| `ED115_DISC_WINDOWS_ONLY` | an item holds a Windows root and no Linux one: etcdump reads Linux configuration (hivedump reads Windows hives) |
| `ED116_DISC_LINK` | a configuration file is a symbolic link; it is listed with its target and not followed (shown with -vv) |
| `ED117_DISC_USER_HOME` | a home folder was found under a root (home/<user>, root); its dotfiles, SSH files and autostart entries are read (shown with -vv) |
| `ED118_DISC_UNKNOWN_FILE` | a file under a configuration folder has no area etcdump knows (a backup, an editor swap file); it is skipped (shown with -vv) |
| `ED119_DISC_SKIPPED_BACKUP` | a backup or editor copy (passwd-, shadow-, *.bak, *.dpkg-old, *~, .swp) was read as its own file: backups keep the state before the last change |
| `ED120_DISC_ITEM_THREAD_FAILED` | the worker reading one evidence item stopped unexpectedly; that item gives nothing and the others go on |
| `ED121_DISC_NESTED` | an archive inside the item was opened as a mount of its own (shown with -v) |
| `ED122_DISC_ARCHIVE_TIMES` | a tar was unpacked to a temporary folder to be read: its files keep the modification time the archive stores, their creation, change and access times (the moment of unpacking) are left out so two runs give the same rows |
| `ED123_DISC_FOLDER_ATIME` | the access times of a host folder are left out: reading the files changes them, they are the collector's or this run's, not the suspect's (shown with -vv) |
| `ED200_PARSE_STARTED` | a configuration file is about to be parsed with the parser named in the message (shown with -vv) |
| `ED201_PARSE_DONE` | a configuration file was parsed; the message gives the parser and the item count (shown with -vv) |
| `ED202_PARSE_BINARY` | the file holds NUL bytes in its first 8 KB: it is not text (a compiled generator, a database), so it is listed as one file item and not parsed |
| `ED203_PARSE_NOT_UTF8` | the file is not valid UTF-8; invalid sequences were replaced with U+FFFD and the rest parsed as text |
| `ED204_PARSE_EMPTY` | the file is empty (or holds only comments and blank lines); it is listed in the inventory with no items |
| `ED205_PARSE_TOO_MANY_ITEMS` | the file gave more items than --max-items allows; the rest of the file was not read (raise the limit for a huge package database) |
| `ED210_PARSE_PASSWD_BAD_LINE` | lines of a passwd file do not have the seven colon-separated fields; they were skipped and counted |
| `ED211_PARSE_PASSWD_BAD_UID` | a passwd line has a uid or gid that is not a number; the account is kept with the text as written |
| `ED212_PARSE_PASSWD_DUPLICATE` | the same account name appears twice in a passwd file; both lines are kept (the first one wins at login), worth a look |
| `ED213_PARSE_GROUP_BAD_LINE` | lines of a group file do not have the four colon-separated fields; they were skipped and counted |
| `ED214_PARSE_SHADOW_BAD_LINE` | lines of a shadow or gshadow file do not have enough colon-separated fields; they were skipped and counted |
| `ED215_PARSE_SHADOW_HASH_WITHHELD` | password hashes were read from shadow/gshadow only to classify them (set, empty, locked, disabled) and name the scheme; no hash is written anywhere |
| `ED216_PARSE_SHADOW_BAD_DATE` | a shadow field that holds days since 1970 (last change, expiry) is not a number; it is shown as written and gives no row time |
| `ED220_PARSE_SUDO_BAD_LINE` | a sudoers line is neither a Defaults line, an alias, an include nor a user specification with an equal sign; it is kept as an unparsed line |
| `ED221_PARSE_SUDO_CONTINUATION` | a sudoers or shell line ends with a backslash and was joined with the next line before parsing (shown with -vv) |
| `ED222_PARSE_SUDO_INCLUDE` | a sudoers file includes another file or folder (@include, #includedir); the target is read when it is in the evidence, and the include itself is an item |
| `ED230_PARSE_SSH_BAD_LINE` | an SSH configuration line has a keyword and no value; it is kept with an empty value |
| `ED231_PARSE_SSH_MATCH_BLOCK` | an SSH configuration has Match or Host blocks: the directives inside are keyed `Match <criteria>\|<Keyword>` so a rule can tell them from the global ones |
| `ED232_PARSE_KEY_BAD_LINE` | an authorized_keys or known_hosts line holds no recognised key type (ssh-rsa, ssh-ed25519, ecdsa-sha2-*, sk-*, ssh-dss); it is kept as an unparsed line |
| `ED233_PARSE_KEY_HASHED_HOST` | known_hosts entries are hashed (HashKnownHosts): the host names cannot be read, only the key types (shown with -vv) |
| `ED234_PARSE_HOSTS_BAD_LINE` | a hosts-file line has an address and no name; it is kept with an empty value |
| `ED240_PARSE_FSTAB_BAD_LINE` | an fstab, crypttab or exports line has fewer fields than the format needs; it is kept with what it has |
| `ED241_PARSE_CRON_BAD_LINE` | a crontab line has neither five schedule fields nor an @keyword before the command; it is kept as an unparsed line |
| `ED242_PARSE_CRON_ENV` | a crontab sets an environment variable (SHELL, PATH, MAILTO...) for its jobs; it is an item of kind cron_env |
| `ED243_PARSE_AT_JOB` | an at job file was read: the shell header at writes is skipped and the commands after it are items |
| `ED250_PARSE_UNIT_BAD_LINE` | a line of a systemd unit or INI file is neither a [Section] header nor Key=Value; it is kept as an unparsed line |
| `ED251_PARSE_UNIT_NO_SECTION` | a Key=Value line comes before any [Section] header; it is keyed without a section |
| `ED252_PARSE_UNIT_DROPIN` | a systemd drop-in (unit.d/*.conf) was read; its directives override the unit's and are keyed the same way (shown with -vv) |
| `ED260_PARSE_PAM_BAD_LINE` | a PAM line does not have a type, a control and a module; it is kept as an unparsed line |
| `ED261_PARSE_PAM_INCLUDE` | a PAM file includes or substacks another one (@include, include, substack); the target is its own file and the include is an item |
| `ED270_PARSE_APT_BAD_LINE` | an APT sources line does not start with deb or deb-src followed by a URI; it is kept as an unparsed line |
| `ED271_PARSE_APT_DEB822` | an APT .sources file in the deb822 format was read: each stanza is one source item keyed by its URIs |
| `ED272_PARSE_DPKG_STANZA_BAD` | a stanza of /var/lib/dpkg/status has no Package field; it was skipped and counted |
| `ED273_PARSE_DPKG_INSTALL_TIME` | package rows take the time of the package's file list under /var/lib/dpkg/info (written at install or upgrade); packages without one take the status file's time |
| `ED274_PARSE_RPM_UNSUPPORTED` | an RPM database (rpmdb.sqlite, Packages) is in the evidence; it is listed as a file but its packages are not read (use rpm --dbpath on a copy) |
| `ED280_PARSE_KV_BAD_LINE` | a line of a key=value, key: value or key value file has no separator; it is kept with an empty value |
| `ED281_PARSE_SECRET_REDACTED` | a value whose key names a password, pre-shared key, token or secret was replaced by its length (`<redacted N chars>`); the setting is visible, its secret is not |
| `ED282_PARSE_LOGROTATE_SCRIPT` | a logrotate file runs a prerotate/postrotate/firstaction/lastaction script; its lines are items of kind logrotate_script |
| `ED290_PARSE_SCRIPT_SHEBANG` | a script's first line names its interpreter; it is an item of kind shebang (shown with -vv) |
| `ED291_PARSE_SCRIPT_LONG_LINE` | a line longer than 4096 characters was cut there in the item (the full line is in the evidence) |
| `ED292_PARSE_LINK` | the file is a symbolic link (an rc?.d entry, an enabled unit); it is one item whose value is the link target |
| `ED293_PARSE_FILE_ONLY` | the file is listed as one item (name and size) because its kind is not parsed line by line (a generator binary, a database, a lock) |
| `ED350_RULES_BUILTIN` | the built-in rules were loaded; the message gives how many (shown with -v) |
| `ED351_RULES_FILE_LOADED` | a rules file given with --rules was loaded; the message gives how many rules it adds (shown with -v) |
| `ED352_RULES_FILE_UNREADABLE` | a rules file or folder given with --rules cannot be read; the run goes on with the other rules |
| `ED353_RULES_YAML_INVALID` | a rules file is not a valid YAML list of rules; the message gives the line and column; none of its rules are used |
| `ED354_RULES_RULE_NO_NAME` | a rule has no name; it is skipped (every rule needs a stable name for hunt_why and the rarity table) |
| `ED355_RULES_RULE_NO_CONDITION` | a rule has neither an area, a path, a key, a value nor data texts: it would fire on everything, so it is skipped |
| `ED356_RULES_RULE_DUPLICATE` | two rules have the same name; the later one replaces the earlier one (a user rule can override a built-in one this way) |
| `ED357_RULES_BAD_SEVERITY` | a rule's severity is not high, medium or low; it is read as medium |
| `ED358_RULES_HIT` | a rule fired on an item (shown with -vv); the row's hunt columns say which and why |
| `ED359_RULES_HABITUAL` | a rule fired on an item the clean reference holds too, where the same rule fired: the row is habitual, not a finding |
| `ED360_RULES_NOISE` | a rule fired that the reference measured as noise (below 10 points: more than one reference item in ten); its clause is kept, it gives neither state nor points |
| `ED361_RULES_NOT_MEASURED` | a rule fired that the rarity table has no measurement for (a user rule, a new built-in one); it gives its state and 0 points until `etcdump --measure` is run |
| `ED362_RULES_DISABLED` | --no-hunt: no rule was run and the hunt columns are empty |
| `ED363_RULES_NO_BUILTIN` | --no-builtin-rules: only the rules of the --rules files were run |
| `ED364_RULES_SCORE_CAPPED` | a row's rules added up to more than 100 points; its score is 100 (shown with -vv) |
| `ED365_RULES_RARITY_TABLE` | the rarity table of the built-in rules was loaded; the message gives the reference size (shown with -v) |
| `ED366_RULES_RARITY_BAD_LINE` | a line of a rarity or reference table is not tab-separated as expected; it was skipped |
| `ED367_RULES_REFERENCE_LOADED` | a reference list (items of a clean host) was loaded with --reference; items in it are habitual (shown with -v) |
| `ED368_RULES_REFERENCE_UNREADABLE` | a reference list given with --reference cannot be read; the built-in one is used alone |
| `ED369_RULES_BAD_PATTERN` | a rule's wildcard has an unbalanced brace; it is matched as plain text |
| `ED450_ROWS_SORTED` | the rows were sorted by time, then by every other column, and rows identical in every column were written once |
| `ED451_ROWS_DUPLICATES` | rows identical in every column were collapsed: the same item reached etcdump twice (a file and its backup with the same content, two overlapping inputs) |
| `ED452_ROWS_NO_TIME` | a file has no usable time (a deleted entry without times, an archive member without a date); its rows carry an empty timestamp and sort first |
| `ED453_ROWS_JSON_FAILED` | a row could not be serialised to JSON (not expected: the fields are text and numbers); the row was skipped |
| `ED454_ROWS_EMPTY` | no row came out of the configuration: no Linux root, every file empty, or every row filtered out |
| `ED455_ROWS_ITEM_TIME` | rows of this file take the time the item itself carries (shadow's last change, a package's install) rather than the file's (shown with -vv) |
| `ED456_ROWS_FILE_TIME` | the row time is the file's modification time; the change and birth times are in detail when the file system keeps them (shown with -vv) |
| `ED500_OUT_DIR_FAILED` | the output folder could not be created; check the path and the permissions |
| `ED501_OUT_TIMELINE_FAILED` | timeline.csv could not be written (disk full, permissions, a program holding the file) |
| `ED502_OUT_JSON_FAILED` | timeline.jsonl could not be written; the CSV was |
| `ED503_OUT_DUMP_FAILED` | a text dump could not be written; the timeline still holds its rows |
| `ED504_OUT_INVENTORY_FAILED` | files.txt or roots.txt could not be written; the timeline was |
| `ED505_OUT_WRITTEN` | the outputs were written; the message gives the folder, the rows and the dumps (shown with -v) |
| `ED506_OUT_DUMP_NAME` | two roots would give the same dump name; the root folder was added to tell them apart (shown with -vv) |
| `ED507_OUT_NO_DUMPS` | --no-dumps: only the timeline, files.txt and roots.txt were written |
| `ED508_OUT_OVERWRITE` | the output folder already held an etcdump timeline; it was replaced (shown with -v) |
| `ED600_FILTER_TIME_INVALID` | a --since or --until value is not a UTC time; give `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM:SS` or the full `YYYY-MM-DDTHH:MM:SS.ffffffZ` |
| `ED601_FILTER_TIME_ORDER` | --since is after --until, so nothing can pass; check the two values |
| `ED602_FILTER_EXCLUDED_ALL` | the filters excluded every row; nothing is written, loosen --grep, --area, --since, --until or --only-hunted |
| `ED603_FILTER_APPLIED` | the filters kept this many rows out of the total |
| `ED604_FILTER_AREA_UNKNOWN` | an --area name is not one etcdump knows; --help lists the areas (accounts, sudo, ssh, keys, cron, systemd...) |
| `ED605_FILTER_GREP_EMPTY` | an empty --grep or --grep-not text matches everything or nothing and was ignored |
| `ED606_FILTER_ONLY_HUNTED` | --only-hunted: only rows a rule made significant or candidate were kept |
| `ED650_MEASURE_STARTED` | measuring the rules on the inputs, taken as clean reference evidence (shown with -v) |
| `ED651_MEASURE_NO_ITEMS` | the reference inputs gave no configuration item: nothing can be measured (is there a Linux root in them?) |
| `ED652_MEASURE_WRITTEN` | rarity.tsv and reference.tsv were written into the output folder; copy them into src/builtin/ to ship them |
| `ED653_MEASURE_WRITE_FAILED` | rarity.tsv or reference.tsv could not be written |
| `ED654_MEASURE_RULE_NOISE` | a rule fires on more than one reference item in ten (below 10 points): it is noise on stock hosts and gives neither state nor points |
| `ED655_MEASURE_FILTERED` | --measure ignores the filters (--grep, --area, --since, --until, --only-hunted): a measurement needs every item |
| `ED730_TABLE_NOT_FOUND` | the timeline named with --ui-timeline (or opened in the window) does not exist |
| `ED731_TABLE_UNREADABLE` | the timeline exists and cannot be opened (permissions, a lock of another program) |
| `ED732_TABLE_IS_DIRECTORY` | a folder was given where a timeline CSV goes; name the timeline.csv inside the folder etcdump wrote (-o) |
| `ED733_TABLE_EMPTY` | the file has no bytes, or no header line |
| `ED734_TABLE_NOT_ETCDUMP` | the header has 19 columns and they are not etcdump's: this is the timeline of another tool of the family |
| `ED735_TABLE_COLUMN_COUNT` | the header does not have the 19 columns of a timeline |
| `ED736_TABLE_IS_SUMMARY` | the file is a table written from a timeline (--density-out, --areas-out, --rules-out, --users-out, --files-out), given where the timeline itself goes |
| `ED737_TABLE_ROW_COLUMNS` | rows without the 19 columns: left out and counted when some rows are good, an error when none is (the file is damaged or was cut) |
| `ED738_TABLE_READ_FAILED` | reading failed after the file was opened (a disk or network error halfway) |
| `ED739_TABLE_CHANGED_ON_DISK` | another program wrote the timeline after it was read; read it again |
| `ED740_TABLE_TOO_LARGE` | more rows than one table holds (4,294,967,294, or --ui-max-rows); narrow the timeline first with --filter-out |
| `ED741_TABLE_BINARY` | the first line is not text (NUL bytes or not UTF-8): the file is not a CSV |
| `ED742_TABLE_IS_JSON` | the file is the JSON lines output (timeline.jsonl, --json), given where the CSV timeline (timeline.csv) goes |
| `ED743_TABLE_ROW_TIME` | rows whose timestamp is not empty and cannot be read: kept as rows with no time, counted, and left out of any time range |
| `ED744_TABLE_GIVEN_TWICE` | the same timeline was named twice; its rows would be in the table twice |
| `ED745_TABLE_NONE_GIVEN` | an option that works on timelines was given without --ui-timeline |
| `ED746_TABLE_LOAD_CANCELLED` | the reading of a timeline was stopped before its end (another one was opened, the window closed) |
| `ED747_TABLE_MEMORY` | the timelines would take more memory than is free: they are not read (ETCDUMP_UI_MEMORY_CHECK=off reads them whatever the memory; --filter-out writes a smaller timeline first) |
| `ED760_FILTER_UNKNOWN_COLUMN` | --ui-filter names a column the timeline does not have; the message lists the columns |
| `ED761_FILTER_UNTERMINATED_QUOTE` | a quote of the filter is opened and never closed |
| `ED762_FILTER_BAD_NUMBER` | a comparison (size>, hunt_score>=) with something that is not a number |
| `ED763_FILTER_EMPTY_VALUE` | a column with nothing after its `:` or `=`; an empty cell is asked for with `=none` |
| `ED764_FILTER_BAD_OPERATOR` | `>` or `<` on a column that is not a number (only size and hunt_score are), or `^` (a folder and everything under it) on a column that is not path |
| `ED765_FILTER_BAD_TIME` | --ui-from or --ui-to is not a UTC time (YYYY-MM-DD, with HH:MM or HH:MM:SS after it) |
| `ED766_FILTER_TIME_ORDER` | --ui-from is later than --ui-to |
| `ED767_FILTER_BAD_EVENT` | --ui-event (or a line of --ui-events-file) names no row: every field empty, or a time that is not one |
| `ED768_FILTER_EVENTS_FILE` | the file of --ui-events-file cannot be read |
| `ED769_FILTER_BAD_STATE` | `state=` with a word that is not live, vss, deleted or none |
| `ED770_FILTER_BAD_HUNT` | `hunt=` with a word that is not a state of the hunt (significant, candidate, flagged, habitual, none) |
| `ED771_FILTER_BAD_VERDICT` | `verdict=` with a word that is not confirmed, suspicious, benign, marked, unmarked or none |
| `ED772_FILTER_TOO_LONG` | a filter of more than 64 terms or 4096 characters |
| `ED773_FILTER_TIME_COLUMN` | `timestamp` used as a term of --ui-filter: a time range goes in --ui-from and --ui-to |
| `ED774_FILTER_BAD_SEVERITY` | `severity=` with a word that is not high, medium or low (the severity of a rule that fired, as hunt_why says it) |
| `ED780_MARKS_BAD_VERDICT` | --mark with a word that is not confirmed, suspicious, benign or none |
| `ED781_MARKS_NOTE_TOO_LONG` | a note of more than 4000 characters |
| `ED782_MARKS_NOTE_LINE_BREAK` | a note given with --note has a line break: a note is one line of the CSV |
| `ED783_MARKS_FILE_CHANGED` | the row to mark is not where it was when the timeline was read: another program wrote the file. Nothing is written |
| `ED784_MARKS_SAVE_FAILED` | the marks could not be written (disk full, the file locked); the timeline is as it was |
| `ED785_MARKS_READ_ONLY` | the timeline or its folder cannot be written to; in the window the marks are kept until they can be saved |
| `ED786_MARKS_NO_FILTER` | --mark or --note with no filter: marking every row needs --mark-all |
| `ED787_MARKS_NO_ROWS` | no row passes the filters: nothing was marked |
| `ED788_MARKS_TOO_MANY` | more rows pass the filters than --mark-limit allows in one go; nothing was marked |
| `ED789_MARKS_NOTHING_ASKED` | --mark-all or --mark-limit without --mark or --note |
| `ED800_AGENT_NOT_FOUND` | agentc00pr is not where AGENTC00PR_EXE says, nor next to etcdump, nor on the PATH |
| `ED801_AGENT_START_FAILED` | agentc00pr was found and could not be started |
| `ED802_AGENT_REFUSED` | agentc00pr did not take the timeline; its own last line says why |
| `ED803_AGENT_CASE_OPEN_ELSEWHERE` | the case is open in a window of agentc00pr, which is the one that saves it; add the timeline from there |
| `ED804_AGENT_TIMELINE_MISSING` | a timeline to take to agentc00pr does not exist |
| `ED805_AGENT_CASE_NAME` | a new case needs a name and the folder gives none (--agentc00pr-name) |
| `ED806_AGENT_TOO_MANY_ROWS` | more than 2000 rows handed to agentc00pr at once; narrow them or take the whole timeline |
| `ED807_AGENT_EVENTS_WRITE` | the file that names the rows to agentc00pr could not be written in the temporary folder |
| `ED808_AGENT_CASES_FAILED` | agentc00pr could not list its cases (agentc00pr --cases failed) |
| `ED809_AGENT_FOLDER_IS_FILE` | --to-agentc00pr names a file: a case of agentc00pr is a folder |
| `ED810_AGENT_NO_ROWS` | none of the rows named by agentc00pr (--ui-event, --ui-events-file) is in the timelines opened |
| `ED820_WINDOW_NOT_BUILT` | this etcdump was built without the window (--no-default-features); the table options do the same with no window |
| `ED821_WINDOW_PICTURE_NEEDS_SHOT` | --ui-renderer picture opens no window: it needs --ui-shot <PNG> |
| `ED822_WINDOW_SHOT_WRITE` | the picture of --ui-shot could not be written (its folder does not exist, or it names a folder) |
| `ED823_WINDOW_BAD_RENDERER` | --ui-renderer is not glow, software or picture |
| `ED824_WINDOW_OPEN_FAILED` | neither OpenGL nor the CPU renderer could open a window (no display); --ui-renderer picture draws without one |
| `ED825_WINDOW_BAD_VIEW` | --ui-view is not timeline, areas, rules, users or files |
| `ED826_WINDOW_BAD_SHOT_SIZE` | --ui-shot-size is not WIDTHxHEIGHT between 800x500 and 7680x4320, --ui-shot-scale is not between 1 and 3, or --ui-shot-after is not between 0 and 600 |
| `ED827_WINDOW_SHOT_TIMEOUT` | the picture was not taken in fifteen minutes: what was opening did not end |
| `ED828_WINDOW_BAD_COLUMNS` | --ui-columns names a column the timeline does not have |
| `ED829_WINDOW_OPTION_NEEDS_UI` | an option of the window was given without --ui, or rows were chosen and nothing was asked of them |
| `ED830_WINDOW_ROW_NOT_FOUND` | --ui-row names a row the rows shown do not have (rows are counted from 1) |
| `ED831_WINDOW_CONFLICT` | --ui, a table option or --to-agentc00pr together with evidence to read, or with each other |
| `ED832_WINDOW_FELL_BACK` | OpenGL could not open the window: the same command is started again drawn by the CPU (a warning: the window opens) |
| `ED833_WINDOW_SLOW_FRAMES` | frames came slowly for a while: the effects of the window were turned off so it answers at once (a warning; --ui-motion keeps them on) |
| `ED834_WINDOW_START_AGAIN` | OpenGL could not open the window, and etcdump could not be started again drawn by the CPU (--ui-renderer software asks for the CPU from the start) |
| `ED840_EXPORT_WRITE_FAILED` | a table (--filter-out, --density-out, --areas-out, --rules-out, --users-out, --files-out) could not be written |
| `ED841_EXPORT_OVER_INPUT` | an output names one of the timelines being read: it would be overwritten while it is read |
| `ED842_EXPORT_BAD_BUCKET` | --density-bucket is not a span of time (auto, 90s, 15m, 1h, 1d) |
| `ED843_EXPORT_BAD_DEPTH` | --files-depth is not `file` or a number from 1 to 32 |
| `ED860_STATE_CORRUPT` | the file etcdump keeps of a timeline (BASE.etcdump next to it, or the case.agentc00pr of its agentc00pr case) is there and is not a JSON object: it is left as it is and never written over |
| `ED861_STATE_WRITE` | that file could not be written (a folder without write permission, a full disk): what is remembered stays in the window until it closes |
| `ED863_STATE_BUSY` | another program held that file for more than 5 seconds: the change is written at the next one, or when the window closes |
| `ED864_STATE_PART` | --state-part names a part that is not kept of the timeline |
| `ED865_STATE_OTHER` | the file under the name this timeline would use is the one of another timeline: nothing is written to it |
| `ED866_STATE_NO_LOCK` | the folder gives no file locks (a network share): what is kept is written and read back to check it, but two programs saving in the same instant could lose a change (a warning) |
| `ED867_STATE_OPTIONS` | an option of --state given without what it goes with or with something it cannot go with, or --state-out naming a file that exists |
| `ED868_STATE_FILTER_NAME` | the name of a saved filter is empty, longer than 80 characters or has a line break, or --rename-filter gives the name of another saved filter |
| `ED869_STATE_FILTER_NOT_FOUND` | no filter is saved under that name for the timeline (--state <CSV> --list-filters lists them) |
| `ED870_STATE_FILTER_EMPTY` | --save-filter with no filter to save: give --ui-filter, --ui-from or --ui-to with it |
| `ED871_STATE_UNREAD` | one part of what is kept of a timeline is not of the kind this etcdump reads (a value of another type, a word a later etcdump added): that part alone is not used, it is left in the file and written back as found with every writing, and the rest is used (a warning) |
