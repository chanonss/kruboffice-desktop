//! The Slides pane (owner, 2026-12-22): Layout (the slides, their layout and design) and
//! Background, which took over the Format Background pane. Background works on what is being
//! edited: the slide, or in the master views the master or layout shown.

use deckcraft_engine::Target;
use deckcraft_model::{Background, Fill};
use egui::{Rect, Ui, vec2};
use krub_icons::kit::{self, Pic};
use krub_icons::pane_ui::{self, Segment};
use serde_json::json;

use super::rows::{choice, color, command, menu, number, shown};
use super::shape_details::picture_props;
use super::{SlideApp, cref_param, run, scheme};
use crate::ribbon::{new_slide_menu, paint_layout, section_menu};

/// The sub-panels, in the segmented control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Layout,
    Background,
}

fn tab_id() -> egui::Id {
    pane_ui::id("phut_slides_tab")
}

/// Shows sub-panel `tab` next time (as a click on it does).
pub(crate) fn set_tab(ctx: &egui::Context, tab: Tab) {
    ctx.data_mut(|d| d.insert_persisted(tab_id(), tab as usize));
}

fn section(ui: &mut Ui, key: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    pane_ui::section(ui, pane_ui::id(("side_pane_section", key)), tl!(title), true, add);
}

pub(crate) fn slides_pane(app: &mut SlideApp, ui: &mut Ui) {
    let segments = [("layout", "Layout"), ("format-background", "Background")].map(|(icon, name)| Segment { icon, label: tl!(name).to_string() });
    if pane_ui::segmented(ui, tab_id(), &segments, Tab::Layout as usize) == Tab::Background as usize {
        section(ui, "background", "Fill", |ui| background(app, ui));
    } else {
        layout(app, ui);
    }
}

// ---------- Layout ----------

fn layout(app: &mut SlideApp, ui: &mut Ui) {
    section(ui, "slides", "Slides", |ui| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            let on = crate::ribbon::enabled(app, "slide.new");
            menu(ui, "new-slide", "New Slide", w, on, |ui| {
                if kit::list_row(ui, tl!("New Slide"), None, false).clicked() {
                    run(app, "slide.new", json!({}));
                    ui.close();
                }
                ui.separator();
                new_slide_menu(app, ui);
            });
            command(app, ui, "duplicate-slide", "Duplicate Slide", w, "slide.duplicate", json!({}));
            command(app, ui, "reset-slide", "Reset", w, "slide.reset", json!({}));
            command(app, ui, "hide-slide", "Hide Slide", w, "slide.hide", json!({}));
            let on = crate::ribbon::enabled(app, "section.add");
            menu(ui, "section", "Section", w, on, |ui| section_menu(app, ui));
            command(app, ui, "delete-slide", "Delete Slide", w, "slide.delete", json!({}));
        });
    });
    section(ui, "layout", "Layout", |ui| layout_tiles(app, ui));
    section(ui, "design", "Design", |ui| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            command(app, ui, "design-ideas", "Design Ideas", w, "view.pane", json!({"pane": "designer"}));
            command(app, ui, "themes", "Themes", w, "view.tab", json!({"tab": "Design"}));
            command(app, ui, "slide-size", "Slide Size", w, "view.tab", json!({"tab": "Design"}));
        });
    });
}

/// The layouts as tiles, three across, the slide's own one gold; a click gives it to the slide.
fn layout_tiles(app: &mut SlideApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let current = st.current_slide().map(|s| s.layout);
    let layouts: Vec<_> = st.doc.masters.first().map(|m| m.layouts.iter().map(|l| (l.name.clone(), l.id)).collect()).unwrap_or_default();
    let w = kit::col_w(ui, 3);
    let mut picked = None;
    kit::grid(ui, |ui| {
        for (i, (name, id)) in layouts.iter().enumerate() {
            let app = std::cell::RefCell::new(&mut *app);
            let draw = |ui: &Ui, r: Rect, _: egui::Color32| {
                let room = Rect::from_center_size(r.center(), vec2(44.0, 25.0));
                if let Some(at) = paint_layout(&mut app.borrow_mut(), ui, room, i) {
                    ui.painter().rect_stroke(at, 0.0, egui::Stroke::new(1.0, kit::Colors::of(ui).border), egui::StrokeKind::Outside);
                }
            };
            if kit::Tile::new(tl!(name), Pic::Draw(&draw)).on(current == Some(*id)).width(w).show(ui).clicked() {
                picked = Some(*id);
            }
        }
    });
    if let Some(id) = picked {
        run(app, "slide.layout", json!({"layout": id.0}));
    }
}

