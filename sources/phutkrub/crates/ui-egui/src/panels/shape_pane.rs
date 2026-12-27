//! The Shape pane (owner, 2026-11-16; one design for the three KrubOffice apps, 2026-12-22): the
//! object pane shared by them, [`krub_icons::shape_pane`] (Fill and Line, Effects, Text, Size and
//! Arrange), with PhutKrub's own rows from [`super::shape_details`]: what the Format Shape pane and
//! the Drawing side pane held.

use deckcraft_model::style::Effects;
use deckcraft_model::{Fill, Shape};
use egui::Ui;
use krub_icons::kit;
use krub_icons::shape_pane::{Caps, Dash, Edit, Host, Number, Place, Slot, Values};
use serde_json::json;

use super::rows::{command, menu, section, shown};
use super::shape_details::{self as details, fill_transparency_to_apply, solid_fill_transparency_percent};
use super::{cref_param, effect_presets, run};
use crate::{SlideApp, theme, widgets};

/// What PhutKrub can store of the shared rows.
pub(crate) const CAPS: Caps = Caps { text: true, more_dashes: true, ..Caps::ALL };

/// The id under which Keep ratio is remembered.
fn keep_id() -> egui::Id {
    egui::Id::unique("shape_pane_keep_ratio")
}

/// PhutKrub's side of the shared Shape and Picture panes: its colour menus, presets and own rows
/// for shape `sh`.
pub(super) struct PhutKrub<'a> {
    pub app: &'a mut SlideApp,
    pub sh: Shape,
    pub values: Values,
    /// The Picture pane draws its outline and effects with the shape's rows, under its own names.
    pub picture: bool,
    /// Edits made in rows the Picture pane drew itself.
    pub edits: Vec<Edit>,
    /// A table or a diagram: a button for the Selection pane beside Lock.
    pub selection_button: bool,
}

impl<'a> PhutKrub<'a> {
    pub fn new(app: &'a mut SlideApp, ui: &Ui, sh: Shape, picture: bool) -> Self {
        let values = values(app, ui, &sh);
        PhutKrub { app, sh, values, picture, edits: Vec::new(), selection_button: false }
    }

    fn effects(&self) -> Effects {
        self.sh.effects.clone().unwrap_or_default()
    }

    /// The colours the fill and the outline are drawn in.
    fn drawn(&self) -> (Option<egui::Color32>, Option<egui::Color32>) {
        let (fill, line) = self.app.session.active().map_or((None, None), |d| deckcraft_engine::cmd::shown_colors(d, &self.sh));
        (fill.map(theme::to_color32), line.map(theme::to_color32))
    }

    /// The Fill section of a picture: what shows through its transparent parts.
    pub fn fill_section(&mut self, ui: &mut Ui) {
        section(ui, "pictureFill", "Fill", false, |ui| {
            self.fill(ui);
        });
    }

    /// Fill and Line's last section: ready-made styles, the colours last picked, and the shape's
    /// outline (Edit Shape, Merge Shapes).
    fn quick_styles(&mut self, ui: &mut Ui) {
        let app = &mut *self.app;
        section(ui, "quickStyles", "Quick Styles", true, |ui| {
            let w = kit::col_w(ui, 2);
            let sel = crate::ribbon::enabled(app, "shape.fill");
            kit::grid(ui, |ui| {
                menu(ui, "quick-styles", "Styles", w, sel, |ui| {
                    ui.set_width(330.0);
                    crate::ribbon::quick_styles(app, ui);
                });
                menu(ui, "text-effects", "Text Effects", w, sel, |ui| crate::ribbon::text_effects_menu(app, ui));
                menu(ui, "edit-shape", "Edit Shape", w, sel, |ui| crate::ribbon::edit_shape_menu(app, ui));
                let merge = crate::ribbon::enabled(app, "shape.merge");
                menu(ui, "merge-shapes", "Merge Shapes", w, merge, |ui| crate::ribbon::merge_menu(app, ui));
                // One click gives the shape the colour last picked for another one.
                let last = json!({"color": app.last_fill.clone()});
                command(app, ui, "shape-fill", "Last Fill Color", w, "shape.fill", last);
                let last = json!({"color": app.last_outline.clone()});
                command(app, ui, "shape-outline", "Last Line Color", w, "shape.line", last);
            });
        });
    }

