//! Insert › Diagram (the shared KrubOffice picker, with previews drawn in code here) and the
//! Diagram pane's two sub-panels (its layouts and colours, and its items as an editable outline). Each change runs one
//! command (`insert.smartArt`, `smartArt.items`, `smartArt.addShape`…), so agents get the same
//! result without the UI. The picker is shown through [`crate::dialogs_insert::InsertDialog`];
//! the pane through [`crate::object_pane::show_smart_art`].

use egui::{Color32, Painter, Rect, Stroke, Ui, pos2, vec2};
use krub_icons::diagram_picker;
use serde::Serialize;
use serde_json::{Value, json};
use wordcraft_doc::props::Rgb;
use wordcraft_doc::smart_art::{MAX_ITEMS, SmartArtColors, SmartArtLayout, SmartArtSpec};

use crate::WordApp;
use crate::theme::{Tokens, c32};

/// Insert › Diagram: the category shown, the layout picked (its id) and the items typed. The
/// dialog itself is the shared [`krub_icons::diagram_picker`].
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartArtForm {
    pub category: String,
    pub layout: String,
    pub text: String,
}

impl SmartArtForm {
    pub fn new(_app: &WordApp) -> SmartArtForm {
        let s = diagram_picker::State::new(SmartArtLayout::default().id());
        SmartArtForm { category: s.category, layout: s.layout, text: s.text }
    }
}

/// The layouts KhianKrub offers, for the shared picker.
pub fn layouts() -> Vec<diagram_picker::Layout> {
    SmartArtLayout::ALL
        .into_iter()
        .map(|l| diagram_picker::Layout { id: l.id(), name: l.label(), category: l.category(), description: l.description() })
        .collect()
}

/// Theme accent `n` (1–6) of the document.
pub fn accent(theme: &[Rgb], n: usize) -> Color32 {
    theme.get(3 + n.clamp(1, 6)).map(|c| c32(*c)).unwrap_or(Color32::from_rgb(0x15, 0x60, 0x82))
}

