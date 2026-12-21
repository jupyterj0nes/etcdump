//! The look of the window: the family's night, in an aubergine of etcdump's own, with
//! an orchid for what the window answers with. The hunt keeps the two flowers
//! every window of the family uses: heather for what is significant, broom for a candidate.

use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Visuals};

/// The night: a charcoal with a little aubergine in it.
pub const INK: Color32 = Color32::from_rgb(22, 18, 25);
pub const INK_DEEP: Color32 = Color32::from_rgb(13, 10, 16);
pub const PANEL: Color32 = Color32::from_rgb(31, 26, 36);
pub const CARD: Color32 = Color32::from_rgb(44, 36, 50);
pub const LINE: Color32 = Color32::from_rgb(88, 74, 98);
pub const LINE_SOFT: Color32 = Color32::from_rgb(58, 48, 66);
/// What is read.
pub const WOOL: Color32 = Color32::from_rgb(246, 242, 248);
pub const DIM: Color32 = Color32::from_rgb(200, 190, 206);
pub const FAINT: Color32 = Color32::from_rgb(144, 132, 152);
/// etcdump's own colour: an orchid.
pub const ACCENT: Color32 = Color32::from_rgb(226, 116, 240);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(72, 32, 88);
/// The lighter end of the orchid, in its mark and in the key of an item.
pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(242, 206, 255);
/// Heather: significant.
pub const HEATHER: Color32 = Color32::from_rgb(240, 107, 168);
/// Broom: candidate.
pub const BROOM: Color32 = Color32::from_rgb(242, 194, 48);
/// Snow: what is no longer there (a deleted file, a previous version).
pub const SNOW: Color32 = Color32::from_rgb(127, 216, 245);
/// What went well.
pub const MOSS: Color32 = Color32::from_rgb(72, 208, 130);
/// The last light on the horizon: a warning; what was written.
pub const EMBER: Color32 = Color32::from_rgb(242, 166, 90);
/// A snapshot: the past of the volume.
pub const DUSK: Color32 = Color32::from_rgb(132, 170, 255);

/// The colour of a hunt state; `None` for a row nothing flagged.
pub fn hunt_color(hunt: &str) -> Option<Color32> {
    match hunt {
        "significant" => Some(HEATHER),
        "candidate" => Some(BROOM),
        _ => None,
    }
}

pub fn verdict_color(v: &str) -> Color32 {
    match v {
        "confirmed" => HEATHER,
        "suspicious" => BROOM,
        "benign" => MOSS,
        _ => DIM,
    }
}

/// The colour of a type of item, by what it does on the machine: what runs something is
/// warm (a command, a job, a unit's Exec line), who may do what is cool (an account, a
/// group, a sudo rule, a key), what pulls another file in has the accent; the rest (a
/// directive, a setting, a line) is plain.
pub fn type_color(item_type: &str) -> Color32 {
    match item_type {
        "command" | "cron_job" | "at_job" | "exec" | "shebang" | "hook" | "script" => EMBER,
        "account" | "group" | "shadow" | "sudo_rule" | "sudo_default" | "authorized_key" | "known_host" | "pam" => DUSK,
        "include" | "preload" | "module" | "apt_source" => ACCENT_LIGHT,
        "" => FAINT,
        _ => DIM,
    }
}

/// The colour of a rule's severity, as `hunt_why` says it.
pub fn severity_color(severity: &str) -> Color32 {
    match severity {
        "high" => HEATHER,
        "medium" => BROOM,
        _ => DIM,
    }
}

/// The colour of how a row was obtained: read from the file as it is, from a snapshot,
/// from a deleted file or a previous version.
pub fn state_color(state: &str) -> Color32 {
    match state {
        "deleted" => SNOW,
        "vss" => DUSK,
        _ => FAINT,
    }
}