    /// What Align lines objects up with: the slide, or each other.
    fn align_to(&mut self, ui: &mut Ui) {
        let selection = self.app.session.active().map(|d| d.selection.shapes.clone()).unwrap_or_default();
        let to_slide = crate::ribbon::align_to_slide(self.app.align_to.as_ref(), &selection);
        let app = &mut *self.app;
        section(ui, "alignTo", "Align with", true, |ui| {
            let slots = [
                kit::Slot { name: tl!("Align to Slide"), ..kit::Slot::text(tl!("The slide"), to_slide) },
                kit::Slot { name: tl!("Align Selected Objects"), ..kit::Slot::text(tl!("Selected objects"), !to_slide) },
            ];
            let w = ui.available_width();
            if let Some(i) = kit::strip(ui, krub_icons::pane_ui::id("phut_align_to"), w, &slots) {
                app.align_to = Some((selection, i == 0));
            }
        });
    }
}

/// `"slide"` or `"selection"`: what Align and Distribute measure against for the selection now.
fn align_target(app: &SlideApp) -> &'static str {
    let selection = app.session.active().map(|d| d.selection.shapes.clone()).unwrap_or_default();
    if crate::ribbon::align_to_slide(app.align_to.as_ref(), &selection) { "slide" } else { "selection" }
}

impl Host for PhutKrub<'_> {
    fn color(&mut self, ui: &mut Ui, slot: Slot, enabled: bool) {
        let sc = super::scheme(self.app);
        let (fill, line) = self.drawn();
        let (now, none, name) = match slot {
            Slot::Fill => (fill, Some("No Fill"), "Fill color"),
            Slot::Line => (line, Some("No Outline"), "Line color"),
            Slot::Glow => (self.effects().glow.map(|g| shown(&g.color, &sc)), None, "Glow color"),
        };
        let picked = ui.add_enabled_ui(enabled, |ui| super::rows::color_field(ui, name, now, &sc, none).1).inner;
        let Some(c) = picked else { return };
        if let (Slot::Line, Some(c)) = (slot, &c) {
            self.app.last_outline = cref_param(c);
        }
        let (id, p) = match (slot, c) {
            (Slot::Fill, Some(c)) => ("shape.fill", json!({"color": cref_param(&c)})),
            (Slot::Fill, None) => ("shape.fill", json!({"none": true})),
            (Slot::Line, Some(c)) => ("shape.line", json!({"color": cref_param(&c)})),
            (Slot::Line, None) => ("shape.line", json!({"none": true})),
            (Slot::Glow, c) => ("shape.effects", json!({"glowProps": {"color": c.as_ref().map(cref_param)}})),
        };
        run(self.app, id, p);
    }

    fn shadow(&mut self, ui: &mut Ui) {
        let current = effect_presets::shadow_preset_id(&self.effects());
        if let Some(v) = effect_presets::shadow_tiles(ui, current) {
            run(self.app, "shape.effects", json!({"shadow": v}));
        }
    }

    fn enabled(&mut self, op: &str) -> bool {
        let id = match op {
            "flip" => "arrange.flipVertical",
            "align" => "arrange.align",
            _ => "arrange.bringToFront",
        };
        crate::ribbon::enabled(self.app, id)
    }

    fn fill(&mut self, ui: &mut Ui) -> bool {
        let automatic = self.drawn().0;
        details::fill(self.app, ui, &self.sh, automatic);
        true
    }

    fn extra(&mut self, ui: &mut Ui, place: Place) {
        match place {
            Place::Line => details::line_details(self.app, ui, &self.sh),
            Place::FillLine if !self.picture => self.quick_styles(ui),
            Place::FillLine => {}
            Place::Shadow => details::shadow_details(self.app, ui, &self.effects()),
            Place::Glow => details::glow_presets(self.app, ui, &self.effects()),
            Place::SoftEdges => details::soft_edge_presets(self.app, ui, &self.effects()),
            Place::Effects => details::more_effects(self.app, ui, &self.effects()),
            Place::Text => details::text(self.app, ui, &self.sh),
            Place::Size => details::scale(self.app, ui, &self.sh, self.values.keep_ratio),
            Place::Arrange => {
                let to = align_target(self.app);
                details::arrange(self.app, ui, to);
            }
            Place::Lock => {
                let locked = self.sh.locked;
                let w = kit::col_w(ui, 2);
                let mut clicked = false;
                kit::grid(ui, |ui| {
                    let lock = kit::Pill::new(tl!("Lock")).icon("lock").on(locked).width(w).show(ui);
                    clicked = lock.on_hover_text(tl!("Lock it so it can't be moved, resized or edited")).clicked();
                    let alt = kit::Pill::new(tl!("Alt Text")).icon("alt-text").width(w);
                    if ui.add_enabled(!locked, |ui: &mut Ui| alt.show(ui)).clicked() {
                        run(self.app, "app.dialog", json!({"id": "altText"}));
                    }
                    if self.selection_button {
                        command(self.app, ui, "selection-pane", "Selection Pane", w, "view.pane", json!({"pane": "selection"}));
                    }
                });
                if clicked {
                    run(self.app, "shape.lock", json!({"locked": !locked}));
                }
            }
            Place::SizePosition => {
                self.align_to(ui);
                details::position(self.app, ui, &self.sh);
            }
        }
    }

    fn number(&mut self, ui: &mut Ui, n: Number) -> Option<f32> {
        number(ui, n)
    }
}