/// A small picture of `layout` in `r`, in the colours `colors` takes from `theme`; connector
/// lines in `line`.
pub fn preview(p: &Painter, r: Rect, layout: SmartArtLayout, colors: SmartArtColors, theme: &[Rgb], line: Color32) {
    let r = r.shrink(r.width().min(r.height()) * 0.08);
    let s = r.width().min(r.height());
    let c = r.center();
    let col = |i: usize| accent(theme, colors.accent(i));
    // Unit-square coordinates (of the square in the middle of `r`) to screen.
    let at = |x: f32, y: f32| pos2(c.x + (x - 0.5) * s, c.y + (y - 0.5) * s);
    let block = |x0: f32, y0: f32, x1: f32, y1: f32, k: usize, round: f32| p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), round, col(k));
    let thin = Stroke::new(1.0, line);
    match layout {
        SmartArtLayout::BasicList => {
            for (k, (x, y)) in [(0.0, 0.18), (0.35, 0.18), (0.7, 0.18), (0.175, 0.55), (0.525, 0.55)].into_iter().enumerate() {
                block(x, y, x + 0.3, y + 0.27, k, 0.0);
            }
        }
        SmartArtLayout::Process => {
            for k in 0..3 {
                let x = k as f32 * 0.37;
                block(x, 0.36, x + 0.26, 0.64, k, 3.0);
                if k < 2 {
                    let ax = x + 0.285;
                    p.add(egui::Shape::convex_polygon(
                        vec![at(ax, 0.45), at(ax + 0.06, 0.5), at(ax, 0.55)],
                        col(k).gamma_multiply(0.6),
                        Stroke::NONE,
                    ));
                }
            }
        }
        SmartArtLayout::Cycle => {
            p.circle_stroke(c, s * 0.34, thin);
            for k in 0..5 {
                let a = (-90.0 + 72.0 * k as f32).to_radians();
                p.circle_filled(c + vec2(a.cos(), a.sin()) * s * 0.34, s * 0.12, col(k));
            }
        }
        SmartArtLayout::Hierarchy => {
            p.line_segment([at(0.5, 0.3), at(0.5, 0.45)], thin);
            p.line_segment([at(0.17, 0.45), at(0.83, 0.45)], thin);
            for x in [0.17, 0.5, 0.83] {
                p.line_segment([at(x, 0.45), at(x, 0.6)], thin);
            }
            block(0.33, 0.08, 0.67, 0.3, 0, 3.0);
            for (k, x) in [0.02, 0.35, 0.68].into_iter().enumerate() {
                block(x, 0.6, x + 0.3, 0.82, k + 1, 3.0);
            }
        }
        SmartArtLayout::Pyramid => {
            // Half the pyramid's width at height `y` (apex at 0.05, base at 0.95).
            let hw = |y: f32| 0.45 * (y - 0.05) / 0.9;
            for (k, (y0, y1)) in [(0.05, 0.37), (0.37, 0.66), (0.66, 0.95)].into_iter().enumerate() {
                let pts = if k == 0 {
                    vec![at(0.5, y0), at(0.5 + hw(y1), y1), at(0.5 - hw(y1), y1)]
                } else {
                    vec![at(0.5 - hw(y0), y0), at(0.5 + hw(y0), y0), at(0.5 + hw(y1), y1), at(0.5 - hw(y1), y1)]
                };
                p.add(egui::Shape::convex_polygon(pts, col(k), Stroke::new(1.0, Color32::WHITE)));
            }
        }
        SmartArtLayout::Radial => {
            let spokes: Vec<egui::Pos2> = (0..4)
                .map(|k| {
                    let a = (-90.0 + 90.0 * k as f32).to_radians();
                    c + vec2(a.cos(), a.sin()) * s * 0.36
                })
                .collect();
            for q in &spokes {
                p.line_segment([c, *q], thin);
            }
            p.circle_filled(c, s * 0.17, col(0));
            for (k, q) in spokes.into_iter().enumerate() {
                p.circle_filled(q, s * 0.12, col(k + 1));
            }
        }
        SmartArtLayout::Matrix => {
            for k in 0..4 {
                let (x, y) = ((k % 2) as f32 * 0.5 + 0.03, (k / 2) as f32 * 0.5 + 0.03);
                block(x, y, x + 0.44, y + 0.44, k, 3.0);
            }
        }
        SmartArtLayout::Venn => {
            for k in 0..3 {
                let a = (-90.0 + 120.0 * k as f32).to_radians();
                let q = c + vec2(a.cos(), a.sin()) * s * 0.15;
                p.circle_filled(q, s * 0.3, col(k).gamma_multiply(0.5));
                p.circle_stroke(q, s * 0.3, Stroke::new(1.0, col(k)));
            }
        }
        SmartArtLayout::VerticalBulletList => {
            for k in 0..3 {
                let y = 0.04 + k as f32 * 0.33;
                block(0.0, y, 1.0, y + 0.15, k, 3.0);
                p.rect_filled(Rect::from_min_max(at(0.06, y + 0.15), at(1.0, y + 0.27)), 0.0, col(k).gamma_multiply(0.2));
                p.circle_filled(at(0.13, y + 0.21), s * 0.015, col(k));
            }
        }
        SmartArtLayout::Chevron => {
            for k in 0..3 {
                let x = k as f32 * 0.33;
                // Two halves either side of the point's axis, each convex.
                for half in [[(0.0, 0.36), (0.26, 0.36), (0.34, 0.5), (0.08, 0.5)], [(0.08, 0.5), (0.34, 0.5), (0.26, 0.64), (0.0, 0.64)]] {
                    p.add(egui::Shape::convex_polygon(half.iter().map(|&(u, v)| at(x + u, v)).collect(), col(k), Stroke::NONE));
                }
            }
        }
        SmartArtLayout::OrgChart => {
            p.line_segment([at(0.5, 0.24), at(0.5, 0.32)], thin);
            p.line_segment([at(0.2, 0.32), at(0.8, 0.32)], thin);
            for x in [0.2, 0.5, 0.8] {
                p.line_segment([at(x, 0.32), at(x, 0.4)], thin);
            }
            p.line_segment([at(0.1, 0.54), at(0.1, 0.89)], thin);
            for y in [0.66, 0.85] {
                p.line_segment([at(0.1, y), at(0.14, y)], thin);
            }
            block(0.36, 0.06, 0.64, 0.24, 0, 0.0);
            for (k, x) in [0.06, 0.36, 0.66].into_iter().enumerate() {
                block(x, 0.4, x + 0.28, 0.54, k + 1, 0.0);
            }
            block(0.14, 0.6, 0.34, 0.72, 4, 0.0);
            block(0.14, 0.79, 0.34, 0.91, 5, 0.0);
        }
        SmartArtLayout::Timeline => {
            p.add(egui::Shape::convex_polygon(vec![at(0.9, 0.44), at(1.0, 0.5), at(0.9, 0.56)], col(0).gamma_multiply(0.5), Stroke::NONE));
            p.rect_filled(Rect::from_min_max(at(0.0, 0.475), at(0.9, 0.525)), 0.0, col(0).gamma_multiply(0.5));
            for k in 0..4 {
                let x = 0.1 + k as f32 * 0.24;
                p.circle_filled(at(x, 0.5), s * 0.045, Color32::WHITE);
                p.circle_stroke(at(x, 0.5), s * 0.045, Stroke::new(2.0, col(k)));
                let y = if k % 2 == 0 { 0.3 } else { 0.68 };
                p.rect_filled(Rect::from_min_max(at(x - 0.08, y), at(x + 0.08, y + 0.03)), 1.0, line);
            }
        }
        SmartArtLayout::Target => {
            let tc = at(0.32, 0.5);
            for (k, r) in [0.3, 0.2, 0.1].into_iter().enumerate() {
                p.circle_filled(tc, s * r, col(k).gamma_multiply(0.4 + 0.3 * k as f32));
            }
            for (k, y) in [0.25, 0.35, 0.45].into_iter().enumerate() {
                p.line_segment([at(0.32, y), at(0.7, y)], thin);
                p.rect_filled(Rect::from_min_max(at(0.72, y - 0.02), at(0.98, y + 0.02)), 1.0, col(k));
            }
        }
        SmartArtLayout::Funnel => {
            for (k, (x, y)) in [(0.38, 0.17), (0.62, 0.17), (0.5, 0.33)].into_iter().enumerate() {
                p.circle_filled(at(x, y), s * 0.1, col(k + 1));
            }
            let mouth = [at(0.1, 0.06), at(0.9, 0.06), at(0.58, 0.5), at(0.58, 0.6), at(0.42, 0.6), at(0.42, 0.5), at(0.1, 0.06)];
            p.add(egui::Shape::line(mouth.to_vec(), Stroke::new(1.5, col(0))));
            p.add(egui::Shape::convex_polygon(vec![at(0.45, 0.64), at(0.55, 0.64), at(0.5, 0.72)], col(0).gamma_multiply(0.6), Stroke::NONE));
            block(0.3, 0.76, 0.7, 0.94, 4, 3.0);
        }
        SmartArtLayout::Gear => {
            for (k, (x, y, r, teeth)) in [(0.36, 0.58, 0.3, 9), (0.78, 0.26, 0.2, 6), (0.8, 0.76, 0.15, 6)].into_iter().enumerate() {
                gear(p, at(x, y), s * r, teeth, col(k));
            }
        }
        SmartArtLayout::VerticalProcess => {
            for k in 0..3 {
                let y = k as f32 * 0.37;
                block(0.25, y, 0.75, y + 0.24, k, 3.0);
                if k < 2 {
                    let ay = y + 0.27;
                    p.add(egui::Shape::convex_polygon(
                        vec![at(0.45, ay), at(0.55, ay), at(0.5, ay + 0.07)],
                        col(k).gamma_multiply(0.6),
                        Stroke::NONE,
                    ));
                }
            }
        }
        SmartArtLayout::InvertedPyramid => {
            // Half the pyramid's width at height `y` (base at 0.05, apex at 0.95).
            let hw = |y: f32| 0.45 * (0.95 - y) / 0.9;
            for (k, (y0, y1)) in [(0.05, 0.34), (0.34, 0.63), (0.63, 0.95)].into_iter().enumerate() {
                let pts = if k == 2 {
                    vec![at(0.5 - hw(y0), y0), at(0.5 + hw(y0), y0), at(0.5, y1)]
                } else {
                    vec![at(0.5 - hw(y0), y0), at(0.5 + hw(y0), y0), at(0.5 + hw(y1), y1), at(0.5 - hw(y1), y1)]
                };
                p.add(egui::Shape::convex_polygon(pts, col(k), Stroke::new(1.0, Color32::WHITE)));
            }
        }
        SmartArtLayout::HorizontalHierarchy => {
            p.line_segment([at(0.3, 0.5), at(0.36, 0.5)], thin);
            p.line_segment([at(0.36, 0.25), at(0.36, 0.75)], thin);
            for y in [0.25, 0.75] {
                p.line_segment([at(0.36, y), at(0.42, y)], thin);
            }
            block(0.0, 0.4, 0.3, 0.6, 0, 3.0);
            block(0.42, 0.16, 0.7, 0.34, 1, 3.0);
            block(0.42, 0.66, 0.7, 0.84, 2, 3.0);
            p.line_segment([at(0.7, 0.25), at(0.74, 0.25)], thin);
            p.line_segment([at(0.74, 0.12), at(0.74, 0.38)], thin);
            for y in [0.12, 0.38] {
                p.line_segment([at(0.74, y), at(0.76, y)], thin);
            }
            block(0.76, 0.05, 1.0, 0.19, 3, 3.0);
            block(0.76, 0.31, 1.0, 0.45, 4, 3.0);
        }
        SmartArtLayout::LinearVenn => {
            for k in 0..4 {
                let q = at(0.14 + k as f32 * 0.24, 0.5);
                p.circle_filled(q, s * 0.15, col(k).gamma_multiply(0.45));
                p.circle_stroke(q, s * 0.15, Stroke::new(1.0, col(k)));
            }
        }
    }
}

