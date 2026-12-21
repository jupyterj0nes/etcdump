//! The four summaries: the rows shown, summed by area of the configuration, by rule that
//! fired, by account and by file (or by the folders cut at a depth). Which area changed
//! last, which rule fired on how many machines, what one account was given and which file
//! holds the rows say more than the rows read one by one. Enter, or a double click, shows
//! the rows of a line in the timeline.
//!
//! A line owns no text: its area, rule, account, path and computer are read from the table
//! for the lines in sight, so a fleet of a million files lists as fast as one of ten.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use super::theme::{self, tint};
use super::{cell_text, Action, App, View, MOST_LISTED};
use crate::sheet::summary::{Group, GroupBy, Level, Order};
use crate::sheet::table::{self, thousands, Col};

const LINE_H: f32 = 30.0;
/// The room of the line under the list that says not every line is listed.
pub(crate) const NOTE_H: f32 = 26.0;

/// How tall the list is in the room left: all of it, less the room of the line that says
/// that not every line is listed when that is so. Never less than one line.
pub(crate) fn list_height(room: f32, capped: bool) -> f32 {
    (room - if capped { NOTE_H } else { 0.0 }).max(LINE_H)
}
const HEAD: f32 = 26.0;

/// What a view sums its rows by; `None` for the timeline.
pub fn by_of(view: View, level: Level) -> Option<GroupBy> {
    match view {
        View::Timeline => None,
        View::Areas => Some(GroupBy::Areas),
        View::Rules => Some(GroupBy::Rules),
        View::Users => Some(GroupBy::Users),
        View::Files => Some(GroupBy::Files(level)),
    }
}

/// The words of a summary: what a line is, and in the plural.
fn words(by: GroupBy) -> (&'static str, &'static str) {
    match by {
        GroupBy::Areas => ("area", "areas"),
        GroupBy::Rules => ("rule", "rules that fired"),
        GroupBy::Users => ("account", "accounts"),
        GroupBy::Files(Level::File) => ("file", "files"),
        GroupBy::Files(_) => ("folder, with what is under it", "folders at this depth"),
    }
}

/// The name an order has on its button, and what it puts first.
fn order_words(order: Order) -> (&'static str, &'static str) {
    match order {
        Order::Rows => ("rows", "The line with most rows first"),
        Order::Files => ("files", "The line with most different files first"),
        Order::Deleted => ("deleted", "The line with most rows read from deleted files and previous versions first"),
        Order::Flagged => ("flagged", "The line with most rows a rule flagged first"),
        Order::Last => ("last changed", "The line changed last first"),
        Order::First => ("first changed", "The line changed first first"),
    }
}

/// What an area holds, as `--list-areas` says it.
fn area_says(area: &str) -> &'static str {
    crate::discover::AREAS.iter().find(|(a, _)| *a == area).map_or("", |a| a.1)
}

/// The columns of numbers a summary has: the name over each, and how wide it is.
fn numbers(by: GroupBy) -> &'static [(&'static str, f32)] {
    match by {
        GroupBy::Areas => &[("rows", 74.0), ("files", 64.0), ("users", 60.0), ("deleted", 64.0), ("flagged", 64.0), ("signif.", 62.0)],
        GroupBy::Rules => &[("rows", 74.0), ("files", 64.0), ("hosts", 58.0), ("flagged", 64.0), ("habitual", 68.0), ("deleted", 64.0)],
        GroupBy::Users => &[("rows", 70.0), ("files", 58.0), ("keys", 52.0), ("sudo", 52.0), ("cron", 52.0), ("shell", 52.0), ("deleted", 62.0), ("flagged", 62.0)],
        GroupBy::Files(Level::File) => &[("rows", 74.0), ("deleted", 64.0), ("flagged", 64.0), ("signif.", 62.0)],
        GroupBy::Files(_) => &[("rows", 74.0), ("files", 64.0), ("deleted", 64.0), ("flagged", 64.0), ("signif.", 62.0)],
    }
}

/// The number of a line under one of the names of [`numbers`].
fn number(g: &Group, by: GroupBy, name: &str) -> u32 {
    match (name, by) {
        ("rows", _) => g.rows,
        ("files", _) => g.files,
        ("deleted", _) => g.deleted,
        ("flagged", _) => g.flagged,
        ("signif.", _) => g.significant,
        ("users", _) | ("hosts", _) | ("keys", _) => g.extra[0],
        ("habitual", _) | ("sudo", _) => g.extra[1],
        ("cron", _) => g.extra[2],
        ("shell", _) => g.extra[3],
        _ => 0,
    }
}

