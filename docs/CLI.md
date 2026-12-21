# Command line

Generated from `etcdump --help` by `ETCDUMP_WRITE_DOCS=1 cargo test --release --bin etcdump cli_reference`; a test fails when this file is stale.

```text
etcdump finds every Linux root in the inputs (a folder that plays / because it holds etc/passwd or
etc/hostname: a mounted or copied volume, a UAC, CyLR or KAPE-style triage package, a zip or tar
archive, or a disk image E01/raw/VHD/VHDX/VMDK with ext4, XFS or LVM volumes inside) and reads the
configuration an investigation looks at, area by area: accounts (passwd, group, the state of each
shadow password and its scheme, never the hash), sudo, SSH (daemon and client configuration,
authorized keys, known hosts of every user), network, mounts, cron and at, systemd units, drop-ins,
timers and generators, init scripts and rc.local, system and per-user shell profiles, ld.so.preload,
kernel modules, udev rules, PAM, APT/yum/dnf sources and APT hooks, XDG autostart, motd scripts,
environment and /etc/default, firewall rules, logrotate scripts, web server sites and installed
packages (dpkg, dated by their file lists). Deleted configuration files and previous versions the
file system still describes (the ext4 journal) are read too, with state deleted. Every item is
checked against persistence and hardening rules (built in, plus your YAML files with --rules); a hit
fills the row's hunt columns: significant for a high rule, candidate for a medium or low one,
habitual when a clean reference host holds the same item, and a score that is the rule's measured
rarity.

The output folder gets timeline.csv in the c00pr 19-column format (one row per item at its file's
modification time, or the item's own time where it has one: a password's last change, a package's
install), one text dump per root and area that any grep can read, files.txt (one line per
configuration file) and roots.txt.

A timeline written before is worked on without reading evidence again: --ui opens a window on it
(rows over time, the table with filters and the row picked in full, the areas, the rules that fired,
the accounts and the files), and every thing the window does is an option with no window
(--filter-out, --density-out, --areas-out, --rules-out, --users-out, --files-out, --mark, --note,
--state, --to-agentc00pr). docs/window.md explains them.

Exit codes: 0 rows were written, or what was asked of a timeline was done; 1 nothing to write (no
Linux root, no configuration, or the filters excluded every row), or what was asked of a timeline
could not be done; 2 the command line was wrong; 3 the output folder, the timeline, a table or a
picture could not be written.

Environment: ETCDUMP_PROGRESS_PIPE=1 makes the progress plain stderr lines `@@pb <done>/<total>
<message>` for a program that runs etcdump as a child (agentc00pr).
ETCDUMP_UI_RENDERER=glow|software says how the window is drawn when --ui-renderer does not.
ETCDUMP_UI_MEMORY_CHECK=off reads a timeline whatever the memory that is free (a number of bytes, or
one with k, m or g, is taken as the memory that is free). AGENTC00PR_EXE names agentc00pr when it is
neither next to etcdump nor on the PATH.

Usage: etcdump [OPTIONS]

Options:
  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version

Input:
  -d, --dir <FOLDER>
          Evidence to read, a folder: a mounted or copied volume, a triage package (UAC keeps the
          root under `[root]`, it is found by its etc/passwd), or any folder holding one or more
          Linux roots. Archives inside it are opened as mounts of their own, two levels deep. Repeat
          for several; each is read on its own thread and every row names its item first in
          source_file when more than one is given

  -f, --file <FILE>
          Evidence to read, a file: a disk image (E01 or its first segment, raw .dd/.raw/.img, split
          .001, VHD, VHDX, VMDK; every ext4, XFS and LVM volume inside is walked), a .zip (read in
          place) or a .tar/.tgz/.tar.gz (unpacked to a temporary folder). Repeat for several. A
          loose configuration file on its own holds no root and gives nothing: copy it under an etc/
          folder and give that folder with -d

      --hostname <NAME>
          The computer name written in every row's `computer` column. Without it the name comes from
          the evidence (etc/hostname of the root, the triage package name), else from the input's
          file or folder name

      --no-deleted
          Do not read deleted configuration files and previous versions. By default the deleted
          entries the file system still describes (the ext4 journal's copies of inodes and directory
          blocks, NTFS records) whose original path is a configuration file are read back and
          written with the `deleted` state and the `:deleted` artifact segment, so a sudoers line or
          a cron job removed after use is still seen

      --no-vss
          Do not read snapshot mounts (Volume Shadow Copies of an image, LVM snapshots). By default
          their configuration is read too, with the `vss` state

      --max-file-bytes <BYTES>
          Configuration files larger than this many bytes are listed as one file item and not parsed
          (a huge package database, a log someone named like a config). Default 32 MiB
          
          [default: 33554432]

      --max-items <N>
          At most this many items are taken from one file; the rest of the file is not read and
          ED205 says so. 0 means no limit. Default 200000
          
          [default: 200000]

Rules:
      --rules <PATH>
          More rules, as a YAML file or a folder of .yaml/.yml files, added to the built-in set (a
          rule with the name of a built-in one replaces it). Each rule names an area, a path glob, a
          key and a value wildcard, texts the value must or must not contain, a severity, a reason
          and a technique: `--list-rules` prints the built-in ones in that format. Repeat for
          several

      --no-builtin-rules
          Do not run the built-in rules; only those of --rules. With neither, no row is judged

      --reference <FILE>
          A reference list (the reference.tsv that --measure writes) of items a clean host of yours
          holds: rule hits on the very same items are habitual, not findings. Added to the built-in
          reference (stock RangeForge lab hosts). Repeat for several

      --no-hunt
          Do not run any rule: the hunt columns stay empty and the run is a little faster

      --list-rules
          Print the rules that would run (built-in, plus --rules) as YAML, with their measured
          rarity, then exit

      --measure
          Measure the rules instead of writing a timeline: the inputs are taken as stock, clean
          hosts, every rule is run over every item, and rarity.tsv (per rule: hits, items, points)
          and reference.tsv (the items a rule fired on) are written into -o. Copy them into
          src/builtin/ to ship them, or give reference.tsv with --reference

Output:
  -o, --output <DIR>
          The output folder, created if missing: timeline.csv (19 columns, UTF-8, RFC 4180,
          fixed-width UTC timestamps, sorted by time, duplicates collapsed), one
          `<mount>[_<root>]_<area>.txt` text dump per root and area (the item's name first when
          several inputs were given), files.txt (one line per configuration file: source, area,
          parser, state, size, modified, status, items, rows, rule hits), roots.txt, and with --json
          timeline.jsonl

      --json
          Also write timeline.jsonl: one JSON object per row with the same fields as the CSV and the
          hunt columns, for tools that prefer JSON lines

      --no-dumps
          Do not write the text dumps; only timeline.csv, files.txt and roots.txt

      --summary
          Print a summary to standard output after the run: per input its computer and roots, per
          area the files, rows and rule hits, and the ten rows to read first

Filter:
      --grep <TEXT>
          Keep only the rows whose path, key or detail contains this text, ignoring case. Repeat for
          several texts: any of them matches. Applies to the timeline; the dumps keep every item so
          the context stays readable

      --grep-not <TEXT>
          Drop the rows whose path, key or detail contains this text, ignoring case. Repeat for
          several. Applied after --grep

      --area <AREA>
          Read only these areas, comma-separated or repeated: accounts, sudo, ssh, keys, network,
          mounts, cron, at, systemd, init, shell, preload, modules, udev, pam, sources, autostart,
          motd, environment, firewall, logrotate, web, packages (`--list-areas` explains each).
          Other files are not even read

      --since <UTC>
          Keep only rows at or after this UTC time: `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM:SS` or the full
          `YYYY-MM-DDTHH:MM:SS.ffffffZ`. Rows without a time are dropped when a bound is given

      --until <UTC>
          Keep only rows before this UTC time (exclusive), same formats as --since

      --only-hunted
          Keep only the rows a rule made significant or candidate (not habitual, not unjudged): the
          findings alone

Run:
      --threads <N>
          Worker threads: inputs are opened in parallel up to this many, and files are parsed and
          judged on a pool of this size. 0 (the default) uses every core. The output is identical
          whatever the count
          
          [default: 0]

  -v, --verbose...
          More console detail: -v shows informational diagnostics (roots found, files, counts), -vv
          also every decision of etcdump and of evidencefs underneath. Errors and warnings always
          show

  -q, --quiet
          Nothing on standard error: no progress bar, no diagnostics. The exit code still says how
          the run went and files.txt says what was read

Help:
      --list-areas
          List the configuration areas etcdump reads and what each holds, then exit

      --codes
          List every diagnostic code etcdump can print (ED000 to ED879) with what it means and what
          to do about it, as a Markdown table, then exit. Codes starting with EF (evidencefs) are
          explained in that crate's docs/codes.md

      --explain <CODE>
          Explain one diagnostic code seen in a run, given as `ED210`, `ED210_NAME`, `210` or its
          bare name, then exit. Exit code 2 when the code does not exist

      --cli-reference
          Print the command-line reference (this help as Markdown, with the exit codes, the
          environment variables and examples), which is what docs/CLI.md holds, then exit

Window:
      --ui
          Open the window on timelines etcdump wrote before: a strip of rows over time to drag a
          range on, the table of the 19 columns with fast filters and the row picked in full (the
          path of the file with its name apart, the key, the value whole, each rule that fired with
          its severity and what it means), and four summaries (the areas of the configuration, the
          rules that fired, the accounts, the files), each with a jump to its rows. Your verdict and
          note on a row are written into the CSV itself (columns `verdict` and `notes`). Reads no
          evidence: it cannot go with -d, -f, -o or any option that reads evidence. docs/window.md
          explains it whole; what the window and the table options say when something is wrong has a
          code from ED730 to ED879 (--explain CODE)

      --ui-timeline <CSV>
          A timeline.csv etcdump wrote (in the folder given with -o) to open in the window or to
          work on with the table options below. Repeatable: several timelines become one table in
          time order, each row knowing its file. Only a CSV with etcdump's 19 columns is taken;
          anything else is refused with its own code (ED730 to ED747)

      --ui-view <VIEW>
          The view the window opens on: `timeline` (every row, the default), `areas` (one line an
          area of each computer: rows, files, accounts, flagged, first and last change), `rules`
          (one line a rule that fired: severity, technique, rows, files, computers), `users` (one
          line an account: its rows, its SSH keys, sudo rules, cron and shell files) or `files` (one
          line a file, or a folder at --files-depth). Needs --ui

      --ui-from <TIME>
          Only the rows dated at or after this UTC time: `2026-11-03`, `2026-11-03 14:00`,
          `2026-11-03 14:00:05`, or the same with a T and a Z. The time of a row is its file's
          modification time, or the item's own where it has one (time_source says which). For the
          window and for the table options. Rows with no time are outside any range

      --ui-to <TIME>
          Only the rows dated at or before this UTC time, written as --ui-from. The end is included:
          a day alone ends at its last second, a minute at its second 59. For the window and for the
          table options

      --ui-filter <FILTER>
          Narrow the rows; every term must pass, and the option is repeatable. A word is looked for
          in the path, the key and the detail, letters in any case (`nopasswd`, `"curl http"`).
          `column:text` contains, `column=text` is exactly, `column!=text` or a `-` before a term
          leaves out, `a|b` is either, `=none` an empty cell. `path^FOLDER` is every file under that
          folder (`path^etc/cron.d`; a path tells capital letters apart). The rules that fired, read
          out of hunt_why: `rule=NAME`, `rule:TEXT`, `severity=high|medium|low`,
          `technique=T1053.003`, `technique:T1053`. Numbers compare: `size>1k` (k, m, g, t),
          `hunt_score>=50`. Words checked: `state=live|vss|deleted`,
          `hunt=flagged|significant|candidate|habitual`,
          `verdict=marked|unmarked|confirmed|suspicious|benign`. Columns: the 19 of the CSV
          (timestamp excepted: use --ui-from and --ui-to), and the shorter names host, kind, id,
          file, item, name, type, value, data, source, score, why, note. A text with `:` or `=` in
          it goes in quotes or after its column (`artifact=etc:cron`). Example: --ui-filter
          "area=cron|systemd path^etc severity=high -value:run-parts"

      --ui-event <ROW>
          Only this row, named as agentc00pr names rows: six fields between commas,
          TIME,PATH,KEY,COMPUTER,ARTIFACT,DETAIL (the columns timestamp, path, key, computer,
          artifact and detail). An empty field asks nothing; the time is compared to the digits
          given (`2026-11-03 09:14:31` names every row of that second); the detail is everything
          after the fifth comma, commas and all. Repeatable. It is how agentc00pr opens this window
          on the rows picked there. Example: --ui-event "2026-11-03
          09:14:31.250000,etc/cron.d/sync,job,web01,etc:cron,* * * * * root /tmp/.s | line=1 |
          file_modified=2026-11-03T09:14:31.250000Z"

      --ui-events-file <FILE>
          A file of rows as --ui-event takes them, one a line; empty lines and lines starting with #
          are skipped. What agentc00pr passes when the rows are many or carry quotes

      --ui-row <N>
          Open the window with this row picked and its detail shown: the Nth of the rows the filters
          leave, counted from 1 in the order shown. Needs --ui

      --ui-columns <LIST>
          The columns of the table: `default` (timestamp, computer, state, user, area, path, key,
          item_type, detail, hunt, verdict, notes; a column with nothing in any row is left out),
          `all` (the 19), or names between commas. Shown in the order of the CSV whatever the order
          given. Needs --ui

      --ui-newest-first
          Show the newest row at the top of the table; the oldest is first otherwise. A click on the
          timestamp header does the same in the window. Needs --ui

      --ui-agentc00pr
          Open the window on the dialog that takes the timeline to a case of agentc00pr (what its
          agentc00pr button does). Needs --ui. With no window: --to-agentc00pr

      --ui-shortcuts
          Open the window on the list of what each key of the keyboard does in it (what the `?` key
          shows): moving, marking, the views, the filter box. Needs --ui

      --ui-renderer <NAME>
          How the window is drawn: `glow` (OpenGL), `software` (the CPU, for a VM without a GPU or a
          remote desktop) or `picture` (no window at all: draws in memory and writes --ui-shot, on a
          host with no screen). Chosen by itself when not given: the CPU on a remote desktop or with
          no GPU driver, and when OpenGL cannot open the window the same command is started again
          drawn by the CPU (ED832). Needs --ui

      --ui-shot <PNG>
          Write a picture (PNG) of the window once everything has opened, then close it. With
          --ui-renderer picture no window is opened. A picture writes nothing else: what is
          remembered of the timeline is left as it is. For documentation and tests. Needs --ui

      --ui-shot-after <SECONDS>
          Seconds to wait after everything has opened before the picture is taken, from 0 to 600
          (0.4 when not given). Needs --ui-shot

      --ui-shot-scale <N>
          Pixels for each point of the picture, from 1 to 3 (1 when not given): 2 gives a picture
          twice as wide and tall, as a high-density screen shows it. Needs --ui-shot

      --ui-shot-size <WxH>
          The size of the window in the picture, WIDTHxHEIGHT in points, from 800x500 to 7680x4320
          (1500x940 when not given). Needs --ui-shot

      --ui-motion
          Keep the effects of the window (the fade of a tip, the slide of a menu) when the CPU draws
          it. They are off then, because each frame of an effect is drawn whole by the processor;
          with OpenGL they are on, until frames come slowly for a while (ED833). Needs --ui

      --ui-fresh
          Open the window as if it had never been opened on this timeline: the view, filter, range,
          columns and row remembered from the last time are not put back. What is remembered stays
          in its file until something is changed in the window. Needs --ui

      --use-filter <NAME>
          Narrow the rows with a filter saved under this name for the first timeline given (saved in
          the window with Saved > Save the filter as..., or with --save-filter): its filter text is
          added to --ui-filter, and its range is used at each end --ui-from or --ui-to does not
          give. Capital letters in the name do not matter. For the window and for the table options.
          Example: --ui-timeline out/timeline.csv --use-filter "what runs" --filter-out rows.csv

      --ui-max-rows <N>
          Refuse a table of more rows than this (ED740) instead of reading it into memory: a guard
          for a machine with little of it. One table holds 4,294,967,294 rows at most. For the
          window and for the table options

      --files-depth <DEPTH>
          What the files are summed at, in the Files view and in --files-out: `file` (each file by
          itself, the default), or a number from 1 to 32 (so many components of the path from the
          root, each line a folder with every file under it: etc/systemd is 2, home/alice/.ssh is 3)

Tables of a timeline:
      --filter-out <CSV>
          Write the rows the filters leave (--ui-from, --ui-to, --ui-filter, --ui-event) to this
          CSV, byte for byte as the timelines have them, under the 19-column header, in time order:
          itself a timeline. `-` writes to standard output. Needs --ui-timeline; no window is opened

      --density-out <CSV>
          Write the rows over time (the strip of the window) to this CSV: one line a bucket of time
          with rows in it, columns bucket_start_utc, bucket_seconds, rows, live, vss, deleted,
          flagged. `-` writes to standard output. Needs --ui-timeline

      --density-bucket <SPAN>
          The length of a bucket of --density-out: a number with s, m, h or d (`90s`, `15m`, `1h`,
          `1d`), or `auto` (the default: the shortest that gives 400 buckets at most)

      --areas-out <CSV>
          Write what each area of the configuration holds (the Areas view) to this CSV, one line an
          area of a computer, most rows first: computer, area, rows, files (how many different
          files), users (how many different accounts its rows concern), deleted (rows read from
          deleted files and previous versions), flagged (rows a rule made significant or candidate),
          significant, first_utc, last_utc. `-` is standard output. Needs --ui-timeline

      --rules-out <CSV>
          Write the rules that fired (the Rules view) to this CSV, one line a rule over every
          computer, most rows first: rule, severity, technique, rows, files, computers, flagged,
          habitual (rows the clean reference also has), deleted, first_utc, last_utc, why (what the
          rule means). A row two rules fired on is counted in both lines; a row no rule fired on is
          in none. `-` is standard output. Needs --ui-timeline

      --users-out <CSV>
          Write what is configured for each account (the Users view) to this CSV, one line an
          account of a computer, most rows first: computer, user, rows, files, keys (rows of the
          area keys: authorized_keys and known_hosts), sudo (rows of the area sudo), cron (rows of
          the areas cron and at), shell (rows of the area shell), deleted, flagged, first_utc,
          last_utc. Rows with an empty user column are in no line. `-` is standard output. Needs
          --ui-timeline

      --files-out <CSV>
          Write the files the rows came from (the Files view) to this CSV, most rows first:
          computer, area (empty when the rows of a folder are of several), path, rows, files (1 for
          a file; for a folder, how many different files under it), deleted, flagged, significant,
          first_utc, last_utc. --files-depth sums folders in the place of files. `-` is standard
          output. Needs --ui-timeline

      --mark <VERDICT>
          Give a verdict to every row the filters leave, written into the `verdict` column of the
          timelines themselves: `confirmed`, `suspicious`, `benign`, or `none` to take it off. The
          file is rewritten through a temporary file beside it; no other byte changes. Refused with
          no filter unless --mark-all. Needs --ui-timeline

      --note <TEXT>
          Write this note on every row the filters leave, in the `notes` column of the timelines
          themselves: one line of 4000 characters at most; an empty text takes the note off. Goes
          alone or with --mark. Refused with no filter unless --mark-all

      --mark-all
          Let --mark and --note write on every row of the timelines when no filter is given. Without
          it a run with no filter marks nothing and ends with ED786

      --mark-limit <N>
          The most rows --mark and --note write in one run (100000 when not given): when more rows
          pass the filters nothing is marked and the run ends with ED788

agentc00pr:
      --to-agentc00pr <FOLDER>
          Take the timelines given with --ui-timeline into a case of agentc00pr (the case workbench
          of the family) and open its window on it. FOLDER is a case, or a folder where one is made.
          agentc00pr is found through the variable AGENTC00PR_EXE, beside etcdump, or on the PATH.
          It runs `agentc00pr --case FOLDER [--new-case NAME] --add CSV --scan`, then `agentc00pr
          --case FOLDER --panel investigate --load-all`

      --agentc00pr-name <NAME>
          The name of the case --to-agentc00pr makes when FOLDER is not a case yet; the name of the
          folder when not given. Needs --to-agentc00pr

What is remembered of a timeline:
      --state <CSV>
          Say where etcdump keeps what it remembers of this timeline (how the window was left, the
          saved filters, the agentc00pr case it was taken to), why there, and what it holds, one
          line a part; nothing is read but that file and nothing is written. Outside a case it is
          BASE.etcdump next to the timeline (timeline.csv -> timeline.etcdump, web01.etcdump.csv ->
          web01.etcdump), made only when there is something to remember. Inside a case of agentc00pr
          (a folder above the timeline holds case.json) it is the case.agentc00pr of the case, under
          timelines["<path of the timeline from the case folder>"].etcdump, and nothing is written
          next to the timeline. Goes alone, or with one of the options under this heading. Example:
          --state cases/intrusion/processed/web01/etcdump/timeline.csv

      --state-part <NAME>
          With --state: write one part of what is kept as JSON to standard output: `window` (how the
          window was left: view, filter, fast filters, range, order, columns and their widths, the
          detail, the row picked), `filters` (the saved filters), `agentc00pr` (the case the
          timeline was taken to), any other key the file has, or `all`. A part that is not kept ends
          with ED864. Example: --state out/timeline.csv --state-part window

      --state-out <FILE>
          With --state-part: write the part to this file and not to standard output. A file that
          exists is not written over (ED867): name a new one

      --list-filters
          With --state: list the filters saved for the timeline on standard output, one a line:
          name, filter, from, to, separated by tabs. What the Saved menu of the window lists

      --save-filter <NAME>
          With --state: save the filter given with --ui-filter, --ui-from and --ui-to under this
          name for the timeline (80 characters at most, one line). A filter already saved under the
          name is written over. What Saved > Save the filter as... does in the window. With nothing
          to save it ends with ED870. Example: --state out/timeline.csv --save-filter "what runs"
          --ui-filter "area=cron|systemd|init severity=high"

      --rename-filter <OLD=NEW>
          With --state: give a saved filter another name, as OLD=NEW. Refused (ED868) when NEW is
          the name of another saved filter. Example: --rename-filter "runs=what runs as root"

      --delete-filter <NAME>
          With --state: delete the filter saved under this name for the timeline. The rows and the
          marks of the timeline are not touched: only the saved filter goes. A name that is not
          saved ends with ED869
```

