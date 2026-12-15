//! The Stamp pane (ตรายาง, STAMP.1–3): Insert › Stamp opens it in the right panel. Its settings
//! (unit name, place, ink), the person's own stamps (STAMP.2: saved from the page, renamed,
//! deleted, exported and imported), and the built-in stamps by category, each drawn small in its
//! ink; a search box filters them all.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use wordcraft_doc::props::{Align, Rgb};
use wordcraft_engine::cmd::stamps::{CATEGORIES, FILE_EXT, INK, INKS, PLACES, STAMPS, Stamp, UserStamp, line_text};

use crate::WordApp;
use crate::file_dialogs::{AfterPick, FileDialogRequest};
use crate::theme::Tokens;

/// A tile's height, points (two tiles across the pane).
const TILE_H: f32 = 100.0;

/// The pane: search, settings, the person's stamps, the built-in ones; Export and Import under
/// them.
pub fn show(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Stamp") {
        app.stamp_pane = false;
        return;
    }
    let qid = egui::Id::new("stamp_pane_search");
    let mut q = ui.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut q).hint_text(tl!("Search stamps")).desired_width(f32::INFINITY));
    ui.data_mut(|d| d.insert_temp(qid, q.clone()));
    let q = q.trim().to_lowercase();
    let unit = app.session.prefs.stamp_unit.clone();
    let ink = wordcraft_engine::cmd::stamps::ink_of(&app.session);
    let foot = 36.0;
    let h = (ui.available_height() - foot).max(60.0);
    egui::ScrollArea::vertical().max_height(h).auto_shrink([false, false]).show(ui, |ui| {
        section(ui, "settings", "Stamp settings", |ui| settings(app, ui));
        let mut found = false;
        if app.stamp_save_focus {
            // Save as Stamp…: My Stamps open, whatever the person folded.
            ui.data_mut(|d| d.insert_persisted(egui::Id::new(("stamp_pane_section", "mine")), true));
        }
        section(ui, "mine", "My Stamps", |ui| found |= my_stamps(ui, app, &q));
        for cat in CATEGORIES {
            let matching: Vec<&Stamp> = STAMPS.iter().filter(|s| s.category == cat && found_by(s, &q, unit.as_deref())).collect();
            if matching.is_empty() {
                continue;
            }
            found = true;
            section(ui, cat, cat, |ui| {
                grid(ui, |ui, w| {
                    for st in matching {
                        if tile(ui, w, tl!(st.name), |p, r| paint(p, r, st, unit.as_deref(), ink)).clicked()
                            && let Err(e) = app.run("insert.stamp", json!({"id": st.id}))
                        {
                            app.status(e);
                        }
                    }
                });
            });
        }
        if !found && !q.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tl!("No stamps match")).small());
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        if ui.add_enabled(!app.session.prefs.user_stamps.is_empty(), egui::Button::new(tl!("Export My Stamps…"))).clicked() {
            export(app);
        }
        if ui.button(tl!("Import Stamps…")).clicked() {
            pick_import(app);
        }
    });
}

/// A section of the pane that folds, as the Text and Paragraph panes draw theirs.
fn section(ui: &mut Ui, id: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section_ruled(ui, egui::Id::new(("stamp_pane_section", id)), tl!(title), true, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        add(ui);
    });
}

/// A label on the left of a setting.
fn field(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(58.0, 22.0), egui::Label::new(egui::RichText::new(tl!(label)).small()));
        add(ui);
    });
}

/// Whether built-in stamp `st` matches the search `q` (lower case): its name, in English or in
/// the interface language, or its text.
fn found_by(st: &Stamp, q: &str, unit: Option<&str>) -> bool {
    q.is_empty()
        || tl!(st.name).to_lowercase().contains(q)
        || st.name.to_lowercase().contains(q)
        || tl!(st.category).to_lowercase().contains(q)
        || st.lines.iter().any(|l| line_text(l, unit).to_lowercase().contains(q))
}