/// PhutKrub's number box for a shared pane's row.
pub(super) fn number(ui: &mut Ui, n: Number) -> Option<f32> {
    let (lo, hi) = (f64::from(*n.range.start()), f64::from(*n.range.end()));
    ui.add_enabled_ui(n.enabled, |ui| super::rows::number_box(ui, n.label, n.width, f64::from(n.value), lo..=hi, f64::from(n.speed), n.suffix))
        .inner
        .map(|v| v as f32)
}

/// The Arrange section of a pane with sub-panels of its own (a table's, a diagram's): the order,
/// flipping, aligning, grouping, turning, Lock, Alt Text and the Selection pane; then what Align
/// measures against.
pub(super) fn arrange_sections(app: &mut SlideApp, ui: &mut Ui, sh: Shape) {
    let mut host = PhutKrub::new(app, ui, sh, false);
    host.selection_button = true;
    let v = host.values.clone();
    let edits = krub_icons::shape_pane::arrange(ui, &v, CAPS, &|s| tl!(s).to_string(), &mut host);
    ui.add_enabled_ui(!v.locked, |ui| host.align_to(ui));
    let sh = host.sh;
    for edit in edits {
        apply(app, ui, &sh, &v, edit);
    }
}

/// The shared pane's values for shape `sh`.
pub(super) fn values(app: &SlideApp, ui: &Ui, sh: &Shape) -> Values {
    let l = sh.line.clone().unwrap_or_default();
    let fx = sh.effects.clone().unwrap_or_default();
    let dash = match &l.dash {
        Some(deckcraft_model::style::Dash::Preset { name }) => match name.as_str() {
            "dot" | "sysDot" => Dash::Dotted,
            "sysDash" => Dash::SquareDot,
            "dash" => Dash::Dashed,
            "lgDash" => Dash::LongDash,
            "lgDashDot" | "lgDashDotDot" => Dash::LongDashDot,
            "dashDot" | "sysDashDot" | "sysDashDotDot" => Dash::DashDot,
            _ => Dash::Solid,
        },
        _ => Dash::Solid,
    };
    let x = app.session.active().map(|d| deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, sh));
    let len = app.session.prefs.units;
    let ppu = len.points_per_unit();
    let side = x.map_or(0.0, |x| x.w.min(x.h).max(0.0));
    Values {
        locked: sh.locked,
        open: sh.is_line(),
        has_fill: !matches!(sh.fill, Some(Fill::None)),
        fill_transparency: solid_fill_transparency_percent(sh.fill.as_ref()),
        has_line: !matches!(l.fill, Some(Fill::None)),
        dash,
        thickness: l.width.unwrap_or(0.75) as f32,
        line_transparency: match &l.fill {
            Some(Fill::Solid { color }) => ((1.0 - color.alpha()) * 100.0) as f32,
            _ => 0.0,
        },
        arrow_start: l.head.as_ref().is_some_and(|e| e.kind != "none"),
        arrow_end: l.tail.as_ref().is_some_and(|e| e.kind != "none"),
        has_glow: fx.glow.as_ref().is_some_and(|g| g.radius > 0.0),
        glow_radius: fx.glow.as_ref().map_or(0.0, |g| g.radius) as f32,
        glow_transparency: fx.glow.as_ref().map_or(0.0, |g| (1.0 - g.color.alpha()) * 100.0) as f32,
        soft_edge: fx.soft_edge.unwrap_or(0.0) as f32,
        width: x.map_or(0.0, |x| (x.w / ppu) as f32),
        height: x.map_or(0.0, |x| (x.h / ppu) as f32),
        size_suffix: len.suffix().to_string(),
        size_max: (20000.0 / ppu) as f32,
        rotation: x.map_or(0.0, |x| x.rot as f32),
        keep_ratio: ui.data(|d| d.get_temp(keep_id())).unwrap_or(false),
        corner: round_rect_adj(sh).map(|a| (side * a / 100_000.0 / ppu) as f32),
        corner_max: (side / 2.0 / ppu) as f32,
    }
}