## Exit codes

| Code | Meaning |
|-----:|---------|
| 0 | Rows were written (or a listing, --codes, --explain or --measure succeeded), or what was asked of a timeline was done |
| 1 | Nothing to write (no Linux root, no configuration, or the filters excluded every row), or what was asked of a timeline could not be done |
| 2 | The command line was wrong (no input, no output, a bad time or area, an unknown code to explain) |
| 3 | The output folder, the timeline, a table, the marks, a picture or what is remembered of a timeline could not be written |

## Environment

| Variable | Effect |
|----------|--------|
| `ETCDUMP_PROGRESS_PIPE=1` | Progress as plain stderr lines `@@pb <done>/<total> <message>` (one per update, at most four a second, an empty `@@pb` at the end) for a parent program that draws the bar itself |
| `ETCDUMP_UI_RENDERER=glow` or `=software` | How the window is drawn when `--ui-renderer` does not say. etcdump sets it to `software` itself when it starts again because OpenGL could not open the window |
| `ETCDUMP_UI_MEMORY_CHECK=off` | Read a timeline whatever the memory that is free; a size (`8g`, `512m`, a number of bytes) is taken as the free memory in the place of what the system says |
| `AGENTC00PR_EXE` | Where agentc00pr is, when it is neither next to etcdump nor on the `PATH` (`--to-agentc00pr`, the agentc00pr button) |
| `AGENTC00PR_CASE` | Set by agentc00pr when it opens the window: the case the timeline goes back to |

