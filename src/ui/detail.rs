//! The detail of the row picked: every one of its 19 columns, said in full, and the
//! analyst's verdict and note on it. It stays on its row when the filters change, until
//! another row is picked. With several rows picked, the verdict and the note go on all.

use egui::{vec2, Sense, Stroke};

use super::theme::{self, tint};
use super::{caption, Action, App};
use crate::sheet::summary::term_value;
use crate::sheet::table::{self, thousands, Col, NOTE_MAX, NO_SCORE};

/// The room of the name of a field, wide enough for `file_modified` and `source_file`.
const NAME_W: f32 = 84.0;

/// What a state says of how the row was obtained.
fn state_words(state: &str) -> &'static str {
    match state {
        "live" => "Read from the file as it is.",
        "vss" => "Read from a snapshot of the volume: what the file held when the snapshot was taken.",
        "deleted" => "Read from a deleted file, or from a previous version of the file that the file system still describes: what the configuration held before it was removed or rewritten.",
        _ => "",
    }
}

/// The name of a field, at the left of its room, cut with dots when longer than it.
fn name_cell(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(NAME_W, 16.0), Sense::hover());
    super::cell_text(&ui.painter().with_clip_rect(rect), egui::pos2(rect.left(), rect.center().y), NAME_W, name, theme::sans(11.0), theme::FAINT);
    resp
}

fn field(ui: &mut egui::Ui, name: &str, value: &str, actions: &mut Vec<Action>) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        name_cell(ui, name);
        let resp = ui.add(egui::Label::new(egui::RichText::new(value).font(theme::mono(12.0)).color(theme::WOOL)).wrap().sense(Sense::click()));
        if resp.on_hover_text("Click to copy").clicked() {
            actions.push(Action::Copy(value.to_string()));
        }
    });
}

fn verdict_buttons(app: &App, ui: &mut egui::Ui, current: Option<&str>, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (k, v) in table::VERDICTS.iter().enumerate() {
            let on = current == Some(*v);
            let c = theme::verdict_color(v);
            let text = egui::RichText::new(format!("{}  {}", k + 1, v)).font(theme::strong(12.5)).color(if on { theme::INK_DEEP } else { c });
            let b = egui::Button::new(text).fill(if on { c } else { tint(c, 0.10) }).stroke(Stroke::new(1.0, tint(c, 0.75))).min_size(vec2(0.0, 28.0));
            if ui.add(b).on_hover_text(format!("{} (key {}). The same again takes it off", v, k + 1)).clicked() {
                actions.push(Action::Verdict(v));
            }
        }
        let _ = app;
    });
}

/// The narrowest the detail is made.
pub const LEAST: f32 = 300.0;

/// The widest the detail is made in a window `window` wide: the table keeps the rest.
pub fn most_in(window: f32) -> f32 {
    (window * 0.6).max(LEAST)
}

