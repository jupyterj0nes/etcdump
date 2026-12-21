//! The table of the timeline: the 19 columns of the file, in its order, the ones chosen in
//! sight. Only the rows in sight are drawn, each at a whole row from the first, so the
//! table moves the same over forty rows and over forty million.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use super::theme::{self, tint};
use super::{cell_text, short, Action, App, Pick, View, ROW_H};
use crate::sheet::summary::term_value;
use crate::sheet::table::{self, thousands, Col, NO_SCORE};

/// The room of the bar the rows are moved by.
const BAR: f32 = 12.0;
const HEAD: f32 = 28.0;

/// The narrowest and the widest a column can be made by hand.
pub const NARROWEST: f32 = 36.0;
pub const WIDEST: f32 = 1600.0;

/// The least room the path is left with when the other columns give way.
const OBJECT_LEAST: f32 = 172.0;

/// The width a column is given. `path` takes what the others leave, and the value
/// (`detail`) a part of it.
fn width(col: Col) -> f32 {
    match col {
        Col::Time => 184.0,
        Col::Computer => 88.0,
        Col::Artifact => 158.0,
        Col::EventId => 66.0,
        Col::State => 72.0,
        Col::User => 88.0,
        Col::Area => 104.0,
        Col::Path => 172.0,
        Col::Key => 150.0,
        Col::ItemType => 112.0,
        Col::TimeSource => 112.0,
        Col::Size => 70.0,
        Col::Detail => 240.0,
        Col::SourceFile => 220.0,
        Col::Hunt => 94.0,
        Col::Score => 84.0,
        Col::Why => 300.0,
        Col::Verdict => 84.0,
        Col::Notes => 96.0,
    }
}

/// The narrowest a column is still read at: what it gives way to before it leaves the
/// table.
fn least(col: Col) -> f32 {
    match col {
        Col::Time => 166.0,
        Col::Computer => 64.0,
        Col::Artifact => 112.0,
        Col::EventId => 56.0,
        Col::State => 68.0,
        Col::User => 62.0,
        Col::Area => 90.0,
        Col::Path => OBJECT_LEAST,
        Col::Key => 92.0,
        Col::ItemType => 80.0,
        Col::TimeSource => 82.0,
        Col::Size => 56.0,
        Col::Detail => 130.0,
        Col::Why | Col::SourceFile => 120.0,
        Col::Hunt => 78.0,
        Col::Score => 80.0,
        Col::Verdict => 74.0,
        Col::Notes => 52.0,
    }
}

/// How much a column matters when the table is too narrow for all of them: the one with
/// the lowest number leaves first. The time and the path never leave; what a configuration
/// row is read by (the key, its value, the area, what the rules and the analyst say of it)
/// stays longest.
pub fn priority(col: Col) -> u8 {
    match col {
        Col::Time => 100,
        Col::Path => 99,
        Col::Key => 92,
        Col::Detail => 90,
        Col::Area => 88,
        Col::Hunt => 85,
        Col::Verdict => 80,
        Col::User => 70,
        Col::State => 65,
        Col::ItemType => 60,
        Col::Notes => 55,
        Col::Computer => 50,
        Col::Artifact => 42,
        Col::Score => 40,
        Col::Size => 30,
        Col::Why => 28,
        Col::TimeSource => 20,
        Col::EventId => 15,
        Col::SourceFile => 12,
    }
}

/// The words of a column's header: the name the file gives it.
fn head_name(col: Col) -> &'static str {
    col.name()
}

/// The columns of a table laid out in a room.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Laid {
    /// The columns in the table, in order.
    pub cols: Vec<Col>,
    /// Where each starts and how wide it is.
    pub edges: Vec<(f32, f32)>,
    /// The width of them all: more than the room when the table moves sideways.
    pub total: f32,
    /// The columns chosen that are not in the table for lack of room.
    pub gave_way: Vec<Col>,
}