/// The unit name, where stamps go and their ink, all saved with the settings.
fn settings(app: &mut WordApp, ui: &mut Ui) {
    field(ui, "Unit", |ui| crate::options::stamp_unit_box(app, ui, ui.available_width()));
    field(ui, "Place at", |ui| {
        let now = app.session.prefs.stamp_place.clone();
        let name = |k: Option<&str>| match k {
            Some("topRight") => tl!("Top right of the page"),
            Some("bottomRight") => tl!("Bottom right of the page"),
            Some("bottomLeft") => tl!("Bottom left of the page"),
            _ => tl!("Where each stamp usually goes"),
        };
        let mut pick: Option<Option<&str>> = None;
        // Truncated with …, so a long choice ("Where each stamp usually goes", or longer in Thai)
        // can't widen the pane past the panel (the setting rows lay out sideways, which never wrap).
        egui::ComboBox::from_id_salt("stamp_pane_place").selected_text(name(now.as_deref())).width(ui.available_width()).truncate().show_ui(
            ui,
            |ui| {
                if ui.selectable_label(now.is_none(), name(None)).clicked() {
                    pick = Some(None);
                }
                for (k, _) in PLACES {
                    if ui.selectable_label(now.as_deref() == Some(k), name(Some(k))).clicked() {
                        pick = Some(Some(k));
                    }
                }
            },
        );
        if let Some(k) = pick {
            crate::options::set(app, json!({"stampPlace": k.unwrap_or("auto")}));
        }
    });
    field(ui, "Ink", |ui| {
        let t = Tokens::get(ui.ctx());
        let now = app.session.prefs.stamp_ink.clone().unwrap_or_else(|| "blue".into());
        for (k, c) in INKS {
            let label = match k {
                "red" => tl!("Red ink"),
                "black" => tl!("Black ink"),
                _ => tl!("Blue ink"),
            };
            let (r, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
            let on = now == k;
            ui.painter().circle_filled(r.center(), 8.0, Color32::from_rgb(c.0, c.1, c.2));
            if on || resp.hovered() {
                ui.painter().circle_stroke(r.center(), 10.5, Stroke::new(2.0, if on { t.accent } else { t.border }));
            }
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, label));
            if resp.on_hover_text(label).clicked() && !on {
                crate::options::set(app, json!({"stampInk": k}));
            }
        }
    });
}

/// The person's own stamps: the Save row, then their stamps (a click puts one in, a right-click
/// renames or deletes it). Returns whether any matched `q`.
fn my_stamps(ui: &mut Ui, app: &mut WordApp, q: &str) -> bool {
    save_row(ui, app);
    let stamps: Vec<UserStamp> = app
        .session
        .prefs
        .user_stamps
        .iter()
        .filter(|s| q.is_empty() || s.name.to_lowercase().contains(q) || s.lines.iter().any(|l| l.to_lowercase().contains(q)))
        .cloned()
        .collect();
    if app.session.prefs.user_stamps.is_empty() {
        return false;
    }
    grid(ui, |ui, w| {
        for st in &stamps {
            let resp = tile(ui, w, &st.name, |p, r| paint_mine(p, r, st));
            if resp.clicked()
                && let Err(e) = app.run("insert.stamp", json!({"mine": st.name}))
            {
                app.status(e);
            }
            resp.context_menu(|ui| stamp_menu(ui, app, &st.name));
        }
    });
    if !stamps.is_empty() {
        let t = Tokens::get(ui.ctx());
        ui.label(egui::RichText::new(tl!("Right-click one of your stamps to rename or delete it.")).small().color(t.text_dim));
    }
    !stamps.is_empty()
}

/// Tiles two across the pane: `add` gets the tile width.
fn grid(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    let gap = 8.0;
    let w = ((ui.available_width() - gap) / 2.0).floor().max(60.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        add(ui, w);
    });
}