/// The width of the detail in a room `room` wide: the one given by hand, within what the
/// window allows, or 28 % of the room (330 to 520 points).
pub fn width_in(room: f32, by_hand: Option<f32>) -> f32 {
    match by_hand {
        Some(w) => w.clamp(LEAST, most_in(room)),
        None => (room * 0.28).clamp(330.0, 520.0),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(row) = app.cursor.filter(|c| (*c as usize) < app.t.rows.len()) else { return };
    let t = app.t.clone();
    let r = t.rows[row as usize];
    let width = width_in(ui.available_width(), app.detail_width);
    egui::Panel::right("detail").exact_size(width).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 0, right: 14, top: 2, bottom: 6 })).show(ui, |ui| {
        // the left edge is dragged to size the panel; a double click gives it its usual width
        let whole = ui.max_rect();
        let edge = egui::Rect::from_min_max(egui::pos2(whole.left() - 8.0, whole.top()), egui::pos2(whole.left() + 2.0, whole.bottom()));
        let grip = ui.interact(edge, egui::Id::unique("detail_edge"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if grip.dragged() {
            app.detail_width = Some((width - grip.drag_delta().x).clamp(LEAST, most_in(whole.right() + 14.0)));
        }
        if grip.double_clicked() {
            app.detail_width = None;
        }
        if grip.hovered() || grip.dragged() {
            ui.painter().line_segment([egui::pos2(whole.left() - 3.0, whole.top() + 8.0), egui::pos2(whole.left() - 3.0, whole.bottom() - 8.0)], Stroke::new(1.0, if grip.dragged() { theme::ACCENT } else { theme::DIM }));
        }
        egui::Frame::new().fill(theme::PANEL).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.set_width(ui.available_width());
            let many = app.selected.len() > 1;
            ui.horizontal(|ui| {
                ui.label(caption(if many { "THE ROWS PICKED" } else { "THE ROW PICKED" }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("\u{d7}").font(theme::strong(15.0)).color(theme::DIM)).frame(false)).on_hover_text("Close the detail (Enter opens it again)").clicked() {
                        app.detail_open = false;
                    }
                    if app.place_of(row).is_none() {
                        ui.label(egui::RichText::new("not among the rows shown").font(theme::sans(11.0)).color(theme::BROOM)).on_hover_text("The filters leave this row out. It stays here until another is picked");
                    }
                });
            });
            egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]).show(ui, |ui| {
                // ---- the marks: first, where they are reached without moving
                if many {
                    let n = app.selected.len();
                    ui.label(egui::RichText::new(format!("{} rows picked", thousands(n as u64))).font(theme::strong(15.0)).color(theme::WOOL));
                    ui.label(egui::RichText::new("A verdict, or the note below, goes on every one of them.").color(theme::DIM));
                    ui.add_space(4.0);
                    let first = app.selected.iter().next().map(|&s| t.mark(s).verdict);
                    let all_same = first.clone().filter(|v| !v.is_empty() && app.selected.iter().take(2000).all(|&s| t.mark(s).verdict == *v));
                    verdict_buttons(app, ui, all_same.as_deref(), actions);
                    ui.add_space(6.0);
                    ui.label(caption("A NOTE FOR ALL OF THEM"));
                    let edit = ui.add(egui::TextEdit::multiline(&mut app.note_many).id(egui::Id::unique("note_many")).desired_rows(2).desired_width(f32::INFINITY).char_limit(NOTE_MAX).hint_text("Typed here, written on every row picked with the button"));
                    let _ = edit;
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!app.note_many.trim().is_empty(), egui::Button::new(format!("Write it on the {} rows", thousands(n as u64)))).on_hover_text("Puts this note in the place of the one each row has").clicked() {
                            app.note_all();
                        }
                        if ui.button("Take their notes off").clicked() {
                            app.note_many.clear();
                            app.note_all();
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(egui::RichText::new("The row last picked:").color(theme::FAINT));
                } else {
                    let mark = t.mark(row);
                    verdict_buttons(app, ui, Some(mark.verdict.as_str()).filter(|v| !v.is_empty()), actions);
                    ui.add_space(6.0);
                    ui.label(caption("NOTE"));
                    let edit = ui.add(egui::TextEdit::multiline(&mut app.note).id(egui::Id::unique("note_one")).desired_rows(2).desired_width(f32::INFINITY).char_limit(NOTE_MAX).hint_text("What you know of this row. Written into the CSV when you leave the box"));
                    if edit.lost_focus() {
                        app.commit_note();
                    }
                    ui.add_space(8.0);
                    ui.separator();
                }

                // ---- the file: its own name apart, the folders above it under it
                let name = t.name(&r);
                let (above, leaf) = table::path_split(name);
                let (area, user) = (t.sym_text(&r, Col::Area), t.sym_text(&r, Col::User));
                let (key, item_type, detail) = (t.value(&r), t.sym_text(&r, Col::ItemType), t.detail(&r));
                let (value, parts) = table::detail_parts(detail);
                let state = t.sym_text(&r, Col::State);
                let time_source = t.sym_text(&r, Col::TimeSource);
                ui.add_space(4.0);
                let title = ui.add(egui::Label::new(egui::RichText::new(if name.is_empty() { "(no file)" } else { leaf }).font(theme::strong(16.0)).color(theme::WOOL)).wrap().sense(Sense::click()));
                if title.on_hover_text("Click to copy the whole path").clicked() {
                    actions.push(Action::Copy(name.to_string()));
                }
                if !above.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(above).font(theme::mono(11.5)).color(theme::DIM)).wrap());
                }
                ui.add_space(2.0);
                // which area, whose, and how the row was obtained: the row in one line
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if !area.is_empty() {
                        ui.label(egui::RichText::new(area).font(theme::strong(13.0)).color(theme::ACCENT));
                    }
                    if !user.is_empty() {
                        ui.label(egui::RichText::new("of").color(theme::FAINT));
                        ui.label(egui::RichText::new(user).font(theme::strong(13.0)).color(theme::WOOL));
                    }
                    if state != "live" && !state.is_empty() {
                        ui.label(egui::RichText::new("\u{b7}").color(theme::FAINT));
                        ui.label(egui::RichText::new(state).font(theme::strong(13.0)).color(theme::state_color(state)));
                    }
                });
                ui.add_space(6.0);

                // ---- the item: its key, its type, and its value whole
                ui.label(caption("THE ITEM"));
                if !key.is_empty() {
                    let v = ui.add(egui::Label::new(egui::RichText::new(key).font(theme::strong(14.0)).color(theme::ACCENT_LIGHT)).wrap().sense(Sense::click()));
                    if v.on_hover_text("The key of the item: the account, the directive, the name of the job. Click to copy").clicked() {
                        actions.push(Action::Copy(key.to_string()));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if !item_type.is_empty() {
                        ui.label(egui::RichText::new(item_type).font(theme::mono(12.0)).color(theme::type_color(item_type)));
                    }
                    if let Some((_, line)) = parts.iter().find(|(n, _)| *n == "line") {
                        ui.label(egui::RichText::new(format!("line {line} of the file")).font(theme::sans(11.5)).color(theme::FAINT));
                    }
                    if r.size != 0 {
                        ui.label(egui::RichText::new(format!("size {}{}", thousands(r.size), if r.size >= 1024 { format!(" ({})", table::human_size(r.size)) } else { String::new() })).font(theme::sans(11.5)).color(theme::FAINT));
                    }
                });
                ui.add_space(4.0);
                // the value whole, wrapped at the width of the panel: a click copies it
                if value.is_empty() {
                    ui.label(egui::RichText::new("(no value)").font(theme::mono(12.0)).color(theme::FAINT));
                } else {
                    egui::Frame::new().fill(theme::INK_DEEP).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // a megabyte of text is not laid out whole: what is shown says it is cut
                        let cut = super::data_shown(value);
                        let resp = ui.add(egui::Label::new(egui::RichText::new(cut).font(theme::mono(12.0)).color(theme::WOOL)).wrap_mode(egui::TextWrapMode::Wrap).sense(Sense::click()));
                        if resp.on_hover_text("Click to copy the value whole").clicked() {
                            actions.push(Action::Copy(value.to_string()));
                        }
                    });
                    if cut_len(value) < value.len() {
                        ui.label(egui::RichText::new(format!("The first {} of {} characters are shown; a click copies them all.", thousands(super::DATA_SHOWN as u64), thousands(value.chars().count() as u64))).font(theme::sans(11.0)).color(theme::FAINT));
                    }
                }
                ui.add_space(6.0);

                // ---- what the rules said of it: each rule on its own lines
                let hunt = t.hunt(&r);
                let why = t.sym_text(&r, Col::Why);
                if !hunt.is_empty() || !why.is_empty() {
                    ui.label(caption("THE RULES"));
                    ui.horizontal(|ui| {
                        let c = theme::hunt_color(hunt).unwrap_or(theme::DIM);
                        ui.label(egui::RichText::new(if hunt.is_empty() { "not judged" } else { hunt }).font(theme::strong(13.0)).color(c));
                        if r.score != NO_SCORE {
                            ui.label(egui::RichText::new(format!("score {} of 100", r.score)).font(theme::mono(12.0)).color(c));
                        }
                    });
                    let said = match hunt {
                        "significant" => "A rule of high severity fired, and the item is not one the clean reference has.",
                        "candidate" => "A rule of medium or low severity fired, and the item is not one the clean reference has: worth a look, not a statement.",
                        "habitual" => "A rule fired, and the clean reference has this very item: what a stock system ships with.",
                        _ => "",
                    };
                    if !said.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(said).font(theme::sans(11.5)).color(theme::DIM)).wrap());
                    }
                    let mut any = false;
                    for h in table::rule_hits(why) {
                        any = true;
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let c = theme::severity_color(h.severity);
                            let name = ui.add(egui::Label::new(egui::RichText::new(h.name).font(theme::mono(12.0)).color(theme::mix(c, theme::WOOL, 0.4))).sense(Sense::click()));
                            if name.on_hover_text("Click: every row this rule fired on (rule=NAME)").clicked() {
                                actions.push(Action::Only(format!("rule={}", h.name)));
                                actions.push(Action::ScrollTo(row));
                            }
                            ui.label(egui::RichText::new(h.severity).font(theme::strong(11.5)).color(c));
                            if !h.technique.is_empty() {
                                ui.label(egui::RichText::new(h.technique).font(theme::mono(11.0)).color(theme::DIM)).on_hover_text("The MITRE ATT&CK technique the rule names");
                            }
                        });
                        ui.add(egui::Label::new(egui::RichText::new(h.why).font(theme::sans(12.0)).color(theme::WOOL)).wrap());
                        if !h.note.is_empty() {
                            ui.add(egui::Label::new(egui::RichText::new(h.note).font(theme::sans(11.0)).color(theme::FAINT)).wrap());
                        }
                    }
                    if !any && !why.is_empty() {
                        // not written the way etcdump writes it: said as it is
                        ui.add(egui::Label::new(egui::RichText::new(why).font(theme::mono(11.5)).color(theme::WOOL)).wrap());
                    }
                    ui.add_space(6.0);
                }

                // ---- the moment
                ui.label(caption("WHEN"));
                if r.has_time() {
                    field(ui, "timestamp", &table::fmt_time_full(r.secs, r.nanos), actions);
                    field(ui, "time_source", time_source, actions);
                    let says = match time_source {
                        "modified" => "The time is when the file was last modified: a configuration file keeps no time for each of its lines, so every item of the file carries it.",
                        "" => "",
                        _ => "The time is the item's own, not the file's: time_source names the field it was read from.",
                    };
                    if !says.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(says).font(theme::sans(11.0)).color(theme::FAINT)).wrap());
                    }
                } else {
                    ui.add(egui::Label::new(egui::RichText::new("This row has no time: the evidence gave none for its file, and the row is outside any time range.").font(theme::sans(11.5)).color(theme::BROOM)).wrap());
                }
                // the other times of the file, which etcdump writes after the value
                for (n, v) in parts.iter().filter(|(n, _)| *n != "line") {
                    field(ui, n, v, actions);
                }
                ui.add_space(6.0);

                // ---- where: the machine, the area, the file whole
                ui.label(caption("WHERE"));
                field(ui, "computer", t.sym_text(&r, Col::Computer), actions);
                field(ui, "user", user, actions);
                field(ui, "area", area, actions);
                field(ui, "path", name, actions);
                field(ui, "key", key, actions);
                field(ui, "item_type", item_type, actions);
                field(ui, "artifact", t.sym_text(&r, Col::Artifact), actions);
                field(ui, "state", state, actions);
                if !state_words(state).is_empty() && state != "live" {
                    ui.add(egui::Label::new(egui::RichText::new(state_words(state)).font(theme::sans(11.5)).color(theme::state_color(state))).wrap());
                }
                let event_id = t.sym_text(&r, Col::EventId);
                if event_id != "0" {
                    field(ui, "event_id", event_id, actions);
                }
                ui.add_space(6.0);

                // ---- where the row comes from
                ui.label(caption("THE EVIDENCE"));
                field(ui, "source_file", t.sym_text(&r, Col::SourceFile), actions);
                field(ui, "timeline", &format!("{}, record {}", t.files[r.file as usize].path.display(), thousands(r.record as u64)), actions);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(v) = term_value(name).filter(|_| !name.is_empty()) {
                        if ui.button("Every row of this file").on_hover_text("The file on every computer and in every state that has it: as it is, in a snapshot, a deleted or previous version").clicked() {
                            actions.push(Action::Only(format!("path={v}")));
                            actions.push(Action::ScrollTo(row));
                        }
                    }
                    if let Some(v) = term_value(above.trim_end_matches('/')).filter(|_| !above.is_empty()) {
                        if ui.button("Its folder and what is under it").on_hover_text("path^FOLDER: every file under the folder of this one").clicked() {
                            actions.push(Action::Only(format!("path^{v}")));
                            actions.push(Action::ScrollTo(row));
                        }
                    }
                    if let Some(v) = term_value(key).filter(|_| !key.is_empty()) {
                        if ui.button("This key everywhere").on_hover_text("Every row with this key, in any file of any computer").clicked() {
                            actions.push(Action::Only(format!("key={v}")));
                            actions.push(Action::ScrollTo(row));
                        }
                    }
                    if r.has_time() && ui.button("A minute around").on_hover_text("The time range becomes the 30 seconds before and after this row").clicked() {
                        actions.push(Action::Range(Some(r.secs - 30), Some(r.secs + 30)));
                        actions.push(Action::ScrollTo(row));
                    }
                    if ui.button("Copy the row").on_hover_text("The row as the CSV has it").clicked() {
                        actions.push(Action::CopyRow(row));
                    }
                    if app.place_of(row).is_some() && ui.button("Show it in the table").clicked() {
                        actions.push(Action::ScrollTo(row));
                    }
                });
            });
        });
    });
}

/// How many bytes of a data are shown in the detail.
fn cut_len(data: &str) -> usize {
    super::data_shown(data).len()
}