/// The mark of etcdump, drawn here and kept in no file: the `/` every Linux path starts
/// with, and next to it three lines of a configuration file, each shorter than the one
/// above.
pub fn mark_image(size: usize) -> egui::ColorImage {
    let n = size.max(8);
    let s = n as f32;
    let mut px = vec![Color32::TRANSPARENT; n * n];
    // how much of a pixel a shape of signed distance `d` covers
    let cover = |d: f32| (0.5 - d).clamp(0.0, 1.0);
    let over = |under: Color32, c: Color32, a: f32| {
        let a = a.clamp(0.0, 1.0);
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * a).round() as u8;
        Color32::from_rgba_unmultiplied(f(under.r(), c.r()), f(under.g(), c.g()), f(under.b(), c.b()), under.a().max((a * 255.0) as u8))
    };
    // the three lines: where each starts and ends across, how far down, and how light
    let lines = [(0.50, 0.82, 0.36, 1.0), (0.46, 0.74, 0.50, 0.6), (0.42, 0.62, 0.64, 0.25)];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // the plate: a square with round corners
            let r = s * 0.22;
            let (qx, qy) = ((fx - s * 0.5).abs() - (s * 0.5 - r), (fy - s * 0.5).abs() - (s * 0.5 - r));
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            let plate = cover(d);
            if plate <= 0.0 {
                continue;
            }
            let mut c = mix(ACCENT_DEEP, INK_DEEP, fy / s * 0.8);
            // the slash: a thick stroke with round ends, from low on the left to high
            let (ax, ay, bx, by) = (s * 0.20, s * 0.78, s * 0.38, s * 0.22);
            let (vx, vy) = (bx - ax, by - ay);
            let along = (((fx - ax) * vx + (fy - ay) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
            let slash = (fx - (ax + vx * along)).hypot(fy - (ay + vy * along)) - s * 0.058;
            c = over(c, ACCENT, cover(slash));
            for (from, to, down, light) in lines {
                let half = s * 0.036;
                let (ax, bx, cy) = (from * s + half, to * s - half, down * s);
                // a line with round ends
                let d = (fx - fx.clamp(ax, bx)).hypot(fy - cy) - half;
                c = over(c, mix(WOOL, ACCENT_LIGHT, 1.0 - light), cover(d));
            }
            px[y * n + x] = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (plate * 255.0) as u8);
        }
    }
    egui::ColorImage::new([n, n], px)
}

/// `c` at `a` of its strength (0 to 1).
pub fn tint(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Between two colours.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// The heavier cut of the letter: names, titles, what a button says.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

/// The letters of the window: Inter for what is said, JetBrains Mono for what the evidence
/// says (both under the SIL Open Font License, next to them in `resources/fonts`). What they
/// have no glyph for comes from the letters egui brings.
fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    };
    add("inter", include_bytes!("../../resources/fonts/Inter-Regular.ttf"));
    add("inter-strong", include_bytes!("../../resources/fonts/Inter-SemiBold.ttf"));
    add("jbmono", include_bytes!("../../resources/fonts/JetBrainsMono-Regular.ttf"));
    let rest = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".to_owned());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "jbmono".to_owned());
    let mut strong = vec!["inter-strong".to_owned()];
    strong.extend(rest);
    fonts.families.insert(FontFamily::Name("strong".into()), strong);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    let mut v = Visuals::dark();
    v.override_text_color = None;
    v.panel_fill = INK;
    v.window_fill = PANEL;
    v.extreme_bg_color = INK_DEEP;
    v.faint_bg_color = PANEL;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.selection.bg_fill = tint(ACCENT, 0.35);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE_SOFT);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.hovered.bg_fill = mix(CARD, ACCENT, 0.2);
    v.widgets.hovered.weak_bg_fill = mix(CARD, ACCENT, 0.2);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.active.bg_fill = ACCENT_DEEP;
    v.widgets.active.weak_bg_fill = ACCENT_DEEP;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.open.bg_fill = ACCENT_DEEP;
    v.widgets.open.weak_bg_fill = ACCENT_DEEP;
    let round = egui::CornerRadius::same(6);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = round;
    }
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(140) };
    ctx.set_visuals(v);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(19.0, FontFamily::Name("strong".into()))),
            (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}