/// A gear of `teeth` round `c`, its teeth reaching `r`.
fn gear(p: &Painter, c: egui::Pos2, r: f32, teeth: usize, fill: Color32) {
    p.circle_filled(c, r * 0.8, fill);
    let step = std::f32::consts::TAU / teeth as f32;
    for k in 0..teeth {
        let a = -std::f32::consts::FRAC_PI_2 + step * k as f32;
        let pt = |da: f32, rr: f32| c + vec2((a + da * step).cos(), (a + da * step).sin()) * r * rr;
        p.add(egui::Shape::convex_polygon(vec![pt(-0.3, 0.7), pt(-0.2, 1.0), pt(0.2, 1.0), pt(0.3, 0.7)], fill, Stroke::NONE));
    }
    p.circle_filled(c, r * 0.25, Color32::from_white_alpha(200));
}

/// A colour variant's name in the interface language.
pub fn colors_label(c: SmartArtColors) -> String {
    match c {
        SmartArtColors::Colorful => tl!("Colorful").to_string(),
        _ => crate::i18n::fmt(tl!("Accent {n}"), &[("n", &c.accent(0).to_string())]),
    }
}

/// The accents a colour variant's shapes take.
fn swatch_colors(colors: SmartArtColors, theme: &[Rgb]) -> Vec<Color32> {
    let n = if colors == SmartArtColors::Colorful { 5 } else { 3 };
    (0..n).map(|k| accent(theme, colors.accent(k))).collect()
}