/// Where each column shown starts and how wide it is, in a table `room` wide.
///
/// `by_hand` are the widths the analyst dragged: such a column keeps its width and never
/// leaves. With `fit`, the table never moves sideways while the time and the path can
/// be read: the columns first get narrower, each down to the least it is read at, and when
/// that is not enough the ones that matter least leave the table (they stay in the detail
/// of the row and in the Columns menu). Without `fit`, every column chosen is in the table
/// at its width, and the table moves sideways when they do not fit. The path takes the
/// room left over, and the value a part of it.
pub fn layout(cols: &[Col], room: f32, by_hand: &std::collections::BTreeMap<Col, f32>, fit: bool) -> Laid {
    let hand = |c: Col| by_hand.get(&c).map(|w| w.clamp(NARROWEST, WIDEST));
    let mut shown: Vec<Col> = cols.to_vec();
    let mut widths: Vec<f32> = shown.iter().map(|c| hand(*c).unwrap_or(width(*c))).collect();
    let mut gave_way = Vec::new();
    if fit {
        // the object is left its least room, when it is not sized by hand
        let object_room = |shown: &[Col]| if shown.contains(&Col::Path) && hand(Col::Path).is_none() { OBJECT_LEAST - width(Col::Path) } else { 0.0 };
        let floor = |c: Col| hand(c).unwrap_or(if c == Col::Path { width(c) } else { least(c) });
        // the ones that matter least leave, until the rest fit at their least
        loop {
            let need: f32 = shown.iter().map(|c| floor(*c)).sum::<f32>() + object_room(&shown);
            if need <= room {
                break;
            }
            let leaves = shown.iter().enumerate().filter(|(_, c)| hand(**c).is_none() && !matches!(c, Col::Time | Col::Path)).min_by_key(|(_, c)| priority(**c)).map(|(i, _)| i);
            match leaves {
                Some(i) => gave_way.push(shown.remove(i)),
                // nothing left that may leave: the table moves sideways
                None => break,
            }
        }
        widths = shown.iter().map(|c| hand(*c).unwrap_or(width(*c))).collect();
        // and the ones that stay get narrower, each by its share of what it can give
        let over = widths.iter().sum::<f32>() + object_room(&shown) - room;
        if over > 0.0 {
            let slack: Vec<f32> = shown.iter().zip(&widths).map(|(c, w)| (w - floor(*c)).max(0.0)).collect();
            let all: f32 = slack.iter().sum();
            if all > 0.0 {
                let share = (over / all).min(1.0);
                for (w, s) in widths.iter_mut().zip(&slack) {
                    *w -= s * share;
                }
            }
        }
    }
    let total: f32 = widths.iter().sum();
    let spare = (room - total).max(0.0);
    // what is left over goes to the object, or to the last column that is not sized by hand
    let grows = shown.iter().position(|c| *c == Col::Path && hand(*c).is_none()).or_else(|| shown.iter().rposition(|c| hand(*c).is_none()));
    // the value is what is read: more than half of the room left over is its own
    let notes = shown.iter().position(|c| *c == Col::Detail && hand(*c).is_none()).filter(|k| Some(*k) != grows && grows.is_some());
    // (of what is left once the object has its least room, when the columns were made to fit)
    let object_first = if fit && grows.is_some_and(|k| shown[k] == Col::Path) { OBJECT_LEAST - width(Col::Path) } else { 0.0 };
    let for_notes = if notes.is_some() { ((spare - object_first).max(0.0) * 0.6).min(1200.0) } else { 0.0 };
    let mut x = 0.0;
    let mut edges = Vec::with_capacity(shown.len());
    for (k, w) in widths.iter().enumerate() {
        let w = w + if Some(k) == grows { spare - for_notes } else if Some(k) == notes { for_notes } else { 0.0 };
        edges.push((x, w));
        x += w;
    }
    gave_way.sort();
    Laid { cols: shown, edges, total: x, gave_way }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 10, top: 2, bottom: 6 })).show(ui, |ui| {
        let full = ui.available_width() - BAR;
        let laid = layout(&app.shown_columns(), full, &app.widths, app.fit);
        let (cols, edges, total_w) = (laid.cols, laid.edges, laid.total);
        app.gave_way = laid.gave_way;
        let over = (total_w - full).max(0.0);
        app.hscroll = app.hscroll.clamp(0.0, over);

        // the names of the columns, as the file has them
        let (head, _) = ui.allocate_exact_size(vec2(full + BAR, HEAD), Sense::hover());
        ui.painter().rect_filled(head, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, theme::PANEL);
        let head_clip = Rect::from_min_max(head.min, pos2(head.left() + full, head.bottom()));
        for (k, (c, (x, w))) in cols.iter().zip(&edges).enumerate() {
            let cell = Rect::from_min_size(pos2(head.left() + x - app.hscroll, head.top()), vec2(w - 6.0, HEAD)).intersect(head_clip);
            if cell.width() <= 0.0 {
                continue;
            }
            let p = ui.painter().with_clip_rect(cell);
            let is_time = *c == Col::Time;
            let right = matches!(c, Col::Size);
            let at = if right { pos2(cell.right() - 4.0, cell.center().y) } else { pos2(cell.left() + 10.0, cell.center().y) };
            let by_hand = app.widths.contains_key(c);
            let g = p.text(at, if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, head_name(*c), theme::strong(10.5), if is_time { theme::ACCENT } else { theme::DIM });
            let resp = ui.interact(cell, egui::Id::unique(("head", *c)), Sense::click());
            if is_time {
                // the one column the rows are ordered by: a click turns the order
                if cell.width() > 150.0 {
                    p.text(pos2(g.right() + 6.0, cell.center().y), Align2::LEFT_CENTER, if app.newest_first { "\u{25bc} newest first" } else { "\u{25b2} oldest first" }, theme::sans(10.0), theme::FAINT);
                } else {
                    p.text(pos2(g.right() + 6.0, cell.center().y), Align2::LEFT_CENTER, if app.newest_first { "\u{25bc}" } else { "\u{25b2}" }, theme::sans(10.0), theme::FAINT);
                }
                if resp.clone().on_hover_text("The rows are in time order. Click: the newest first, or the oldest first. Right click: move or hide the column").clicked() {
                    actions.push(Action::Order);
                }
            }
            // what can be done with a column: its place, its width, out of the table
            egui::Popup::context_menu(&resp).show(|ui| {
                ui.set_min_width(210.0);
                ui.colored_label(theme::DIM, c.name());
                ui.separator();
                if ui.add_enabled(k > 0, egui::Button::new("Move to the left")).clicked() {
                    actions.push(Action::MoveColumn(*c, -1));
                    ui.close();
                }
                if ui.add_enabled(k + 1 < cols.len(), egui::Button::new("Move to the right")).clicked() {
                    actions.push(Action::MoveColumn(*c, 1));
                    ui.close();
                }
                if ui.add_enabled(by_hand, egui::Button::new("The usual width")).on_hover_text("Takes the width dragged off: the column is sized with the others again").clicked() {
                    app.widths.remove(c);
                    ui.close();
                }
                if ui.add_enabled(cols.len() > 1, egui::Button::new("Take it out of the table")).on_hover_text("It stays in the detail of the row, and Columns brings it back").clicked() {
                    actions.push(Action::HideColumn(*c));
                    ui.close();
                }
            });
            // the right edge of a name is dragged to size its column
            let edge = Rect::from_min_max(pos2(head.left() + x + w - app.hscroll - 7.0, head.top()), pos2(head.left() + x + w - app.hscroll + 1.0, head.bottom())).intersect(head_clip);
            if edge.width() > 0.0 {
                let grip = ui.interact(edge, egui::Id::unique(("head_edge", *c)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if grip.dragged() {
                    let now = app.widths.get(c).copied().unwrap_or(*w);
                    app.widths.insert(*c, (now + grip.drag_delta().x).clamp(NARROWEST, WIDEST));
                }
                if grip.double_clicked() {
                    app.widths.remove(c);
                }
                if grip.hovered() || grip.dragged() || by_hand {
                    let x = edge.right() - 3.0;
                    ui.painter().with_clip_rect(head_clip).line_segment([pos2(x, head.top() + 6.0), pos2(x, head.bottom() - 6.0)], Stroke::new(1.0, if grip.dragged() { theme::ACCENT } else if grip.hovered() { theme::DIM } else { theme::LINE }));
                }
            }
        }
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, theme::LINE));

        // a bar to move sideways, when the columns chosen do not fit
        let bottom = if over > 0.0 { 10.0 } else { 0.0 };
        let (view, ground) = ui.allocate_exact_size(vec2(full + BAR, (ui.available_height() - bottom).max(ROW_H)), Sense::hover());
        #[cfg(test)]
        {
            app.table_rect = view;
        }
        let height = view.height();
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("table_height"), height));
        let total = app.shown_len();
        let mut scroll = app.scroll;
        if app.settled() {
            if let Some(place) = app.scroll_to.take().and_then(|row| app.place_of(row)) {
                // a row far from sight is gone to; one nearly in sight is brought in
                let near = (place as f64 - scroll.first as f64).abs() < (height / ROW_H) as f64 * 2.0;
                if near {
                    scroll.show(place, total, height)
                } else {
                    scroll.go(place, total, height)
                }
            }
        }
        if ground.contains_pointer() {
            let delta = ui.input(|i| i.smooth_scroll_delta);
            scroll.by(-delta.y, total, height);
            app.hscroll = (app.hscroll - delta.x).clamp(0.0, over);
        }
        // fewer rows than before: the table stays within them
        scroll.by(0.0, total, height);
        let track = Rect::from_min_max(pos2(view.right() - BAR + 3.0, view.top()), view.right_bottom());
        if let Some((top, len)) = scroll.handle(total, height) {
            let bar = ui.interact(track, egui::Id::unique("table_bar"), Sense::click_and_drag());
            let grab = egui::Id::unique("table_bar_grab");
            let held = bar.is_pointer_button_down_on();
            match ui.input(|i| i.pointer.interact_pos()).filter(|_| held) {
                Some(pos) => {
                    let y = pos.y - view.top();
                    // the handle is held where it was caught; a press beside it brings its middle there
                    let caught: f32 = ui.data(|d| d.get_temp(grab)).unwrap_or(if y >= top && y <= top + len { y - top } else { len * 0.5 });
                    ui.data_mut(|d| d.insert_temp(grab, caught));
                    scroll.drag(y - caught, total, height);
                }
                None => ui.data_mut(|d| d.remove::<f32>(grab)),
            }
            let (top, len) = scroll.handle(total, height).unwrap_or((top, len));
            let p = ui.painter();
            p.rect_filled(track, 3.0, theme::PANEL);
            let color = if held { theme::ACCENT } else if bar.hovered() { theme::DIM } else { theme::FAINT };
            p.rect_filled(Rect::from_min_size(pos2(track.left(), view.top() + top), vec2(track.width(), len)), 3.0, color);
        }
        app.scroll = scroll;

        let t = app.t.clone();
        let clip = Rect::from_min_max(view.min, pos2(view.left() + full, view.bottom()));
        let painter = ui.painter().with_clip_rect(clip);
        if total == 0 {
            empty(app, ui, clip);
        }
        let many = app.selected.len() > 1;
        let mut day_above: Option<i64> = None;
        for i in scroll.rows(total, height) {
            let row_ix = app.row_at(i);
            let r = &t.rows[row_ix as usize];
            let rect = Rect::from_min_size(pos2(view.left(), view.top() + (i - scroll.first) as f32 * ROW_H - scroll.off), vec2(full, ROW_H));
            // a row half under the top edge is clicked only where it is seen
            let resp = ui.interact(rect.intersect(clip), egui::Id::unique(("row", row_ix)), Sense::click());
            let p = &painter;
            let picked = app.selected.contains(&row_ix);
            let at_cursor = app.cursor == Some(row_ix);
            let hunt_word = t.hunt(r);
            let hunt = theme::hunt_color(hunt_word);
            if picked || at_cursor {
                p.rect_filled(rect, 0.0, if at_cursor { theme::ACCENT_DEEP } else { theme::mix(theme::ACCENT_DEEP, theme::INK, 0.35) });
                if at_cursor {
                    p.rect_filled(Rect::from_min_size(rect.left_top(), vec2(3.0, ROW_H)), 0.0, theme::ACCENT);
                }
            } else if let Some(c) = hunt {
                // what the hunt flagged is seen down the table before it is read
                p.rect_filled(rect, 0.0, tint(c, if resp.hovered() { 0.13 } else { 0.07 }));
                p.rect_filled(Rect::from_min_size(rect.left_top(), vec2(3.0, ROW_H)), 0.0, c);
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, theme::PANEL);
            }
            p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, tint(theme::LINE_SOFT, 0.7)));
            let mid = rect.center().y;
            let mark = t.mark(row_ix);
            let day = r.has_time().then(|| r.secs.div_euclid(86_400));
            let same_day = day.is_some() && day == day_above;
            day_above = day;
            let font = theme::mono(12.0);
            for (c, (x, w)) in cols.iter().zip(&edges) {
                let left = view.left() + x - app.hscroll + 10.0;
                let right = view.left() + x - app.hscroll + w - 6.0;
                if right < clip.left() || left > clip.right() {
                    continue;
                }
                let room = right - left;
                let said = |text: &str, color: egui::Color32, from: f32| cell_text(p, pos2(from, mid), right - from, text, font.clone(), color);
                match c {
                    Col::Time => {
                        if r.has_time() {
                            let text = table::fmt_time(r.secs, r.nanos, 3);
                            // the day is said once: a row of the same day as the one above says it faintly
                            let x = said(&text[..10], if same_day { theme::LINE } else { theme::DIM }, left);
                            let x = said(&text[11..19], theme::WOOL, x + 7.0);
                            // the thousandths give way when the columns are many
                            if room >= 166.0 {
                                said(&text[19..], theme::FAINT, x);
                            }
                        } else {
                            said("no time", theme::FAINT, left);
                        }
                    }
                    Col::Artifact => {
                        // `etc:` is in every row: said faintly, the area plainly, and what
                        // says how the row was obtained in its colour
                        let a = t.sym_text(r, Col::Artifact);
                        let (family, kind) = a.split_once(':').map_or(("", a), |(f, k)| (f, k));
                        let mut x = left;
                        if !family.is_empty() {
                            x = said(&a[..family.len() + 1], theme::FAINT, x);
                        }
                        for (k, part) in kind.split(':').enumerate() {
                            if k > 0 {
                                x = said(":", theme::FAINT, x);
                            }
                            x = said(part, match part { "deleted" => theme::SNOW, "vss" => theme::DUSK, _ => theme::DIM }, x);
                        }
                    }
                    Col::State => {
                        let st = t.sym_text(r, Col::State);
                        said(st, theme::state_color(st), left);
                    }
                    Col::ItemType => {
                        let a = t.sym_text(r, Col::ItemType);
                        said(a, theme::type_color(a), left);
                    }
                    Col::EventId => {
                        let id = t.sym_text(r, Col::EventId);
                        if id != "0" {
                            said(id, theme::DIM, left);
                        }
                    }
                    Col::Size => {
                        // an item with no size has 0 in the file, and it is not drawn
                        let n = r.size;
                        if n != 0 {
                            let g = p.layout_no_wrap(thousands(n), font.clone(), theme::DIM);
                            if g.size().x <= room {
                                p.galley(pos2(right - 4.0 - g.size().x, mid - g.size().y * 0.5), g, theme::DIM);
                            } else {
                                said(&table::human_size(n), theme::DIM, left);
                            }
                        }
                    }
                    Col::Path => {
                        // the folders faintly, the file itself plainly
                        let name = t.name(r);
                        let (dir, file) = table::path_split(name);
                        let (dir, file) = if name.is_empty() { ("", "(no file)") } else { (dir, file) };
                        let file_color = if mark.verdict.is_empty() { hunt.map_or(theme::WOOL, |c| theme::mix(c, theme::WOOL, 0.55)) } else { theme::mix(theme::verdict_color(&mark.verdict), theme::WOOL, 0.45) };
                        let file_w = p.layout_no_wrap(file.to_string(), font.clone(), file_color).size().x;
                        // the name is what is read: the folder gives way to it
                        let dir_room = (room - file_w.min(room * 0.7)).max(40.0);
                        let x = cell_text(p, pos2(left, mid), dir_room, dir, font.clone(), theme::FAINT);
                        said(file, file_color, x);
                    }
                    Col::Key => {
                        let v = t.value(r);
                        said(v, theme::mix(theme::ACCENT_LIGHT, theme::WOOL, 0.5), left);
                    }
                    Col::Detail => {
                        // the value plainly; the line number and the times of the file
                        // etcdump writes after it, faintly
                        let d = t.detail(r);
                        let (value, parts) = table::detail_parts(d);
                        let x = said(value, theme::mix(theme::WOOL, theme::DIM, 0.35), left);
                        if !parts.is_empty() && d.len() > value.len() {
                            said(&d[value.len()..], theme::FAINT, x);
                        }
                    }
                    Col::Hunt => {
                        if let Some(c) = hunt {
                            let g = p.layout_no_wrap(hunt_word.to_string(), theme::sans(11.0), c);
                            let plate = Rect::from_min_size(pos2(left - 2.0, mid - 9.0), vec2((g.size().x + 14.0).min(room + 2.0), 18.0));
                            p.rect_filled(plate, 9.0, tint(c, 0.16));
                            p.rect_stroke(plate, 9.0, Stroke::new(1.0, tint(c, 0.8)), egui::StrokeKind::Inside);
                            p.with_clip_rect(plate.intersect(clip)).galley(pos2(plate.left() + 7.0, mid - g.size().y * 0.5), g, c);
                        } else {
                            said(hunt_word, theme::FAINT, left);
                        }
                    }
                    Col::Score => {
                        if r.score != NO_SCORE {
                            // how rare the record is, as a length and as its number
                            let c = hunt.unwrap_or(theme::FAINT);
                            let bar = Rect::from_min_size(pos2(left, mid - 3.0), vec2((room - 30.0).max(8.0), 6.0));
                            p.rect_filled(bar, 3.0, theme::PANEL);
                            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * r.score as f32 / 100.0, 6.0)), 3.0, tint(c, 0.85));
                            p.text(pos2(right - 2.0, mid), Align2::RIGHT_CENTER, r.score.to_string(), font.clone(), c);
                        }
                    }
                    Col::Why => {
                        said(t.sym_text(r, Col::Why), theme::DIM, left);
                    }
                    Col::Verdict => {
                        if !mark.verdict.is_empty() {
                            let c = theme::verdict_color(&mark.verdict);
                            p.circle_filled(pos2(left + 3.0, mid), 3.5, c);
                            said(&mark.verdict, c, left + 11.0);
                        }
                    }
                    Col::Notes => {
                        said(&mark.notes, theme::mix(theme::WOOL, theme::DIM, 0.4), left);
                    }
                    other => {
                        said(t.sym_text(r, *other), theme::DIM, left);
                    }
                }
            }
            if resp.clicked() {
                let mods = ui.input(|i| i.modifiers);
                let how = if mods.shift {
                    Pick::Range
                } else if mods.command || mods.ctrl {
                    Pick::Toggle
                } else {
                    Pick::One
                };
                actions.push(Action::Cursor(row_ix, how));
            }
            if resp.double_clicked() {
                app.detail_open = true;
            }
            if resp.secondary_clicked() && !picked {
                actions.push(Action::Cursor(row_ix, Pick::One));
            }
            egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(320.0);
                let name = t.name(r);
                let (above, _) = table::path_split(name);
                let above = above.trim_end_matches('/');
                let (value, data) = (t.value(r), t.detail(r));
                ui.colored_label(theme::DIM, short(name, 60));
                ui.separator();
                if ui.button("Copy the path").clicked() {
                    actions.push(Action::Copy(name.to_string()));
                    ui.close();
                }
                if !value.is_empty() && ui.button("Copy the key").clicked() {
                    actions.push(Action::Copy(value.to_string()));
                    ui.close();
                }
                if !data.is_empty() && ui.button("Copy the value").on_hover_text("The value of the item, without the line number and the times of the file that follow it in the detail column").clicked() {
                    actions.push(Action::Copy(table::detail_parts(data).0.to_string()));
                    ui.close();
                }
                if ui.button("Copy the row (as in the CSV)").clicked() {
                    actions.push(Action::CopyRow(row_ix));
                    ui.close();
                }
                ui.separator();
                if let Some(v) = term_value(name).filter(|_| !name.is_empty()) {
                    if ui.button("Every row of this file").on_hover_text("The file on every computer and in every state that has it: as it is, in a snapshot, a deleted or previous version").clicked() {
                        actions.push(Action::Term(format!("path={v}")));
                        ui.close();
                    }
                    if let Some(rule) = table::rule_hits(t.sym_text(r, Col::Why)).next() {
                        if ui.button(format!("Every row of rule {}", short(rule.name, 34))).on_hover_text("rule=NAME: every item the strongest rule of this row fired on, on every computer").clicked() {
                            actions.push(Action::Term(format!("rule={}", rule.name)));
                            ui.close();
                        }
                    }
                }
                if let Some(v) = term_value(above).filter(|_| !above.is_empty()) {
                    if ui.button(format!("Everything under its folder: {}", short(above, 34))).clicked() {
                        actions.push(Action::Term(format!("path^{v}")));
                        ui.close();
                    }
                    if ui.button(format!("Leave out what is under: {}", short(above, 34))).clicked() {
                        actions.push(Action::Term(format!("-path^{v}")));
                        ui.close();
                    }
                }
                if let Some(tv) = term_value(value).filter(|_| !value.is_empty()) {
                    if ui.button(format!("Only this key: {}", short(value, 34))).on_hover_text("The same key in every file: where else it is set").clicked() {
                        actions.push(Action::Term(format!("key={tv}")));
                        ui.close();
                    }
                }
                for (col, what) in [(Col::Area, "area"), (Col::User, "user")] {
                    let v = t.sym_text(r, col);
                    if let Some(tv) = term_value(v).filter(|_| !v.is_empty()) {
                        if ui.button(format!("Only this {what}: {}", short(v, 30))).clicked() {
                            actions.push(Action::Term(format!("{}={tv}", col.name())));
                            ui.close();
                        }
                    }
                }
                if r.has_time() {
                    for (label, half) in [("A minute around this moment", 30), ("An hour around this moment", 1800), ("The day of this moment", -1)] {
                        if ui.button(label).clicked() {
                            let (from, to) = if half < 0 { (r.secs.div_euclid(86_400) * 86_400, r.secs.div_euclid(86_400) * 86_400 + 86_399) } else { (r.secs - half, r.secs + half) };
                            actions.push(Action::Range(Some(from), Some(to)));
                            actions.push(Action::ScrollTo(row_ix));
                            ui.close();
                        }
                    }
                }
                ui.separator();
                let rows = if many && picked { app.targets() } else { vec![row_ix] };
                let label = if rows.len() > 1 { format!("These {} rows in agentc00pr", rows.len()) } else { "This row in agentc00pr".to_string() };
                if ui.button(label).clicked() {
                    actions.push(Action::Agent(rows));
                    ui.close();
                }
                if ui.button(format!("Pick every row shown ({})", thousands(total as u64))).clicked() {
                    actions.push(Action::SelectAll);
                    ui.close();
                }
                ui.separator();
                for v in table::VERDICTS {
                    let label = if mark.verdict == v && !many { format!("Take the mark off ({})", v) } else if many && picked { format!("Mark the {} rows picked {}", app.selected.len(), v) } else { format!("Mark {}", v) };
                    if ui.button(label).clicked() {
                        actions.push(Action::Verdict(v));
                        ui.close();
                    }
                }
            });
        }

        if over > 0.0 {
            let (track, resp) = ui.allocate_exact_size(vec2(full, 8.0), Sense::click_and_drag());
            let len = (full * full / total_w).max(30.0);
            if let Some(pos) = resp.interact_pointer_pos() {
                app.hscroll = (((pos.x - track.left() - len * 0.5) / (full - len).max(1.0)).clamp(0.0, 1.0)) * over;
            }
            let x = track.left() + (full - len) * (app.hscroll / over);
            ui.painter().rect_filled(track, 3.0, theme::PANEL);
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, track.top()), vec2(len, 8.0)), 3.0, if resp.hovered() || resp.dragged() { theme::DIM } else { theme::FAINT });
        }
    });
}