/// Right-click on one of the person's stamps: rename it (typed in place) or delete it.
fn stamp_menu(ui: &mut Ui, app: &mut WordApp, name: &str) {
    let id = egui::Id::new(("stamp_rename", name));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.to_string());
    ui.horizontal(|ui| {
        ui.label(tl!("Name:"));
        let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(180.0).char_limit(wordcraft_engine::cmd::stamps::MAX_NAME_CHARS));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button(tl!("Rename")).clicked() || enter) && text.trim() != name {
            if let Err(e) = app.run("stamp.rename", json!({"name": name, "to": text.trim()})) {
                app.status(e);
            }
            ui.data_mut(|d| d.remove::<String>(id));
            ui.close();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, text));
    if ui.button(tl!("Delete Stamp")).clicked() {
        if let Err(e) = app.run("stamp.delete", json!({"name": name})) {
            app.status(e);
        }
        ui.close();
    }
}

/// Save Selection as Stamp: a name and the Save Selection button, on while something on the page
/// can be kept.
fn save_row(ui: &mut Ui, app: &mut WordApp) {
    let id = egui::Id::new("stamp_save_name");
    let mut name = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let can = crate::widgets::menu_enabled(app, "stamp.save");
    ui.horizontal(|ui| {
        let button = tl!("Save Selection");
        let bw = ui.painter().layout_no_wrap(button.to_string(), egui::TextStyle::Button.resolve(ui.style()), Color32::WHITE).size().x + 16.0;
        let r = ui.add_enabled(
            can,
            egui::TextEdit::singleline(&mut name)
                .desired_width((ui.available_width() - bw - 8.0).max(60.0))
                .hint_text(tl!("Stamp name"))
                .char_limit(wordcraft_engine::cmd::stamps::MAX_NAME_CHARS),
        );
        if app.stamp_save_focus {
            app.stamp_save_focus = false;
            r.request_focus();
            r.scroll_to_me(Some(egui::Align::Center));
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.add_enabled(can && !name.trim().is_empty(), egui::Button::new(button)).clicked() || (enter && can && !name.trim().is_empty()) {
            match app.run("stamp.save", json!({"name": name.trim()})) {
                Ok(_) => {
                    app.status(crate::i18n::fmt(tl!("Saved stamp {name}"), &[("name", name.trim())]));
                    name.clear();
                }
                Err(e) => app.status(e),
            }
        }
    });
    if !can {
        ui.label(egui::RichText::new(tl!("Select a text box, shape or picture on the page to save it as a stamp.")).small());
    }
    ui.data_mut(|d| d.insert_temp(id, name));
}

/// Export My Stamps…: all of them in one .krubstamp file (a download on the web).
fn export(app: &mut WordApp) {
    let file = match app.run("stamp.export", json!({})) {
        Ok(v) => v["file"].as_str().unwrap_or_default().to_string(),
        Err(e) => {
            app.status(e);
            return;
        }
    };
    let name = format!("{}.{FILE_EXT}", crate::i18n::t("My Stamps"));
    let _ = crate::qr::save(app, name, file.into_bytes());
}

/// Import Stamps…: pick a .krubstamp file (web: it arrives through the inbox).
pub(crate) fn pick_import(app: &mut WordApp) {
    if let Some(f) = &app.services.open_async {
        f("stamps");
        return;
    }
    let _ = app.ask_file(FileDialogRequest::Open { purpose: "stamps".into() }, AfterPick::Stamps);
}

/// A tile with a stamp drawn in it by `art` and its name under it.
fn tile(ui: &mut Ui, w: f32, name: &str, art: impl FnOnce(&egui::Painter, Rect)) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(w, TILE_H), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, if resp.hovered() { t.hover } else { t.input });
    p.rect_stroke(r, 4.0, Stroke::new(1.0, if resp.hovered() { t.accent } else { t.border }), egui::StrokeKind::Inside);
    let name_h = 18.0;
    let room = Rect::from_min_max(r.min + vec2(5.0, 5.0), pos2(r.max.x - 5.0, r.max.y - name_h - 2.0));
    // White paper under the ink, so the blue reads in the dark themes too.
    p.rect_filled(room, 2.0, Color32::WHITE);
    art(&p, room.shrink(3.0));
    let font = FontId::proportional(11.0);
    let mut shown = name.to_string();
    // Shortened with … to fit the tile.
    while shown.chars().count() > 2 && p.layout_no_wrap(shown.clone(), font.clone(), t.text).size().x > w - 8.0 {
        let keep = shown.trim_end_matches('…').chars().count().saturating_sub(1);
        shown = shown.chars().take(keep).chain(['…']).collect();
    }
    p.text(pos2(r.center().x, r.max.y - name_h / 2.0 - 1.0), Align2::CENTER_CENTER, shown, font, t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    resp.on_hover_text(name)
}