/// How many lines the list shows: all of them, [`MOST_LISTED`] at most.
pub fn listed(app: &App) -> usize {
    app.groups.len().min(MOST_LISTED)
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(by) = by_of(app.view, app.files_level) else { return };
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 14, top: 2, bottom: 6 })).show(ui, |ui| {
        let groups = app.groups.clone();
        let t = app.t.clone();
        let (one, plural) = words(by);
        let ready = app.settled() && app.groups_by == Some(by);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let said = if !ready { format!("counting the {plural}...") } else { format!("{} {} in the {} rows shown", thousands(groups.len() as u64), plural, thousands(app.shown_len() as u64)) };
            ui.label(egui::RichText::new(said).font(theme::strong(14.0)).color(theme::WOOL));
            if let GroupBy::Files(level) = by {
                ui.add_space(10.0);
                ui.label(egui::RichText::new("by").color(theme::FAINT));
                for (l, label, tip) in [
                    (Level::File, "file", "Every file by itself: etc/passwd, etc/cron.d/sysstat (--files-depth file)"),
                    (Level::Depth(1), "1", "The first component from the root: etc, home, root, var. Each line is that folder with everything under it (--files-depth 1)"),
                    (Level::Depth(2), "2", "Two components: etc/systemd, etc/ssh, home/alice (--files-depth 2)"),
                    (Level::Depth(3), "3", "Three components: etc/systemd/system, home/alice/.ssh (--files-depth 3)"),
                    (Level::Depth(4), "4", "Four components: etc/systemd/system/multi-user.target.wants (--files-depth 4)"),
                ] {
                    if ui.add(super::toggle(label, level == l, theme::ACCENT)).on_hover_text(tip).clicked() {
                        actions.push(Action::Level(l));
                    }
                }
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("most").color(theme::FAINT));
            for order in Order::ALL {
                // a line of the files is one file
                if by == GroupBy::Files(Level::File) && order == Order::Files {
                    continue;
                }
                let (label, tip) = order_words(order);
                if ui.add(super::toggle(label, app.group_order == order, theme::ACCENT)).on_hover_text(tip).clicked() {
                    actions.push(Action::GroupOrder(order));
                }
            }
        });
        ui.add_space(4.0);
        if groups.is_empty() || !ready {
            if ready {
                ui.add_space(14.0);
                let rows = app.shown_len() > 0;
                let none = if app.t.rows.is_empty() {
                    "This timeline has no rows.".to_string()
                } else if by == GroupBy::Rules && rows {
                    "No rule fired on the rows shown.".to_string()
                } else if by == GroupBy::Users && rows {
                    "None of the rows shown concerns an account.".to_string()
                } else {
                    format!("No row passes the filters, so there is no {one} to count.")
                };
                ui.label(egui::RichText::new(none).font(theme::strong(15.0)).color(theme::WOOL));
                if by == GroupBy::Rules && rows {
                    ui.label(egui::RichText::new("A rule that fired is named in the hunt_why column of its row. etcdump runs its rules on every timeline it writes unless it is run with --no-rules; --list-rules prints them.").color(theme::DIM));
                } else if by == GroupBy::Users && rows {
                    ui.label(egui::RichText::new("The user column is filled for what belongs to an account or names one: its line of passwd, its authorized_keys, its crontab, its shell files, a sudo rule about it.").color(theme::DIM));
                } else if !app.t.rows.is_empty() {
                    ui.label(egui::RichText::new("\"Clear every filter\", above, brings every row back.").color(theme::DIM));
                }
            }
            return;
        }
        let shown = listed(app);
        let full = ui.available_width();
        // the columns: the name takes what the numbers leave
        let nums = numbers(by);
        let time_w = 132.0;
        let bar_w = if nums.len() > 6 { 96.0 } else { 118.0 };
        let fixed: f32 = bar_w + nums.iter().map(|n| n.1).sum::<f32>() + 2.0 * time_w + 12.0;
        let name_w = (full - fixed).max(200.0);
        // a rule is counted over every computer: its line names none
        let computers = by != GroupBy::Rules && app.t.facet(Col::Computer).len() > 1;
        // what comes before the name on a line, and how wide
        let host_w = if computers { 96.0 } else { 0.0 };
        let lead: &[(&str, f32)] = match by {
            GroupBy::Rules => &[("severity", 68.0), ("technique", 86.0)],
            GroupBy::Files(_) => &[("area", 92.0)],
            _ => &[],
        };
        let name_head = match by {
            GroupBy::Areas => "area",
            GroupBy::Rules => "rule",
            GroupBy::Users => "user",
            GroupBy::Files(_) => "path",
        };
        let (head, _) = ui.allocate_exact_size(vec2(full, HEAD), Sense::hover());
        {
            let p = ui.painter().with_clip_rect(head);
            p.rect_filled(head, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, theme::PANEL);
            let mid = head.center().y;
            let f = theme::strong(10.5);
            let mut x = head.left() + 12.0;
            if computers {
                p.text(pos2(x, mid), Align2::LEFT_CENTER, "computer", f.clone(), theme::DIM);
                x += host_w;
            }
            for (name, w) in lead {
                p.text(pos2(x, mid), Align2::LEFT_CENTER, *name, f.clone(), theme::DIM);
                x += w;
            }
            p.text(pos2(x, mid), Align2::LEFT_CENTER, name_head, f.clone(), theme::ACCENT);
            p.text(pos2(head.left() + name_w + 8.0, mid), Align2::LEFT_CENTER, "share of the rows", f.clone(), theme::DIM);
            let mut x = head.left() + name_w + bar_w;
            for (name, w) in nums {
                x += w;
                p.text(pos2(x - 8.0, mid), Align2::RIGHT_CENTER, *name, f.clone(), theme::DIM);
            }
            p.text(pos2(x + 12.0, mid), Align2::LEFT_CENTER, "first changed", f.clone(), theme::DIM);
            p.text(pos2(x + 12.0 + time_w, mid), Align2::LEFT_CENTER, "last changed", f, theme::DIM);
        }
        let most = app.groups_most.max(1) as f32;
        // (no room between lines, said before the list is laid out: which lines are in sight is
        // worked out from the height of a line plus that room)
        ui.spacing_mut().item_spacing.y = 0.0;
        // (when not every line is listed, the line that says so has its room under the list)
        let tall = list_height(ui.available_height(), groups.len() > shown);
        egui::ScrollArea::vertical().id_salt("groups").auto_shrink([false, false]).max_height(tall).show_rows(ui, LINE_H, shown, |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in range {
                let g = &groups[i];
                // the texts of the line, read from the table now: only for the lines in sight
                let l = g.line(&t, by);
                let (rect, resp) = ui.allocate_exact_size(vec2(full, LINE_H), Sense::click());
                let p = ui.painter().with_clip_rect(rect);
                let on = app.group_picked == Some(i);
                if on {
                    p.rect_filled(rect, 0.0, theme::ACCENT_DEEP);
                    p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, LINE_H)), 0.0, theme::ACCENT);
                } else if resp.hovered() {
                    p.rect_filled(rect, 0.0, theme::PANEL);
                }
                p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, tint(theme::LINE_SOFT, 0.7)));
                let mid = rect.center().y;
                let mut x = rect.left() + 12.0;
                if computers {
                    cell_text(&p, pos2(x, mid), host_w - 8.0, l.computer, theme::sans(11.5), theme::DIM);
                    x += host_w;
                }
                let strong_color = if g.significant > 0 { theme::mix(theme::HEATHER, theme::WOOL, 0.6) } else if g.flagged > 0 { theme::mix(theme::BROOM, theme::WOOL, 0.7) } else { theme::WOOL };
                let end = rect.left() + name_w;
                let label: String = match by {
                    GroupBy::Areas => {
                        // the area, and after it what it holds, faintly
                        let name = if l.area.is_empty() { "(no area)" } else { l.area };
                        let at = cell_text(&p, pos2(x, mid), (end - x).min(110.0), name, theme::strong(12.5), theme::ACCENT);
                        let at = at.max(x + 96.0);
                        if end - at > 60.0 {
                            cell_text(&p, pos2(at, mid), end - at, area_says(l.area), theme::sans(11.5), theme::FAINT);
                        }
                        format!("{name}: {}", area_says(l.area))
                    }
                    GroupBy::Rules => {
                        let c = theme::severity_color(l.severity);
                        cell_text(&p, pos2(x, mid), lead[0].1 - 8.0, l.severity, theme::strong(11.5), c);
                        x += lead[0].1;
                        cell_text(&p, pos2(x, mid), lead[1].1 - 8.0, l.technique, theme::mono(11.0), theme::DIM);
                        x += lead[1].1;
                        // the name of the rule, and after it what it means, faintly
                        let name_room = (end - x).min(p.layout_no_wrap(l.rule.to_string(), theme::mono(12.0), c).size().x + 2.0);
                        let at = cell_text(&p, pos2(x, mid), name_room, l.rule, theme::mono(12.0), theme::mix(c, theme::WOOL, 0.45));
                        if end - at > 70.0 {
                            cell_text(&p, pos2(at + 10.0, mid), end - at - 10.0, l.why, theme::sans(11.5), theme::FAINT);
                        }
                        format!("{} ({}): {}{}", l.rule, l.severity, l.why, if l.technique.is_empty() { String::new() } else { format!(" [{}]", l.technique) })
                    }
                    GroupBy::Users => {
                        cell_text(&p, pos2(x, mid), end - x, l.user, theme::strong(12.5), strong_color);
                        l.user.to_string()
                    }
                    GroupBy::Files(_) => {
                        // the area of its rows; a folder with rows of several areas names none
                        cell_text(&p, pos2(x, mid), lead[0].1 - 8.0, if g.extra[1] != 0 { "several" } else { l.area }, theme::strong(11.5), if g.extra[1] != 0 { theme::FAINT } else { theme::ACCENT });
                        x += lead[0].1;
                        let room = end - x;
                        if l.path.is_empty() {
                            cell_text(&p, pos2(x, mid), room, "(no file)", theme::mono(12.0), theme::DIM);
                            "(no file)".to_string()
                        } else {
                            // the folders faintly, the file itself plainly: it is what is read
                            let (above, leaf) = table::path_split(l.path);
                            let leaf_w = p.layout_no_wrap(leaf.to_string(), theme::mono(12.0), strong_color).size().x;
                            let above_room = (room - leaf_w.min(room * 0.7)).max(40.0);
                            let at = cell_text(&p, pos2(x, mid), above_room, above, theme::mono(12.0), theme::FAINT);
                            cell_text(&p, pos2(at, mid), end - at, leaf, theme::mono(12.0), strong_color);
                            l.path.to_string()
                        }
                    }
                };
                // its share of the rows; the part read from deleted files in its colour
                let bar = Rect::from_min_size(pos2(rect.left() + name_w + 8.0, mid - 4.0), vec2(bar_w - 16.0, 8.0));
                p.rect_filled(bar, 2.0, theme::PANEL);
                let len = (bar.width() * (g.rows as f32 / most).sqrt()).max(2.0);
                p.rect_filled(Rect::from_min_size(bar.min, vec2(len, 8.0)), 2.0, tint(theme::ACCENT, 0.85));
                if g.deleted > 0 {
                    let w = (len * g.deleted as f32 / g.rows.max(1) as f32).max(2.0).min(len);
                    p.rect_filled(Rect::from_min_size(pos2(bar.left() + len - w, bar.top()), vec2(w, 8.0)), 2.0, theme::SNOW);
                }
                let mut x = rect.left() + name_w + bar_w;
                for (name, w) in nums {
                    x += w;
                    let v = number(g, by, name);
                    let c = match *name {
                        "rows" => theme::WOOL,
                        _ if v == 0 => theme::LINE,
                        "deleted" => theme::SNOW,
                        "signif." => theme::HEATHER,
                        "flagged" => theme::mix(theme::BROOM, theme::HEATHER, 0.35),
                        _ => theme::DIM,
                    };
                    p.text(pos2(x - 8.0, mid), Align2::RIGHT_CENTER, thousands(v as u64), theme::mono(12.0), c);
                }
                if g.first != table::NO_TIME {
                    p.text(pos2(x + 12.0, mid), Align2::LEFT_CENTER, table::fmt_time(g.first, 0, 0), theme::mono(11.0), theme::FAINT);
                    p.text(pos2(x + 12.0 + time_w, mid), Align2::LEFT_CENTER, table::fmt_time(g.last, 0, 0), theme::mono(11.0), if g.last != g.first { theme::DIM } else { theme::FAINT });
                } else {
                    p.text(pos2(x + 12.0, mid), Align2::LEFT_CENTER, "no time", theme::mono(11.0), theme::LINE);
                }
                if resp.clicked() {
                    app.group_picked = Some(i);
                }
                if resp.double_clicked() {
                    actions.push(Action::GroupPick(i));
                }
                if resp.hovered() {
                    resp.on_hover_text(format!("{}\n{} rows of {} file(s), {} flagged by a rule, {} read from deleted files\nDouble click, or Enter: its rows in the timeline", label, thousands(g.rows as u64), thousands(g.files as u64), thousands(g.flagged as u64), thousands(g.deleted as u64)));
                }
            }
        });
        if groups.len() > shown {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("The first {} of {} are listed. A filter narrows them; {} writes them all.", thousands(shown as u64), thousands(groups.len() as u64), by.option())).color(theme::FAINT));
        }
    });
}