/// The picker; returns true to close.
pub fn picker_ui(app: &mut WordApp, ui: &mut Ui, f: &mut SmartArtForm) -> bool {
    let t = Tokens::get(ui.ctx());
    let theme = app.session.doc.settings.theme_colors.clone();
    let layouts = layouts();
    let mut state = diagram_picker::State { category: f.category.clone(), layout: f.layout.clone(), text: f.text.clone() };
    // Keep the action buttons in the window, even a short one.
    let max_height = (ui.ctx().content_rect().height() - 190.0).max(100.0);
    let outcome = diagram_picker::show(ui, &|s| tl!(s).to_string(), &layouts, &mut state, max_height, &mut |p, r, id| {
        if let Some(layout) = SmartArtLayout::ALL.into_iter().find(|l| l.id() == id) {
            preview(p, r, layout, SmartArtColors::default(), &theme, t.text_dim);
        }
    });
    (f.category, f.layout, f.text) = (state.category.clone(), state.layout.clone(), state.text.clone());
    match outcome {
        diagram_picker::Outcome::Open => false,
        diagram_picker::Outcome::Cancel => true,
        diagram_picker::Outcome::Insert => {
            let done = app.run("insert.smartArt", insert_params(&state)).is_ok();
            if done {
                // The new diagram opens on its text, the first line ready to type in.
                app.smart_art_typing = None;
                app.smart_art_item = Some(0);
                let _ = app.run("smartArt.textPane", json!({"value": true}));
                ui.data_mut(|d| d.insert_temp(focus_id(), 0_usize));
            }
            done
        }
    }
}

/// The `insert.smartArt` params for what the picker shows: the layout, and the typed items
/// (none typed: the layout's sample items).
pub fn insert_params(state: &diagram_picker::State) -> Value {
    let items: Vec<Value> = state.items().into_iter().map(|(text, level)| json!({"text": text, "level": level})).collect();
    let mut params = json!({"layout": state.layout});
    if !items.is_empty() {
        params["items"] = Value::Array(items);
    }
    params
}