/// The frame a stamp `ratio` (height ÷ width) tall fills in `room`.
fn frame_in(room: Rect, ratio: f32) -> Rect {
    let w = room.width().min(room.height() / ratio);
    Rect::from_center_size(room.center(), vec2(w, w * ratio))
}

/// Stamp `st` drawn to fit `room`: its border and lines, check boxes as small squares, dot
/// leaders as dots.
pub fn paint(p: &egui::Painter, room: Rect, st: &Stamp, unit: Option<&str>, ink: Rgb) {
    let ink = Color32::from_rgb(ink.0, ink.1, ink.2);
    let frame = frame_in(room, height_ratio(st));
    if st.border {
        p.rect_stroke(frame, 0.0, Stroke::new(1.2, ink), egui::StrokeKind::Inside);
    }
    let scale = frame.width() / st.width.max(1.0);
    let inner = frame.shrink2(vec2(7.2 * scale, 3.6 * scale));
    let line_h = inner.height() / st.lines.len().max(1) as f32;
    // The interface font is wider than TH Sarabun New at the same size.
    let font = FontId::proportional((st.size * scale * 0.7).clamp(4.0, 13.0));
    let clip = p.with_clip_rect(frame.expand(1.0));
    for (i, line) in st.lines.iter().enumerate() {
        let y = inner.min.y + line_h * (i as f32 + 0.5);
        paint_line(&clip, inner, y, &line_text(line, unit), line.align, line.indent * scale, &font, ink, st.mid);
    }
}

/// One of the person's stamps drawn from what was kept for the gallery: its text lines in its
/// ink, its outline, its shape.
fn paint_mine(p: &egui::Painter, room: Rect, st: &UserStamp) {
    let ink = st.ink.as_deref().and_then(Rgb::parse).map_or(Color32::from_rgb(INK.0, INK.1, INK.2), |c| Color32::from_rgb(c.0, c.1, c.2));
    let n = st.lines.len().max(1) as f32;
    let ratio = if st.aspect > 0.05 { (1.0 / st.aspect).clamp(0.2, 2.0) } else { (n * 0.16).clamp(0.2, 2.0) };
    let frame = frame_in(room, ratio);
    if st.border {
        p.rect_stroke(frame, 0.0, Stroke::new(1.2, ink), egui::StrokeKind::Inside);
    }
    let inner = frame.shrink2(vec2(frame.width() * 0.05, frame.height() * 0.04));
    let line_h = inner.height() / n;
    // Small enough for the longest line to fit (Thai marks don't take room).
    let widest = st
        .lines
        .iter()
        .map(|l| l.chars().filter(|c| !matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)).count())
        .max()
        .unwrap_or(1)
        .max(1);
    let font = FontId::proportional((line_h * 0.62).min(inner.width() / (widest as f32 * 0.5)).clamp(4.0, 12.0));
    let clip = p.with_clip_rect(frame.expand(1.0));
    for (i, line) in st.lines.iter().enumerate() {
        let y = inner.min.y + line_h * (i as f32 + 0.5);
        paint_line(&clip, inner, y, line, Align::Left, 0.0, &font, ink, 0.5);
    }
}