// ---------- Background ----------

/// The kinds of background, in the list's order.
const FILLS: [(&str, &str); 5] = [
    ("Solid fill", "solid"),
    ("Gradient fill", "gradient"),
    ("Picture or texture fill", "picture"),
    ("Pattern fill", "pattern"),
    ("Follow the layout", "auto"),
];

fn background(app: &mut SlideApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let bg = deckcraft_engine::cmd::design::edited_background(st);
    let slides = st.selection.target == Target::Slides;
    let hidden = deckcraft_engine::cmd::design::hides_background_graphics(st);
    let fill = match &bg {
        Some(Background::Fill { fill }) => Some(fill),
        _ => None,
    };
    let kind = match fill {
        Some(Fill::Solid { .. }) => "solid",
        Some(Fill::Gradient(_)) => "gradient",
        Some(Fill::Picture(_)) => "picture",
        Some(Fill::Pattern(_)) => "pattern",
        _ => "auto",
    };
    match choice(ui, "Fill type", kind, &FILLS) {
        Some("solid") => run(app, "design.background", json!({"color": "bg1"})),
        Some("gradient") => {
            let mut g = crate::fillui::default_gradient(deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Bg2), 90.0);
            g.rotate_with_shape = false;
            run(app, "design.background", json!({"gradient": crate::fillui::gradient_json(&g)}));
        }
        Some("picture") => app.pick_and_insert("picture", "design.background"),
        Some("pattern") => run(app, "design.background", json!({"pattern": {"preset": "pct20", "fg": "accent1", "bg": "bg1"}})),
        Some(_) => run(app, "design.background", json!({"reset": true})),
        None => {}
    }
    let sc = scheme(app);
    match fill {
        Some(Fill::Solid { color: c }) => {
            if let Some(Some(c)) = color(ui, "Color", "Fill color", Some(shown(c, &sc)), &sc, None) {
                run(app, "design.background", json!({"color": cref_param(&c)}));
            }
            transparency(app, ui, c.alpha());
        }
        Some(Fill::Gradient(g)) => {
            if let Some(ng) = crate::fillui::gradient_editor(ui, "bg-grad", g, &sc) {
                run(app, "design.background", json!({"gradient": crate::fillui::gradient_json(&ng)}));
            }
        }
        Some(Fill::Pattern(pt)) => {
            if let Some(np) = crate::fillui::pattern_editor(ui, pt, &sc) {
                run(app, "design.background", json!({"pattern": crate::fillui::pattern_json(&np)}));
            }
        }
        Some(Fill::Picture(pf)) => {
            let insert = kit::row(ui, tl!("Picture source"), |ui, _, w| kit::Pill::new(tl!("Insert…")).icon("picture").width(w).show(ui).clicked());
            if insert {
                app.pick_and_insert("picture", "design.background");
            }
            transparency(app, ui, pf.alpha.unwrap_or(1.0));
            picture_props(app, ui, pf, "design.background");
        }
        _ => {}
    }
    // A master, and the notes and handout pages, have nothing behind them to hide.
    if let Some(mut hide) = hidden
        && kit::check(ui, &mut hide, tl!("Hide background graphics")).changed()
    {
        run(app, "design.hideBackgroundGraphics", json!({"hide": hide}));
    }
    ui.add_space(4.0);
    let all = kit::Pill::new(tl!("Apply to All")).icon("duplicate-slide");
    if ui.add_enabled(slides && fill.is_some(), |ui: &mut Ui| all.show(ui)).clicked() {
        run(app, "design.background", json!({"copy": true}));
    }
    let reset = kit::Pill::new(tl!("Reset Background")).icon("reset-slide");
    if ui.add_enabled(bg.is_some(), |ui: &mut Ui| reset.show(ui)).clicked() {
        run(app, "design.background", json!({"reset": true}));
    }
}

fn transparency(app: &mut SlideApp, ui: &mut Ui, alpha: f64) {
    if let Some(v) = number(ui, "Transparency", ((1.0 - alpha) * 1000.0).round() / 10.0, 0.0..=100.0, 1.0, "%") {
        run(app, "design.background", json!({"transparency": v / 100.0}));
    }
}