/// The `smartArt.items` params for `g` with item `i`'s text replaced by `text`.
pub fn items_with(g: &SmartArtSpec, i: usize, text: &str) -> Value {
    let items: Vec<Value> =
        g.items.iter().enumerate().map(|(j, it)| json!({"text": if j == i { text } else { it.text.as_str() }, "level": it.level})).collect();
    json!({"items": items})
}

/// The `smartArt.items` params for `g` without item `i` (the items under it move up a level).
pub fn items_without(g: &SmartArtSpec, i: usize) -> Value {
    let under = g.descendants(i);
    let items: Vec<Value> = g
        .items
        .iter()
        .enumerate()
        .filter(|(j, _)| *j != i)
        .map(|(j, it)| json!({"text": it.text, "level": if under.contains(&j) { it.level.saturating_sub(1) } else { it.level }}))
        .collect();
    json!({"items": items})
}

/// Where the Text tab's line to put the keyboard in waits.
fn focus_id() -> egui::Id {
    egui::Id::new("smart_art_focus")
}

/// The Diagram pane's Text: a line per item, indented by level. Typing changes the graphic as you
/// go (one undo step per item typed in); Enter adds an item after the current one, Tab and
/// Shift+Tab demote and promote it, Backspace in an empty one removes it.
pub fn text_tab(app: &mut WordApp, ui: &mut Ui, g: &SmartArtSpec) {
    use krub_icons::diagram_pane::{Act, Outline, section};
    section(ui, "items", tl!("Items"), |ui| {
        let mut texts: Vec<String> = g.items.iter().map(|it| it.text.clone()).collect();
        let levels: Vec<u8> = g.items.iter().map(|it| it.level).collect();
        let mut focus: Option<usize> = ui.data_mut(|d| d.remove_temp(focus_id()));
        if focus.is_some() {
            // The page asks for the keyboard when a dialog closes; the line keeps it.
            app.canvas.want_focus = false;
        }
        let outline = Outline {
            key: 0,
            texts: &mut texts,
            levels: &levels,
            focus: &mut focus,
            current: &mut app.smart_art_item,
            can_add: g.items.len() < MAX_ITEMS,
        };
        let out = outline.show(ui, &|s| tl!(s).to_string());
        if let Some((i, text)) = out.changed.and_then(|i| Some((i, texts.get(i)?))) {
            if app.smart_art_typing == Some(i) {
                app.session.join_next_undo();
            }
            if app.run("smartArt.items", items_with(g, i, text)).is_ok() {
                app.smart_art_typing = Some(i);
            }
        } else if !ui.ctx().memory(|m| m.focused().is_some()) {
            app.smart_art_typing = None;
        }
        let Some(act) = out.act else { return };
        app.smart_art_typing = None;
        // The line typed in this very frame, too.
        let now = wordcraft_engine::cmd::smart_art::selected_smart_art(&app.session);
        let g = now.as_deref().unwrap_or(g);
        let (done, next) = match act {
            // The new item comes after this one and the items under it.
            Act::Add(i) => (app.run("smartArt.addShape", json!({"after": i})), g.descendants(i).end),
            Act::Remove(i) => (app.run("smartArt.items", items_without(g, i)), i.saturating_sub(1)),
            Act::Promote(i) => (app.run("smartArt.promote", json!({"index": i})), i),
            Act::Demote(i) => (app.run("smartArt.demote", json!({"index": i})), i),
        };
        // The keyboard stays in the text, even when the item could not move further.
        let next = if done.is_ok() { next } else { app.smart_art_item.unwrap_or(0) };
        app.smart_art_item = Some(next);
        ui.data_mut(|d| d.insert_temp(focus_id(), next));
    });
}