/// A rounded rectangle's corner radius as the Shape pane's Corner radius box shows it ("0.85 cm"),
/// for its frame `x`; `None` for any other shape.
pub(crate) fn corner_number(app: &SlideApp, sh: &Shape, x: &deckcraft_model::Xfrm) -> Option<String> {
    let len = app.session.prefs.units;
    let side = x.w.min(x.h).max(0.0);
    round_rect_adj(sh).map(|a| widgets::fmt_num(side * a / 100_000.0 / len.points_per_unit(), len.suffix()))
}

/// A rounded rectangle's corner (`roundRect`'s `adj`, 100000ths of the shorter side, within round
/// ends); `None` for any other shape.
fn round_rect_adj(sh: &Shape) -> Option<f64> {
    match &sh.geom {
        deckcraft_model::Geom::Preset { name, adj } if name == "roundRect" => {
            let a = adj.first().copied().filter(|a| a.is_finite()).unwrap_or(ROUND_RECT_DEFAULT);
            Some(a.clamp(0.0, ROUND_RECT_MAX))
        }
        _ => None,
    }
}

/// `roundRect`'s default corner and its largest (round ends), in 100000ths of the shorter side.
const ROUND_RECT_DEFAULT: f64 = 16_667.0;
const ROUND_RECT_MAX: f64 = 50_000.0;