## Examples

```text
etcdump -d D:\cases\LNX01-triage -o D:\cases\LNX01-etc
etcdump -f uac-lnx01-linux-20261028.tar.gz -o out --summary
etcdump -f disk.E01 --hostname WEB01 --json -o out
etcdump -d triage --area sudo,ssh,keys,cron,systemd --only-hunted -o out
etcdump -d triage --rules D:\rules\linux --reference clean\reference.tsv -o out
etcdump -d triage --grep /tmp/ --since 2026-11-01 -o out
etcdump -d clean-host-1 -d clean-host-2 --measure -o measured
etcdump --list-rules
etcdump --list-areas
etcdump --explain ED215
etcdump --ui --ui-timeline out/timeline.csv
etcdump --ui --ui-timeline out/timeline.csv --ui-view rules
etcdump --ui-timeline out/timeline.csv --ui-filter "path^etc/cron.d severity=high" --filter-out cron.csv
etcdump --ui-timeline out/timeline.csv --areas-out areas.csv --rules-out rules.csv --users-out users.csv --files-out folders.csv --files-depth 2
etcdump --ui-timeline out/timeline.csv --ui-filter "rule=LNX-RUNS-FROM-TEMP" --mark suspicious --note "to review"
etcdump --state out/timeline.csv --save-filter "what runs" --ui-filter "area=cron|systemd|init severity=high"
etcdump --ui-timeline out/timeline.csv --to-agentc00pr cases/intrusion
etcdump --ui --ui-timeline out/timeline.csv --ui-renderer picture --ui-shot window.png
```