/// How tall a stamp is for its width.
pub fn height_ratio(st: &Stamp) -> f32 {
    (wordcraft_engine::cmd::stamps::height(st) / st.width.max(1.0)).clamp(0.2, 2.0)
}

#[allow(clippy::too_many_arguments)]
fn paint_line(p: &egui::Painter, inner: Rect, y: f32, text: &str, align: Align, indent: f32, font: &FontId, ink: Color32, mid: f32) {
    let left = inner.min.x + indent;
    let box_side = font.size * 0.72;
    // Pieces: text, a check box, a tab to the middle, dots to the right edge.
    enum Piece<'a> {
        Text(&'a str),
        Check,
        Mid,
        Dots,
    }
    let mut pieces = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("[]") {
            pieces.push(Piece::Check);
            rest = r;
        } else if let Some(r) = rest.strip_prefix('|') {
            pieces.push(Piece::Mid);
            rest = r;
        } else if let Some(r) = rest.strip_prefix('~') {
            pieces.push(Piece::Dots);
            rest = r;
        } else {
            let cut = rest.char_indices().skip(1).find(|(_, c)| matches!(c, '[' | '|' | '~')).map_or(rest.len(), |(i, _)| i);
            pieces.push(Piece::Text(&rest[..cut]));
            rest = &rest[cut..];
        }
    }
    let width_of = |s: &str| p.layout_no_wrap(s.to_string(), font.clone(), ink).size().x;
    let total: f32 = pieces
        .iter()
        .map(|pc| match pc {
            Piece::Text(s) => width_of(s),
            Piece::Check => box_side + 2.0,
            _ => 0.0,
        })
        .sum();
    let mut x = match align {
        Align::Center => inner.center().x - total / 2.0,
        Align::Right => inner.max.x - total,
        _ => left,
    };
    for pc in pieces {
        match pc {
            Piece::Text(s) => {
                p.text(pos2(x, y), Align2::LEFT_CENTER, s, font.clone(), ink);
                x += width_of(s);
            }
            Piece::Check => {
                let r = Rect::from_center_size(pos2(x + box_side / 2.0, y), vec2(box_side, box_side));
                p.rect_stroke(r, 0.0, Stroke::new(0.9, ink), egui::StrokeKind::Inside);
                x += box_side + 2.0;
            }
            Piece::Mid => x = x.max(inner.min.x + inner.width() * mid),
            Piece::Dots => {
                let mut dx = x + 2.0;
                while dx < inner.max.x - 1.0 {
                    p.circle_filled(pos2(dx, y + font.size * 0.3), 0.45, ink);
                    dx += 2.2;
                }
                x = inner.max.x;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WordApp {
        WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("x")), Default::default())
    }

    #[test]
    fn a_dropped_or_picked_stamps_file_adds_the_stamps() {
        let mut a = app();
        a.run("insert.stamp", json!({"id": "receive", "unit": "โรงเรียนบ้านลิมุด"})).unwrap();
        a.run("stamp.save", json!({"name": "ตรารับ"})).unwrap();
        let file = a.run("stamp.export", json!({})).unwrap()["file"].as_str().unwrap().to_string();
        let mut b = app();
        b.services.inbox = Some(Default::default());
        b.services.inbox.as_ref().unwrap().lock().unwrap().push((format!("ตรายางของฉัน.{FILE_EXT}"), file.into_bytes()));
        b.drain_inbox();
        assert_eq!(b.session.prefs.user_stamps.len(), 1);
        // Kept with the interface settings and back after a restart.
        let saved = serde_json::to_string(&b.prefs()).unwrap();
        let mut c = app();
        c.apply_prefs(serde_json::from_str(&saved).unwrap());
        assert_eq!(c.session.prefs.user_stamps[0].name, "ตรารับ");
        assert_eq!(crate::file_dialogs::open_filters("stamps")[0].1, &[FILE_EXT]);
    }
}