/// Run an edit from the shared pane as PhutKrub's command.
pub(super) fn apply(app: &mut SlideApp, ui: &Ui, sh: &Shape, v: &Values, edit: Edit) {
    let ppu = app.session.prefs.units.points_per_unit();
    let dash = |d: Dash| match d {
        Dash::Solid => "solid",
        Dash::Dotted => "sysDot",
        Dash::Dashed => "dash",
        Dash::LongDash => "lgDash",
        Dash::DashDot => "dashDot",
        Dash::SquareDot => "sysDash",
        Dash::LongDashDot => "lgDashDot",
    };
    let arrow = |on: bool| if on { "triangle" } else { "none" };
    let to = align_target(app);
    let (id, p) = match edit {
        Edit::FillTransparency(t) => match fill_transparency_to_apply(t, solid_fill_transparency_percent(sh.fill.as_ref())) {
            Some(t) => ("shape.fill", json!({"transparency": t})),
            None => return,
        },
        Edit::LineNone => ("shape.line", json!({"none": true})),
        Edit::LineDash(d) if !v.has_line => ("shape.line", json!({"color": "tx1", "width": v.thickness, "dash": dash(d)})),
        Edit::LineDash(d) => ("shape.line", json!({"dash": dash(d)})),
        Edit::Thickness(w) => ("shape.line", json!({"width": w.max(0.0)})),
        Edit::LineTransparency(t) => ("shape.line", json!({"transparency": f64::from(t.clamp(0.0, 100.0)) / 100.0})),
        Edit::ArrowStart(on) => ("shape.line", json!({"head": arrow(on)})),
        Edit::ArrowEnd(on) => ("shape.line", json!({"tail": arrow(on)})),
        Edit::GlowRadius(r) if r <= 0.0 => ("shape.effects", json!({"glow": "none"})),
        Edit::GlowRadius(r) => ("shape.effects", json!({"glowProps": {"radius": r.min(150.0)}})),
        Edit::GlowTransparency(t) => ("shape.effects", json!({"glowProps": {"transparency": t / 100.0}})),
        Edit::SoftEdge(r) => ("shape.effects", json!({"softEdges": r.clamp(0.0, 100.0)})),
        Edit::Width(w) => ("shape.resize", json!({"w": as_typed(w) * ppu, "lockAspect": v.keep_ratio})),
        Edit::Height(h) => ("shape.resize", json!({"h": as_typed(h) * ppu, "lockAspect": v.keep_ratio})),
        Edit::KeepRatio(k) => {
            ui.ctx().data_mut(|d| d.insert_temp(keep_id(), k));
            return;
        }
        Edit::Rotation(r) => ("shape.rotate", json!({"deg": r})),
        Edit::CornerRadius(r) => {
            let x = app.session.active().map(|d| deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, sh));
            let side = x.map_or(0.0, |x| x.w.min(x.h));
            if round_rect_adj(sh).is_none() || side <= 0.0 {
                return;
            }
            let adj = (f64::from(r.max(0.0)) * ppu / side * 100_000.0).round().clamp(0.0, ROUND_RECT_MAX);
            ("shape.adjust", json!({"index": 0, "value": adj}))
        }
        Edit::FlipVertical => ("arrange.flipVertical", json!({})),
        Edit::FlipHorizontal => ("arrange.flipHorizontal", json!({})),
        Edit::Align(edge) => ("arrange.align", json!({"edge": edge, "to": to})),
        Edit::Order(op) => {
            run(app, &format!("arrange.{op}"), json!({}));
            return;
        }
    };
    run(app, id, p);
}

/// `v` with the digits it was typed with: the shared rows carry `f32`s, in which 2.54 is a little
/// less, and a size in centimetres would no longer be a whole number of points.
pub(super) fn as_typed(v: f32) -> f64 {
    v.to_string().parse().unwrap_or_else(|_| f64::from(v))
}

/// The gold line on a locked object's pane; `true` when its Unlock was clicked and the pane is to
/// be drawn again. Everything that would change a locked object is greyed; Lock stays live.
pub(super) fn unlocked_by_banner(app: &mut SlideApp, ui: &mut Ui, locked: bool) -> bool {
    let clicked = locked && kit::lock_banner(ui, tl!("Locked: it can't be moved, resized or edited."), tl!("Unlock"));
    if clicked {
        run(app, "shape.lock", json!({"locked": false}));
    }
    clicked
}

/// The Shape pane for the selected shapes (the first one's values are shown).
pub(crate) fn shape_pane(app: &mut SlideApp, ui: &mut Ui) {
    let Some(sh) = app.session.active().and_then(|d| d.selected_shapes().first().map(|s| (*s).clone())) else {
        return;
    };
    if unlocked_by_banner(app, ui, sh.locked) {
        return;
    }
    let mut host = PhutKrub::new(app, ui, sh, false);
    let v = host.values.clone();
    let edits = krub_icons::shape_pane::sections(ui, &v, CAPS, &|s| tl!(s).to_string(), &mut host);
    let sh = host.sh;
    for edit in edits {
        apply(app, ui, &sh, &v, edit);
    }
}

/// Show the Shape pane's sub-panel `tab` (as a click on its slot does), for tests.
#[cfg(test)]
pub(crate) fn show_tab(ctx: &egui::Context, tab: krub_icons::shape_pane::Tab) {
    krub_icons::shape_pane::set_tab(ctx, CAPS, tab);
}