/// The Diagram pane's Layout and Style: the layouts, the colours, and resetting and locking the
/// graphic.
pub fn layout_tab(app: &mut WordApp, ui: &mut Ui, g: &SmartArtSpec) {
    use krub_icons::diagram_pane::{gallery, section, tiles};
    let theme = app.session.doc.settings.theme_colors.clone();
    let line = Tokens::get(ui.ctx()).text_dim;
    section(ui, "layouts", tl!("Layouts"), |ui| {
        let names: Vec<String> = SmartArtLayout::ALL.iter().map(|l| tl!(l.label()).to_string()).collect();
        let current = SmartArtLayout::ALL.iter().position(|l| *l == g.layout);
        let mut draw = |ui: &Ui, r: Rect, i: usize| {
            if let Some(l) = SmartArtLayout::ALL.get(i) {
                preview(ui.painter(), r, *l, g.colors, &theme, line);
            }
        };
        let (mut picked, more) = gallery(ui, &names, current, ("layout", tl!("More Layouts")), &mut draw);
        if let Some(more) = more {
            egui::Popup::menu(&more).width(360.0).show(|ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    let all: Vec<(usize, String)> = names.iter().cloned().enumerate().collect();
                    if let Some(i) = tiles(ui, 4, &all, current, &mut draw) {
                        picked = Some(i);
                        ui.close();
                    }
                });
            });
        }
        if let Some(l) = picked.and_then(|i| SmartArtLayout::ALL.get(i)) {
            let _ = app.run("smartArt.layout", json!({"layout": l.id()}));
        }
    });
    section(ui, "colors", tl!("Colors"), |ui| {
        let all: Vec<(usize, String)> = SmartArtColors::ALL.iter().map(|c| colors_label(*c)).enumerate().collect();
        let current = SmartArtColors::ALL.iter().position(|c| *c == g.colors);
        let picked = tiles(ui, 3, &all, current, &mut |ui, r, i| {
            if let Some(c) = SmartArtColors::ALL.get(i) {
                krub_icons::diagram_pane::swatches(ui, r, &swatch_colors(*c, &theme));
            }
        });
        if let Some(c) = picked.and_then(|i| SmartArtColors::ALL.get(i)) {
            let _ = app.run("smartArt.colors", json!({"variant": c.id()}));
        }
    });
    section(ui, "graphic", tl!("Diagram"), |ui| {
        let w = krub_icons::kit::col_w(ui, 2);
        krub_icons::kit::grid(ui, |ui| {
            use krub_icons::kit::Pill;
            let live = crate::widgets::menu_enabled(app, "smartArt.reset");
            if ui.add_enabled(live, |ui: &mut Ui| Pill::new(tl!("Reset Graphic")).icon("resetGraphic").width(w).show(ui)).clicked() {
                let _ = app.run("smartArt.reset", json!({}));
            }
            let locked = wordcraft_engine::cmd::objects::selection_locked(&app.session);
            if Pill::new(tl!("Lock")).icon(if locked { "lock" } else { "unlock" }).on(locked).width(w).show(ui).clicked() {
                let _ = app.run("shape.lock", json!({"locked": !locked}));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_keeps_action_buttons_inside_short_windows_and_inserts() {
        use egui_kittest::kittest::Queryable;
        for height in [420.0, 600.0, 900.0] {
            let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
            app.run("insert.smartArt", json!({})).unwrap();
            let mut h = egui_kittest::Harness::builder().with_size(vec2(900.0, height)).build_ui_state(
                |ui, app: &mut WordApp| {
                    let ctx = ui.ctx().clone();
                    app.logic(&ctx);
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(5);
            let ok = h.get_by_label("OK").rect();
            let cancel = h.get_by_label("Cancel").rect();
            assert!(ok.top() >= 0.0 && ok.bottom() <= height && cancel.bottom() <= height, "buttons outside viewport {height}: {ok:?} {cancel:?}");
            h.get_by_label("OK").click();
            h.run_steps(3);
            assert!(wordcraft_engine::cmd::smart_art::selected_smart_art(&h.state().session).is_some());
        }
    }

    #[test]
    fn typed_items_become_the_diagram_with_tabs_as_sub_points() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        let mut state = diagram_picker::State::new("hierarchy");
        assert_eq!(insert_params(&state), json!({"layout": "hierarchy"}));
        state.text = "Lead\n\tTeam A\n\tTeam B\n".into();
        app.run("insert.smartArt", insert_params(&state)).unwrap();
        let g = wordcraft_engine::cmd::smart_art::selected_smart_art(&app.session).unwrap();
        assert_eq!(g.layout, SmartArtLayout::Hierarchy);
        assert_eq!(g.items.iter().map(|i| (i.text.as_str(), i.level)).collect::<Vec<_>>(), [("Lead", 0), ("Team A", 1), ("Team B", 1)]);
    }

    #[test]
    fn removing_an_item_lifts_the_items_under_it() {
        let g = SmartArtSpec::sample(SmartArtLayout::Hierarchy);
        let v = items_without(&g, 1);
        let levels: Vec<u64> = v["items"].as_array().unwrap().iter().map(|i| i["level"].as_u64().unwrap()).collect();
        assert_eq!(levels, [0, 1, 1, 2, 2]);
        assert_eq!(items_with(&g, 0, "Boss")["items"][0]["text"], "Boss");
    }

    fn window(app: WordApp) -> egui_kittest::Harness<'static, WordApp> {
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h
    }

    fn items(h: &egui_kittest::Harness<'_, WordApp>) -> Vec<(String, u8)> {
        let g = wordcraft_engine::cmd::smart_art::selected_smart_art(&h.state().session).unwrap();
        g.items.iter().map(|i| (i.text.clone(), i.level)).collect()
    }

    fn text(h: &mut egui_kittest::Harness<'_, WordApp>, t: &str) {
        h.event(egui::Event::Text(t.into()));
        h.run_steps(2);
    }

    fn key(h: &mut egui_kittest::Harness<'_, WordApp>, m: egui::Modifiers, k: egui::Key) {
        h.key_press_modifiers(m, k);
        h.run_steps(4);
    }

    /// Insert › Diagram opens the pane on Text with the first line focused; the keys then add,
    /// move and remove lines, and typing in one line is one undo step.
    #[test]
    fn a_new_diagram_opens_on_its_text_and_the_keys_edit_it() {
        use egui::{Key, Modifiers};
        use egui_kittest::kittest::Queryable;
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.smartArt", json!({})).unwrap();
        let mut h = window(app);
        h.get_by_label("OK").click();
        h.run_steps(6);
        assert!(h.query_by_label("Items").is_some(), "the Text sub-panel is open");
        let before = items(&h);
        let n = before.len();
        for t in ["x", "y", "z"] {
            text(&mut h, t);
        }
        let first = items(&h)[0].0.clone();
        assert!(first.contains("xyz"), "the first line has the keyboard: {first}");
        h.state_mut().run("edit.undo", json!({})).unwrap();
        h.run_steps(2);
        assert_eq!(items(&h), before, "one undo step");
        key(&mut h, Modifiers::NONE, Key::Enter);
        assert_eq!(items(&h).len(), n + 1);
        text(&mut h, "New");
        let at = items(&h).iter().position(|i| i.0 == "New").unwrap_or_else(|| panic!("{:?}", items(&h)));
        let level = items(&h)[at].1;
        key(&mut h, Modifiers::NONE, Key::Tab);
        assert_eq!(items(&h)[at], ("New".into(), level + 1));
        key(&mut h, Modifiers::SHIFT, Key::Tab);
        assert_eq!(items(&h)[at], ("New".into(), level));
        for _ in 0..3 {
            key(&mut h, Modifiers::NONE, Key::Backspace);
        }
        assert_eq!(items(&h)[at].0, "", "emptying a line keeps it");
        key(&mut h, Modifiers::NONE, Key::Backspace);
        assert_eq!(items(&h).len(), n);
        for (name, len) in [("Add", n + 1), ("Remove", n)] {
            h.get_by_role_and_label(egui::accesskit::Role::Button, name).click();
            h.run_steps(4);
            assert_eq!(items(&h).len(), len, "{name}");
        }
    }

    /// `smartArt.textPane` opens the pane at Text, even after its × closed it, and goes back.
    #[test]
    fn the_text_pane_command_opens_the_text_sub_panel() {
        use egui_kittest::kittest::Queryable;
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.smartArt", json!({"layout": "process"})).unwrap();
        let mut h = window(app);
        assert!(h.query_by_label("Layouts").is_some() && h.query_by_label("Items").is_none());
        let mut toggle = |p: Value| {
            h.state_mut().run("smartArt.textPane", p).unwrap();
            h.run_steps(4);
            (h.query_by_label("Items").is_some(), h.state().session.view.smart_art_pane)
        };
        assert_eq!(toggle(json!({})), (true, true));
        assert_eq!(toggle(json!({})), (false, false));
        assert_eq!(toggle(json!({"value": true})), (true, true));
        crate::panes::set_right_collapsed(&h.ctx, true);
        h.run_steps(4);
        assert!(!h.state().session.view.smart_art_pane, "closed");
        h.state_mut().run("smartArt.textPane", json!({})).unwrap();
        h.run_steps(4);
        assert!(h.query_by_label("Items").is_some());
    }
}