/// With no row to show: why, and what brings them back.
fn empty(app: &App, ui: &egui::Ui, area: Rect) {
    let p = ui.painter().with_clip_rect(area);
    let at = pos2(area.left() + 18.0, area.top() + 26.0);
    if !app.settled() {
        p.text(at, Align2::LEFT_CENTER, "Narrowing the rows...", theme::sans(14.0), theme::DIM);
        return;
    }
    if app.t.rows.is_empty() {
        p.text(at, Align2::LEFT_CENTER, "This timeline has a header and no rows.", theme::strong(15.0), theme::WOOL);
        p.text(at + vec2(0.0, 24.0), Align2::LEFT_CENTER, "The roots it was written from gave no row: see roots.txt next to it, and what etcdump said when it wrote it.", theme::sans(13.0), theme::DIM);
        return;
    }
    p.text(at, Align2::LEFT_CENTER, "No row passes the filters.", theme::strong(15.0), theme::WOOL);
    let f = app.filter();
    let mut lines: Vec<String> = Vec::new();
    if f.from.is_some() || f.to.is_some() {
        lines.push(format!("time range: {} to {}", f.from.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_else(|| "the start".into()), f.to.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_else(|| "the end".into())));
    }
    for c in &f.clauses {
        lines.push(c.text());
    }
    if !f.events.is_empty() {
        lines.push(format!("{} row(s) named by agentc00pr", f.events.len()));
    }
    p.text(at + vec2(0.0, 24.0), Align2::LEFT_CENTER, format!("{} rows are in the timeline; these leave none:", thousands(app.t.rows.len() as u64)), theme::sans(13.0), theme::DIM);
    for (i, l) in lines.iter().take(12).enumerate() {
        p.text(at + vec2(14.0, 48.0 + i as f32 * 19.0), Align2::LEFT_CENTER, short(l, 110), theme::mono(12.0), theme::ACCENT);
    }
    p.text(at + vec2(0.0, 58.0 + lines.len().min(12) as f32 * 19.0), Align2::LEFT_CENTER, "\"Clear every filter\", above, brings every row back.", theme::sans(13.0), theme::FAINT);
    let _ = View::Timeline;
}
