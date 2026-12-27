//! The Shape, Chart, Picture and SmartArt panes (owner, 2026-11-15): like the Table pane
//! ([`crate::table_pane`]), a selected shape, chart, picture or SmartArt graphic opens a
//! right-hand pane with every command that used to be on its Shape Format, Chart Design, Picture
//! Format or SmartArt Design tab, in folding sections, at the shared pane width. Each opens by
//! itself while its object is selected, closes when the selection moves on, and its × hides it
//! until then.

use egui::Ui;
use krub_icons::kit;
use serde_json::json;
use wordcraft_doc::chart::ChartType;

use crate::WordApp;
use crate::colors::Target;
use crate::options::MeasureExt;
use crate::ribbon::{mi, mi_check, mi_picture, rotate_items, wrap_items};
use crate::table_pane::{close_pane, col_w, follow, grid, section, tile, tile_menu, wide, wide_menu};

const SHAPE_CLOSED: &str = "shape_pane_closed";
const CHART_CLOSED: &str = "chart_pane_closed";
const PICTURE_CLOSED: &str = "picture_pane_closed";
const SMART_ART_CLOSED: &str = "smart_art_design_pane_closed";

/// Hide the Picture pane until the picture is no longer selected (its ×).
pub fn close_picture(ctx: &egui::Context) {
    close_pane(ctx, PICTURE_CLOSED);
}

/// Whether an object is selected as an object (clicked, or just inserted): the selection is
/// exactly its one character. A caret that only sits next to an in-line picture or shape, with
/// nothing selected, keeps the Text pane (owner, 2026-12-01: the object panes come up only when
/// the object itself is selected, not for a caret beside it).
fn object_chosen(app: &WordApp) -> bool {
    wordcraft_engine::cmd::objects::object_selection(&app.session).is_some()
}

/// Whether the Picture pane shows: a picture is selected.
pub fn picture_wanted(app: &WordApp, ctx: &egui::Context) -> bool {
    follow(ctx, PICTURE_CLOSED, object_chosen(app) && crate::ribbon::has_picture_selected(&app.session))
}

/// Whether the SmartArt pane shows: a SmartArt graphic is selected.
pub fn smart_art_wanted(app: &WordApp, ctx: &egui::Context) -> bool {
    follow(ctx, SMART_ART_CLOSED, object_chosen(app) && crate::ribbon::has_smart_art_selected(&app.session))
}

/// Whether the Shape pane shows: a shape (text box, WordArt, drawing canvas…) is selected, or
/// the caret is in a text box's text, as it is right after Insert › Text Box and after a click
/// into the box (owner, 2026-11-28; Word shows Shape Format then too).
pub fn shape_wanted(app: &WordApp, ctx: &egui::Context) -> bool {
    follow(ctx, SHAPE_CLOSED, (object_chosen(app) && crate::ribbon::has_shape_selected(&app.session)) || editing_text_box(app).is_some())
}

/// While the caret is in a text box's text (nothing selected as an object): the selection that
/// selects the box itself.
fn editing_text_box(app: &WordApp) -> Option<wordcraft_engine::Selection> {
    if crate::ribbon::has_shape_selected(&app.session) {
        return None;
    }
    let (pos, _) = wordcraft_engine::cmd::objects::text_box_target(&app.session)?;
    let end = wordcraft_doc::Pos { off: pos.off.checked_add(wordcraft_doc::para::OBJ.len_utf8())?, ..pos.clone() };
    Some(wordcraft_engine::Selection { anchor: pos, focus: end })
}

/// Whether the Chart pane shows: a chart is selected.
pub fn chart_wanted(app: &WordApp, ctx: &egui::Context) -> bool {
    follow(ctx, CHART_CLOSED, object_chosen(app) && crate::ribbon::has_chart_selected(&app.session))
}

/// The selected shape's look, as the pane shows it.
struct ShapeNow {
    kind: wordcraft_doc::para::ShapeKind,
    fill: Option<wordcraft_doc::Rgb>,
    stroke: Option<wordcraft_doc::Rgb>,
    stroke_width: f32,
    effects: wordcraft_doc::effects::ShapeEffects,
    extra: wordcraft_doc::connector::ShapeExtra,
}

fn shape_now(app: &WordApp) -> Option<ShapeNow> {
    match wordcraft_engine::cmd::objects::selected(&app.session)? {
        (_, wordcraft_doc::para::InlineObject::Shape { kind, fill, stroke, stroke_width, effects, extra, .. }) => {
            Some(ShapeNow { kind, fill, stroke, stroke_width, effects, extra })
        }
        _ => None,
    }
}

/// A colour box that runs `id` with `{"color": RRGGBB}` when a colour is picked.
fn color(ui: &mut Ui, app: &mut WordApp, theme: &[wordcraft_doc::Rgb], value: Option<wordcraft_doc::Rgb>, id: &str) {
    let mut c = value.map(|c| c.hex()).unwrap_or_default();
    let was = c.clone();
    pane_color(ui, theme, id, &mut c, ("No Color", ""));
    if c != was {
        let _ = app.run(id, json!({"color": wordcraft_doc::Rgb::parse(&c).map(|c| c.hex())}));
    }
}

/// A colour field of a pane ([`kit::Field`]), as wide as there is room for: the colour
/// and its name, and a menu with `none` (its label, and the value it sets), the colour grid and
/// More Colors…. `value` is hex or none's value; `key` tells the pane's fields apart.
pub(crate) fn pane_color(ui: &mut Ui, theme: &[wordcraft_doc::Rgb], key: &str, value: &mut String, none: (&str, &str)) {
    named_color(ui, theme, key, tl!("Color"), value, none);
}

/// [`pane_color`] called `field` (translated).
fn named_color(ui: &mut Ui, theme: &[wordcraft_doc::Rgb], key: &str, field: &str, value: &mut String, none: (&str, &str)) {
    let id = egui::Id::new(("object_pane_color", key));
    crate::colors::take_field(ui.ctx(), id, value);
    let c = wordcraft_doc::Rgb::parse(value).map(crate::theme::c32);
    let name = c.map_or(tl!(none.0), |c| kit::color_name(c, crate::i18n::current().code() == "th"));
    let resp = kit::Field::new(field, name).swatch(c).show(ui);
    if !ui.is_enabled() {
        return;
    }
    egui::Popup::menu(&resp).show(|ui| {
        let own = (none.0 == "Automatic").then(|| kit::Colors::of(ui).text);
        if krub_icons::swatch::row(ui, own, tl!(none.0), c.is_none()).clicked() {
            *value = none.1.to_string();
            ui.close();
        }
        crate::colors::field_menu(ui, theme, id, value);
    });
}

/// What KhianKrub stores for a shape: everything (vertical align since 2026-12-08).
const SHAPE_CAPS: krub_icons::shape_pane::Caps = krub_icons::shape_pane::Caps::ALL;

/// The shared sections (Area, Line, Effect, Position and Size) from `krub_icons::shape_pane`,
/// drawn with KhianKrub's colour boxes, number boxes, buttons and Shadow menu; their edits run
/// KhianKrub's commands. Align follows the Align menu's choice of page, margins or each other.
fn shared_sections(app: &mut WordApp, ui: &mut Ui, theme: &[wordcraft_doc::Rgb], now: &ShapeNow) {
    use krub_icons::shape_pane::{self as sp, Dash, Edit, Values};
    use wordcraft_doc::connector::LineDash;
    let unit = crate::options::unit();
    let k = unit.pt_per_unit();
    let ratio_key = egui::Id::new("shape_pane_keep_ratio");
    let keep = ui.ctx().data(|d| d.get_temp::<bool>(ratio_key).unwrap_or(false));
    let (w0, h0, rot) = wordcraft_engine::cmd::objects::selected(&app.session)
        .and_then(|(_, o)| o.frame().map(|(w, h, f)| (w, h, f.spin().deg)))
        .unwrap_or((0.0, 0.0, 0.0));
    let fx = now.effects.sanitized();
    let glow = fx.glow.unwrap_or_default();
    let dash = match now.extra.dash {
        LineDash::Solid => Dash::Solid,
        LineDash::Dot => Dash::Dotted,
        LineDash::Dash => Dash::Dashed,
        LineDash::LongDash => Dash::LongDash,
        LineDash::DashDot => Dash::DashDot,
    };
    let values = Values {
        open: now.kind.is_open(),
        has_fill: now.fill.is_some(),
        fill_transparency: now.extra.fill_transparency,
        has_line: now.stroke.is_some(),
        dash,
        thickness: now.stroke_width,
        line_transparency: now.extra.line_transparency,
        arrow_start: now.extra.arrow_start,
        arrow_end: now.extra.arrow_end,
        has_glow: fx.glow.is_some_and(|g| g.size > 0.0),
        glow_radius: fx.glow.map_or(0.0, |g| g.size),
        glow_transparency: glow.transparency,
        soft_edge: fx.soft_edge.unwrap_or(0.0),
        width: w0 / k,
        height: h0 / k,
        size_suffix: String::new(),
        size_max: 2000.0 / k,
        rotation: rot,
        keep_ratio: keep,
        locked: wordcraft_engine::cmd::objects::selection_locked(&app.session),
        // While the corner handle is dragged, the radius it would drop (owner, 2026-11-24).
        corner: (now.kind == wordcraft_doc::para::ShapeKind::RoundedRectangle)
            .then(|| crate::objects::corner_dragged(app).unwrap_or_else(|| wordcraft_doc::connector::corner_radius(now.extra.corner, w0, h0)) / k),
        corner_max: w0.min(h0).max(0.0) / 2.0 / k,
    };
    let caps = SHAPE_CAPS;
    let tr = |s: &str| tl!(s).to_string();
    let mut host = Host { app: &mut *app, theme, now: Some(now), unit };
    let edits = sp::sections(ui, &values, caps, &tr, &mut host);
    let (glow_c, glow_t, glow_r) = (glow.color.hex(), glow.transparency, glow.size);
    for e in edits {
        let (id, params) = match e {
            Edit::FillTransparency(t) => ("shape.fill", json!({"transparency": t})),
            Edit::LineNone => ("shape.outline", json!({"color": null})),
            Edit::LineDash(d) => {
                let d = match d {
                    Dash::Solid => "solid",
                    Dash::Dotted => "dot",
                    Dash::Dashed => "dash",
                    Dash::LongDash => "longDash",
                    // The pane offers neither of the last two here (`Caps::more_dashes`).
                    Dash::DashDot | Dash::LongDashDot | Dash::SquareDot => "dashDot",
                };
                ("shape.outline", json!({"color": now.stroke.unwrap_or(wordcraft_doc::Rgb::BLACK).hex(), "dash": d}))
            }
            Edit::Thickness(w) => ("shape.outline", json!({"width": w})),
            Edit::LineTransparency(t) => ("shape.outline", json!({"transparency": t})),
            Edit::ArrowStart(b) => ("shape.outline", json!({"arrowStart": b})),
            Edit::ArrowEnd(b) => ("shape.outline", json!({"arrowEnd": b})),
            Edit::GlowRadius(r) if r <= 0.0 => ("shape.effects", json!({"glow": null})),
            Edit::GlowRadius(r) => ("shape.effects", json!({"glow": {"size": r, "color": glow_c, "transparency": glow_t}})),
            Edit::GlowTransparency(t) => ("shape.effects", json!({"glow": {"size": glow_r, "color": glow_c, "transparency": t}})),
            Edit::SoftEdge(r) if r <= 0.0 => ("shape.effects", json!({"softEdge": null})),
            Edit::SoftEdge(r) => ("shape.effects", json!({"softEdge": r})),
            Edit::Width(v) => ("picture.size", json!({"width": v * k, "lockAspect": keep})),
            Edit::Height(v) => ("picture.size", json!({"height": v * k, "lockAspect": keep})),
            Edit::KeepRatio(b) => {
                ui.ctx().data_mut(|d| d.insert_temp(ratio_key, b));
                continue;
            }
            Edit::Rotation(deg) => ("arrange.rotation", json!({"degrees": deg})),
            Edit::CornerRadius(r) => ("shape.cornerRadius", json!({"radius": r * k})),
            Edit::FlipVertical => ("arrange.rotate", json!({"direction": "flipVertical"})),
            Edit::FlipHorizontal => ("arrange.rotate", json!({"direction": "flipHorizontal"})),
            Edit::Align(edge) => {
                let picks = wordcraft_engine::cmd::objects::picked_objects(&app.session).len().max(1);
                ("arrange.align", json!({"value": edge, "to": crate::ribbon::AlignTo::get(ui.ctx()).effective(picks)}))
            }
            // The stacking order among the floating objects (owner, 2026-11-28).
            Edit::Order(op) => (order_command(op), json!({})),
        };
        let _ = app.run(id, params);
    }
}

/// A corner radius of `pt` points as the Shape pane's Corner radius box shows it: two decimals in
/// File › Options' unit ("0.85 cm", `0.90"`).
pub(crate) fn corner_number(pt: f32) -> String {
    let unit = crate::options::unit();
    let s = format!("{:.2}", wordcraft_geom::finite(pt) / unit.pt_per_unit());
    let sep = crate::options::decimal();
    let s = if sep == '.' { s } else { s.replace('.', &sep.to_string()) };
    format!("{s}{}", unit.suffix())
}

/// KhianKrub's side of the shared Shape and Picture panes.
struct Host<'a> {
    app: &'a mut WordApp,
    theme: &'a [wordcraft_doc::Rgb],
    /// The selected shape's look; `None` for a picture.
    now: Option<&'a ShapeNow>,
    unit: wordcraft_geom::Unit,
}

/// The shadows with a tile of their own; the others are in the More Shadows menu.
const SHADOW_TILES: [(&str, &str, Option<&str>); 3] = [
    ("None", "pm_shadow_none", None),
    ("Bottom right", "pm_shadow_bottom_right", Some("offsetBottomRight")),
    ("Bottom", "pm_shadow_bottom", Some("offsetBottom")),
];

impl krub_icons::shape_pane::Host for Host<'_> {
    fn color(&mut self, ui: &mut Ui, slot: krub_icons::shape_pane::Slot, enabled: bool) {
        use krub_icons::shape_pane::Slot;
        let Some(now) = self.now else { return };
        ui.add_enabled_ui(enabled, |ui| match slot {
            Slot::Fill => color(ui, self.app, self.theme, now.fill, "shape.fill"),
            Slot::Line => color(ui, self.app, self.theme, now.stroke, "shape.outline"),
            Slot::Glow => {
                let glow = now.effects.sanitized().glow.unwrap_or_default();
                let mut c = glow.color.hex();
                let was = c.clone();
                pane_color(ui, self.theme, "glow", &mut c, ("Automatic", "auto"));
                if c != was
                    && let Some(rgb) = wordcraft_doc::Rgb::parse(&c)
                {
                    let _ =
                        self.app.run("shape.effects", json!({"glow": {"size": glow.size, "color": rgb.hex(), "transparency": glow.transparency}}));
                }
            }
        });
    }

    fn shadow(&mut self, ui: &mut Ui) {
        use krub_icons::kit::{Pic, Tile};
        use wordcraft_doc::effects::{SHADOW_PRESETS, Shadow};
        let now = self.now.and_then(|n| n.effects.sanitized().shadow);
        let is = |id: Option<&str>| match (now, id.and_then(Shadow::preset)) {
            (None, None) => true,
            (Some(a), Some(b)) => (a.angle, a.distance, a.blur) == (b.angle, b.distance, b.blur),
            _ => false,
        };
        let w = col_w(ui, 3);
        grid(ui, |ui| {
            for (label, pic, id) in SHADOW_TILES {
                if Tile::new(tl!(label), Pic::Named(pic)).on(is(id)).width(w).show(ui).clicked() {
                    let _ = self.app.run("shape.effects", json!({"shadow": id}));
                }
            }
        });
        let full = ui.available_width().floor();
        wide_menu(ui, self.app, "shapeEffects", "More Shadows", "shape.effects", full, |ui, app| {
            for (id, label) in SHADOW_PRESETS {
                let pic = krub_icons::picture_menus::shadow_name(id).unwrap_or("pm_shadow_bottom_right");
                mi_picture(ui, app, label, pic, "shape.effects", json!({"shadow": id}));
            }
        });
    }

    fn number(&mut self, ui: &mut Ui, n: krub_icons::shape_pane::Number) -> Option<f32> {
        let mut v = n.value;
        let size = matches!(n.key, "width" | "height");
        // The corner radius is a length too, in the same unit.
        let measured = size || n.key == "corner";
        // A line may be flat (no height, or no width): its size boxes go down to 0 and drawing
        // them never writes a size back (the engine keeps other shapes at least 4 pt).
        let least = if self.now.is_some() { 0.0 } else { 4.0 / self.unit.pt_per_unit() };
        let range = if size { least..=*n.range.end() } else { n.range };
        let field = crate::numfield::NumField::new(&mut v).range(range).clamp_existing_to_range(!size).speed(f64::from(n.speed)).max_decimals(2);
        // Width and height in File › Options' unit, as everywhere else in KhianKrub.
        let field = if measured { field.measure(self.unit) } else { field.suffix(n.suffix) };
        let r = ui.add_enabled(n.enabled, field.pane(n.width, n.steps)).labelled_by(n.label);
        if r.changed() && r.dragged() && !r.drag_started() {
            self.app.session.join_next_undo();
        }
        r.changed().then_some(v)
    }

    /// KhianKrub's own rows and sections, each in the sub-panel it belongs to (owner,
    /// 2026-11-18): the text's look with Fill and Line; how the object sits in the text and the
    /// canvas with Size and Arrange.
    fn extra(&mut self, ui: &mut Ui, place: krub_icons::shape_pane::Place) {
        use krub_icons::shape_pane::Place;
        let app = &mut *self.app;
        match place {
            Place::FillLine if self.now.is_some() => {
                section(ui, "Text", |ui| text(app, ui));
                wordart(app, ui, self.theme);
            }
            Place::Arrange if self.now.is_none() => arrange(app, ui),
            Place::Lock => {
                let w = col_w(ui, 2);
                grid(ui, |ui| {
                    lock_button(app, ui, w);
                    crate::widgets::pane_button(ui, app, "altText", "Alt Text", "view.altTextPane", Some(json!({"value": true})), false, false, w);
                });
            }
            Place::SizePosition => {
                section(ui, "Text Wrap and Anchor", |ui| {
                    let w = col_w(ui, 2);
                    grid(ui, |ui| {
                        wide(ui, app, "position", "Position", "arrange.position", w);
                        wide_menu(ui, app, "wrapText", "Wrap Text", "arrange.wrapText", w, wrap_items);
                    });
                });
                if self.now.is_some() {
                    canvas(app, ui);
                }
            }
            _ => {}
        }
    }
}

impl krub_icons::picture_pane::PictureHost for Host<'_> {
    fn picture(&mut self, ui: &mut Ui) {
        let app = &mut *self.app;
        section(ui, "Adjust", |ui| picture_adjust(app, ui));
        section(ui, "Crop", |ui| self.picture_crop(ui));
        let app = &mut *self.app;
        section(ui, "Compress", |ui| {
            let mut c = compress_choice(ui.ctx());
            if krub_icons::picture_pane::compress(ui, &|s| tl!(s).to_string(), &mut c, true) {
                compress(app, c);
            }
            keep_compress_choice(ui.ctx(), c);
        });
    }

    fn style(&mut self, ui: &mut Ui) {
        use krub_icons::kit::{Pic, row};
        let app = &mut *self.app;
        section(ui, "Picture Styles", |ui| {
            const STYLES: [(&str, &str, &str); 5] = [
                ("Simple Frame", "pm_style_simple", "simpleFrame"),
                ("Thick Frame", "pm_style_thick", "thickFrame"),
                ("Rounded", "pm_style_rounded", "rounded"),
                ("Soft Edge", "pm_style_soft", "softEdge"),
                ("Shadow", "pm_style_shadow", "shadow"),
            ];
            let tiles = STYLES.map(|(l, pic, _)| (tl!(l), Pic::Named(pic), false));
            if let Some((_, _, style)) = krub_icons::picture_pane::styles(ui, &tiles).and_then(|i| STYLES.get(i)) {
                let _ = app.run("picture.style", json!({"style": style}));
            }
        });
        // A border is drawn into the picture, so there is no "current" one to show: the colour is
        // the next border's, and a width draws it.
        section(ui, "Border", |ui| {
            let key = egui::Id::new("picture_border_color");
            let mut color = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| "000000".to_string());
            row(ui, tl!("Color:").trim_end_matches(':'), |ui, _, _| {
                pane_color(ui, self.theme, "picture.border", &mut color, ("Automatic", "000000"))
            });
            ui.data_mut(|d| d.insert_temp(key, color.clone()));
            let w = col_w(ui, 3);
            grid(ui, |ui| {
                for (l, pic, px) in [("Thin", "pm_border_thin", 2), ("Medium", "pm_border_medium", 4), ("Thick", "pm_border_thick", 8)] {
                    if kit::Pill::new(tl!(l)).icon(pic).width(w).show(ui).clicked() {
                        let _ = app.run("picture.border", json!({"color": color, "width": px}));
                    }
                }
            });
        });
    }

    fn as_host(&mut self) -> &mut dyn krub_icons::shape_pane::Host {
        self
    }
}

pub fn show_shape(app: &mut WordApp, ui: &mut Ui) {
    // With the caret in a text box's text, the pane works on the box: it is drawn, and its
    // commands run, with the box selected, and the caret comes back afterwards, unless a
    // command moved the selection or opened a dialog (which then works on the box).
    let Some(boxed) = editing_text_box(app) else { return shape_pane(app, ui) };
    let caret = std::mem::replace(&mut app.session.sel, boxed.clone());
    let had_dialog = app.dialog.is_some();
    shape_pane(app, ui);
    if app.session.sel == boxed && (had_dialog || app.dialog.is_none()) {
        app.session.sel = caret;
    }
}

fn shape_pane(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Shape") {
        close_pane(ui.ctx(), SHAPE_CLOSED);
        return;
    }
    let Some(now) = shape_now(app) else { return };
    locked_banner(app, ui);
    let theme = app.session.doc.settings.theme_colors.clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("shape_pane_scroll").show(ui, |ui| {
        // The sections shared by the three apps (owner, 2026-11-16; LibreOffice's object
        // Properties as the reference): Area, Line, Effect, Position and Size.
        // One module draws them in all three apps (`krub_icons::shape_pane`).
        shared_sections(app, ui, &theme, &now);
    });
}

/// Shape › Fill and Line › WordArt Styles.
fn wordart(app: &mut WordApp, ui: &mut Ui, theme: &[wordcraft_doc::Rgb]) {
    section(ui, "WordArt Styles", |ui| {
        let outline = crate::wordart_menus::current_outline(app);
        let w = col_w(ui, 2);
        grid(ui, |ui| {
            wide_menu(ui, app, "wordArt", "Styles", "", w, |ui, app| crate::wordart_menus::style_gallery(ui, app, "wordArt.style"));
            wide_menu(ui, app, "textFill", "Text Fill", "", w, |ui, app| crate::wordart_menus::fill_menu(ui, app, theme));
            wide_menu(ui, app, "textOutline", "Text Outline", "", w, |ui, app| crate::wordart_menus::outline_menu(ui, app, theme, outline));
            wide_menu(ui, app, "transform", "Text Effects", "", w, |ui, app| crate::wordart_menus::effects_menu(ui, app, theme, true));
        });
    });
}

/// Shape › Size and Arrange: the drawing canvas's commands, when one is selected.
fn canvas(app: &mut WordApp, ui: &mut Ui) {
    if wordcraft_engine::cmd::canvas::selected_canvas(&app.session).is_none() {
        return;
    }
    section(ui, "Drawing Canvas", |ui| {
        let w = col_w(ui, 3);
        grid(ui, |ui| {
            tile(ui, app, "canvas", "Fit", "canvas.fit", w);
            tile(ui, app, "canvas", "Expand", "canvas.expand", w);
            tile_menu(ui, app, "canvas", "Scale Drawing", "", w, |ui, app| {
                for pct in [50, 75, 125, 150, 200] {
                    mi(ui, app, &format!("{pct}%"), "canvas.scale", json!({"factor": pct as f32 / 100.0}));
                }
            });
        });
    });
}

/// Shape › Text: the text box's Text Direction and Align Text, and Create Link (Break Link once
/// it is linked to another box).
fn text(app: &mut WordApp, ui: &mut Ui) {
    use wordcraft_doc::props::{TextVert, VAlign};
    let target = wordcraft_engine::cmd::objects::text_box_target(&app.session);
    let body = target.and_then(|(_, id)| app.session.doc.parts.get(&id).map(|p| p.body)).unwrap_or_default();
    let w = col_w(ui, 2);
    grid(ui, |ui| {
        wide_menu(ui, app, "textDirection", "Text Direction", "", w, |ui, app| {
            for (label, vert) in [
                ("Horizontal", TextVert::Horz),
                ("Rotate all text 90°", TextVert::Vert),
                ("Rotate all text 270°", TextVert::Vert270),
                ("Stacked", TextVert::Stacked),
            ] {
                mi_check(ui, app, label, body.vert == vert, "shape.textDirection", json!({"dir": vert.ooxml()}));
            }
        });
        wide_menu(ui, app, "alignText", "Align Text", "", w, |ui, app| {
            for (label, anchor) in [("Top", VAlign::Top), ("Middle", VAlign::Center), ("Bottom", VAlign::Bottom)] {
                mi_check(ui, app, label, body.anchor == anchor, "shape.alignText", json!({"anchor": wordcraft_doc::props::anchor_ooxml(anchor)}));
            }
        });
        if body.next.is_some() {
            wide(ui, app, "textBoxUnlink", "Break Link", "shape.breakLink", w);
        } else {
            let waiting = app.canvas.link_from.is_some();
            crate::widgets::pane_button(ui, app, "textBoxLink", "Create Link", "ui.linkTextBox", Some(json!({})), waiting, false, w);
        }
    });
}

/// The Chart pane (owner, 2026-11-19): the shared chart pane (`krub_icons::chart_pane`). Its
/// Chart sub-panel holds the type, the elements, the data, Size and Arrange (2026-12-22); Fill and
/// Line, Effects and Text format the part chosen in its list, through `chart.format`.
pub fn show_chart(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Chart") {
        close_pane(ui.ctx(), CHART_CLOSED);
        return;
    }
    let Some(chart) = wordcraft_engine::cmd::chart::selected_chart(&app.session) else { return };
    let theme = app.session.doc.settings.theme_colors.clone();
    let parts = chart_parts(&chart);
    locked_banner(app, ui);
    let locked = wordcraft_engine::cmd::objects::selection_locked(&app.session);
    egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("chart_pane_scroll").show(ui, |ui| {
        let mut host = ChartHost { app: &mut *app, theme: &theme, chart: &chart };
        let edits = krub_icons::chart_pane::show(ui, &parts, &chart.format, locked, &|s| tl!(s).to_string(), &mut host);
        for (part, e) in edits {
            let (key, value) = e.to_pair();
            crate::widgets::run_from_ribbon(app, "chart.format", json!({"part": krub_chart_format::part_id(part), "edit": key, "value": value}));
        }
    });
}

/// The parts of `c` for the pane's list: the chart and plot areas, the title and legend when
/// shown, the axes and gridlines of a chart with axes, then each series by name.
pub(crate) fn chart_parts(c: &wordcraft_doc::chart::ChartSpec) -> Vec<(krub_chart_format::Part, String)> {
    use krub_chart_format::Part;
    let mut v = vec![(Part::ChartArea, tl!("Chart Area").to_string()), (Part::PlotArea, tl!("Plot Area").to_string())];
    if c.title.is_some() {
        v.push((Part::Title, tl!("Chart Title").to_string()));
    }
    if c.legend.is_some() {
        v.push((Part::Legend, tl!("Legend").to_string()));
    }
    if !c.kind.is_round() {
        v.push((Part::CategoryAxis, tl!("Horizontal Axis").to_string()));
        v.push((Part::ValueAxis, tl!("Vertical Axis").to_string()));
        v.push((Part::Gridlines, tl!("Gridlines").to_string()));
    }
    for (i, s) in c.series.iter().enumerate().take(krub_chart_format::MAX_SERIES) {
        let name = if s.name.trim().is_empty() { crate::i18n::fmt(tl!("Series {n}"), &[("n", &(i + 1).to_string())]) } else { s.name.clone() };
        v.push((Part::Series(i), name));
    }
    v
}

struct ChartHost<'a> {
    app: &'a mut WordApp,
    theme: &'a [wordcraft_doc::Rgb],
    chart: &'a wordcraft_doc::chart::ChartSpec,
}

/// The six types with a tile, in `krub_icons::chart_pane::MAIN_TYPES`' order, then the others.
const CHART_MAIN: [ChartType; 6] = [ChartType::Column, ChartType::Bar, ChartType::Line, ChartType::Area, ChartType::Pie, ChartType::Doughnut];
const CHART_OTHERS: [(ChartType, &str); 3] =
    [(ChartType::ColumnStacked, "Stacked Column"), (ChartType::BarStacked, "Stacked Bar"), (ChartType::Scatter, "Scatter")];

impl krub_icons::chart_pane::Host for ChartHost<'_> {
    fn color(&mut self, ui: &mut Ui, key: &'static str, name: &str, current: Option<[u8; 3]>, enabled: bool) -> Option<[u8; 3]> {
        let was = current.map_or_else(|| "auto".to_string(), |c| wordcraft_doc::Rgb(c[0], c[1], c[2]).hex());
        let mut c = was.clone();
        ui.add_enabled_ui(enabled, |ui| named_color(ui, self.theme, &format!("chart.{key}"), name, &mut c, ("Automatic", "auto")));
        let picked = if c == was { None } else { wordcraft_doc::Rgb::parse(&c) };
        picked.map(|rgb| [rgb.0, rgb.1, rgb.2])
    }

    fn number(&mut self, ui: &mut Ui, n: krub_icons::shape_pane::Number) -> Option<f32> {
        let mut v = n.value;
        let field = crate::numfield::NumField::new(&mut v).range(n.range).speed(f64::from(n.speed)).max_decimals(2).suffix(n.suffix);
        let r = ui.add_enabled(n.enabled, field.pane(n.width, n.steps)).labelled_by(n.label);
        // A drag is one undo step.
        if r.changed() && r.dragged() && !r.drag_started() {
            self.app.session.join_next_undo();
        }
        r.changed().then_some(v)
    }

    fn chart(&mut self, ui: &mut Ui) {
        let locked = wordcraft_engine::cmd::objects::selection_locked(&self.app.session);
        ui.add_enabled_ui(!locked, |ui| {
            self.types(ui);
            section(ui, "Chart Elements", |ui| self.elements(ui));
            section(ui, "Data", |ui| {
                let w = col_w(ui, 2);
                wide(ui, self.app, "chartData", "Edit Data", "chart.editData", w);
            });
        });
        size_and_arrange(self.app, ui, self.theme);
    }
}

impl ChartHost<'_> {
    fn types(&mut self, ui: &mut Ui) {
        use krub_icons::chart_pane::{TypePick, Types, types};
        let kind = self.chart.kind;
        let others: Vec<(&str, String)> =
            CHART_OTHERS.iter().map(|(k, n)| (krub_icons::chart_icons::id_for(k.id(), "").unwrap_or(""), tl!(n).to_string())).collect();
        let t = Types {
            main: CHART_MAIN.iter().position(|k| *k == kind),
            others: &others,
            other: CHART_OTHERS.iter().position(|(k, _)| *k == kind),
            arrangements: &[],
            arrangement: None,
        };
        let picked = match types(ui, &t, &|s| tl!(s).to_string()) {
            Some(TypePick::Main(i)) => CHART_MAIN.get(i).copied(),
            Some(TypePick::Other(i)) => CHART_OTHERS.get(i).map(|(k, _)| *k),
            Some(TypePick::Arrangement(_)) | None => None,
        };
        if let Some(k) = picked {
            let _ = self.app.run("chart.type", json!({"type": k.id()}));
        }
    }

    /// Lists for the title, the legend and the data labels, each showing what the chart has.
    fn elements(&mut self, ui: &mut Ui) {
        use wordcraft_doc::chart::LegendPos;
        let c = self.chart;
        if let Some(on) = element(ui, "Chart Title", c.title.is_some(), &[(false, "None"), (true, "Above Chart")]) {
            let text = on.then(|| c.title.clone().unwrap_or_else(|| tl!("Chart Title").to_string()));
            let _ = self.app.run("chart.title", json!({"text": text}));
        }
        let places = [
            (None, "None"),
            (Some(LegendPos::Right), "Right"),
            (Some(LegendPos::Top), "Top"),
            (Some(LegendPos::Left), "Left"),
            (Some(LegendPos::Bottom), "Bottom"),
        ];
        if let Some(pos) = element(ui, "Legend", c.legend, &places) {
            let _ = self.app.run("chart.legend", json!({"pos": pos.map_or("none", LegendPos::id)}));
        }
        if let Some(on) = element(ui, "Data Labels", c.data_labels, &[(false, "None"), (true, "Show")]) {
            let _ = self.app.run("chart.dataLabels", json!({"on": on}));
        }
    }
}

/// A row with a list of what a chart element can be; the choice, when it is another one.
fn element<T: PartialEq + Copy>(ui: &mut Ui, label: &str, now: T, items: &[(T, &str)]) -> Option<T> {
    let list: Vec<kit::Choice<T>> = items.iter().map(|(v, n)| kit::Choice::new(*v, tl!(n))).collect();
    kit::row(ui, tl!(label), |ui, id, w| {
        let (r, picked) = kit::choose(ui, tl!(label), w, Some(now), "", &list);
        let _ = r.labelled_by(id);
        picked.filter(|v| *v != now)
    })
}

/// Size, Arrange (with Lock and Alt Text) and Text Wrap for a selected chart, as the Picture pane
/// has them. The box Keep ratio starts cleared: a chart is redrawn at any shape.
fn size_and_arrange(app: &mut WordApp, ui: &mut Ui, theme: &[wordcraft_doc::Rgb]) {
    use krub_icons::shape_pane::{Caps, Tab, Values, part};
    let unit = crate::options::unit();
    let k = unit.pt_per_unit();
    let ratio_key = egui::Id::new("chart_pane_keep_ratio");
    let keep = ui.data(|d| d.get_temp::<bool>(ratio_key)).unwrap_or(false);
    let (w0, h0) = wordcraft_engine::cmd::objects::selected(&app.session).and_then(|(_, o)| o.frame().map(|(w, h, _)| (w, h))).unwrap_or((0.0, 0.0));
    let v = Values {
        locked: wordcraft_engine::cmd::objects::selection_locked(&app.session),
        width: w0 / k,
        height: h0 / k,
        size_max: 2000.0 / k,
        keep_ratio: keep,
        ..Values::default()
    };
    let caps = Caps { arrange: true, ..Caps::default() };
    let mut host = Host { app: &mut *app, theme, now: None, unit };
    let edits = part(ui, &v, caps, &|s| tl!(s).to_string(), &mut host, Tab::SizePosition);
    run_size_edits(app, ui, edits, ratio_key, keep, k);
}

/// Runs the edits a picture's or chart's Size and Arrange sub-panel makes; sizes come in the
/// Options unit, `k` points each.
fn run_size_edits(app: &mut WordApp, ui: &Ui, edits: Vec<krub_icons::shape_pane::Edit>, ratio_key: egui::Id, keep: bool, k: f32) {
    use krub_icons::shape_pane::Edit;
    for e in edits {
        let (id, params) = match e {
            Edit::Width(v) => ("picture.size", json!({"width": v * k, "lockAspect": keep})),
            Edit::Height(v) => ("picture.size", json!({"height": v * k, "lockAspect": keep})),
            Edit::Rotation(deg) => ("arrange.rotation", json!({"degrees": deg})),
            Edit::Order(op) => (order_command(op), json!({})),
            Edit::KeepRatio(on) => {
                ui.data_mut(|d| d.insert_temp(ratio_key, on));
                continue;
            }
            _ => continue,
        };
        let _ = app.run(id, params);
    }
}

/// The gold line on top of an object's pane while it is locked, with its Unlock button (owner,
/// 2026-11-23). The pane's other buttons are greyed by `widgets::enabled`.
fn locked_banner(app: &mut WordApp, ui: &mut Ui) {
    if wordcraft_engine::cmd::objects::selection_locked(&app.session)
        && krub_icons::object_lock::pane_banner(ui, tl!("Locked: it can't be moved, resized or edited."), tl!("Unlock"))
    {
        let _ = app.run("shape.lock", json!({"locked": false}));
    }
}

/// The Lock button `w` wide: on (gold, closed padlock) while the object is locked.
fn lock_button(app: &mut WordApp, ui: &mut Ui, w: f32) {
    let locked = wordcraft_engine::cmd::objects::selection_locked(&app.session);
    let icon = if locked { "lock" } else { "unlock" };
    crate::widgets::pane_button(ui, app, icon, "Lock", "shape.lock", Some(json!({"locked": !locked})), locked, false, w);
}

/// The command of a stacking move from the shared pane (`krub_icons::shape_pane::Edit::Order`).
fn order_command(op: &str) -> &'static str {
    match op {
        "bringToFront" => "arrange.bringToFront",
        "bringForward" => "arrange.bringForward",
        "sendBackward" => "arrange.sendBackward",
        _ => "arrange.sendToBack",
    }
}

/// Picture › Size and Arrange › Arrange, after the stacking order: Rotate (with Flip), Align
/// (Word's menu, owner 2026-12-08) and Group.
fn arrange(app: &mut WordApp, ui: &mut Ui) {
    let w = col_w(ui, 2);
    grid(ui, |ui| {
        wide_menu(ui, app, "rotate", "Rotate", "arrange.rotate", w, rotate_items);
        wide_menu(ui, app, "align", "Align", "arrange.align", w, crate::ribbon::align_items);
        wide(ui, app, "group", "Group", "arrange.group", w);
        wide(ui, app, "ungroup", "Ungroup", "arrange.ungroup", w);
    });
}

/// The Picture pane shared by the three KrubOffice apps (`krub_icons::picture_pane`; owner,
/// 2026-12-22): Picture, Styles, and Size and Arrange.
pub fn show_picture(app: &mut WordApp, ui: &mut Ui) {
    use krub_icons::shape_pane::{Caps, Values};
    if crate::panes::header(ui, "Picture") {
        close_pane(ui.ctx(), PICTURE_CLOSED);
        return;
    }
    locked_banner(app, ui);
    let theme = app.session.doc.settings.theme_colors.clone();
    let unit = crate::options::unit();
    let k = unit.pt_per_unit();
    // A picture keeps its proportions unless the box is cleared.
    let ratio_key = egui::Id::new("picture_pane_keep_ratio");
    let keep = ui.data(|d| d.get_temp::<bool>(ratio_key)).unwrap_or(true);
    let (w0, h0, rotation) = wordcraft_engine::cmd::objects::selected(&app.session)
        .and_then(|(_, o)| o.frame().map(|(w, h, f)| (w, h, f.spin().deg)))
        .unwrap_or((0.0, 0.0, 0.0));
    let v = Values {
        locked: wordcraft_engine::cmd::objects::selection_locked(&app.session),
        width: w0 / k,
        height: h0 / k,
        size_max: 2000.0 / k,
        rotation,
        keep_ratio: keep,
        ..Values::default()
    };
    let caps = Caps { rotation: true, arrange: true, ..Caps::default() };
    egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("picture_pane_scroll").show(ui, |ui| {
        let mut host = Host { app: &mut *app, theme: &theme, now: None, unit };
        let edits = krub_icons::picture_pane::show(ui, &v, caps, true, &|s| tl!(s).to_string(), &mut host);
        run_size_edits(app, ui, edits, ratio_key, keep, k);
    });
}

/// Picture › Adjust: corrections, colour, icon colour and transparency, then Change and Reset, in
/// two even columns.
fn picture_adjust(app: &mut WordApp, ui: &mut Ui) {
    let w = col_w(ui, 2);
    grid(ui, |ui| {
        wide_menu(ui, app, "picCorrections", "Corrections", "picture.corrections", w, |ui, app| {
            for (l, b, c) in
                [("Brighter +20%", 20.0, 0.0), ("Darker −20%", -20.0, 0.0), ("More Contrast +20%", 0.0, 20.0), ("Less Contrast −20%", 0.0, -20.0)]
            {
                mi(ui, app, l, "picture.corrections", json!({"brightness": b, "contrast": c}));
            }
            ui.separator();
            mi(ui, app, "Sharpen", "picture.corrections", json!({"sharpen": 40.0}));
            mi(ui, app, "Soften", "picture.corrections", json!({"sharpen": -40.0}));
        });
        wide_menu(ui, app, "picColor", "Color", "picture.color", w, |ui, app| {
            for (l, v) in [("Full Saturation 100%", 100.0), ("Muted 50%", 50.0), ("Gray 0%", 0.0), ("Vivid 200%", 200.0)] {
                mi(ui, app, l, "picture.color", json!({"mode": "saturation", "saturation": v}));
            }
            ui.separator();
            mi(ui, app, "Grayscale", "picture.color", json!({"mode": "grayscale"}));
            mi(ui, app, "Sepia", "picture.color", json!({"mode": "sepia"}));
            mi(ui, app, "Washout", "picture.color", json!({"mode": "washout"}));
        });
        wide_menu(ui, app, "icons", "Icon Color", "picture.iconColor", w, |ui, app| {
            let theme = app.session.doc.settings.theme_colors.clone();
            crate::colors::menu(ui, app, &theme, Target::cmd("picture.iconColor"));
        });
        let transp_resp = crate::widgets::pane_button(ui, app, "picTransparency", "Transparency", "picture.transparency", None, false, true, w);
        if crate::widgets::menu_enabled(app, "picture.transparency") {
            egui::Popup::menu(&transp_resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(200.0);
                let (media, off) = match wordcraft_engine::cmd::objects::selected(&app.session) {
                    Some((pos, wordcraft_doc::para::InlineObject::Image { media, .. })) => (media, pos.off),
                    _ => (String::new(), 0),
                };
                let key = egui::Id::new(("picture_transparency", media.clone(), off));
                let buf_key = egui::Id::new(("picture_transparency_buf", media, off));
                for p in [0.0_f64, 15.0, 30.0, 50.0, 65.0, 80.0, 95.0] {
                    if kit::list_row(ui, &format!("{p:.0}%"), None, false).clicked() {
                        ui.data_mut(|d| {
                            d.insert_temp(key, p);
                            d.insert_temp(buf_key, format!("{p:.0}"));
                        });
                        let _ = app.run("picture.transparency", json!({"percent": p}));
                        ui.close();
                    }
                }
                ui.separator();
                let cur = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(0.0);
                let mut buf = ui.data(|d| d.get_temp::<String>(buf_key)).unwrap_or_else(|| format!("{cur:.0}"));
                let mut apply = false;
                ui.horizontal(|ui| {
                    ui.label(tl!("Custom:"));
                    let edit = krub_icons::kit::text_box(ui, buf_key.with("box"), tl!("Custom:"), "", &mut buf, 56.0);
                    ui.label("%");
                    if edit.changed() {
                        ui.data_mut(|d| d.insert_temp(buf_key, buf.clone()));
                    }
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        apply = true;
                    }
                    if kit::Pill::new(tl!("Apply")).centred().width(70.0).show(ui).clicked() {
                        apply = true;
                    }
                });
                if apply && let Ok(parsed) = buf.trim().trim_end_matches('%').trim().parse::<f64>() {
                    let clamped = parsed.clamp(0.0, 100.0);
                    ui.data_mut(|d| {
                        d.insert_temp(key, clamped);
                        d.insert_temp(buf_key, format!("{clamped:.0}"));
                    });
                    let _ = app.run("picture.transparency", json!({"percent": clamped}));
                    ui.close();
                }
            });
        }
        wide(ui, app, "picChange", "Change Picture", "ui.changePicture", w);
        wide(ui, app, "picReset", "Reset Picture", "picture.reset", w);
    });
}

/// The Compress choices, kept for the session: shared by the pane and the picture's right-click
/// menu.
fn compress_choice(ctx: &egui::Context) -> krub_icons::picture_pane::Compress {
    let (ppi, only_this, delete) = ctx.data(|d| d.get_temp(egui::Id::new("compress_pictures_opts"))).unwrap_or((220_u32, true, true));
    krub_icons::picture_pane::Compress { ppi, only_this, delete_cropped: Some(delete) }
}

fn keep_compress_choice(ctx: &egui::Context, c: krub_icons::picture_pane::Compress) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("compress_pictures_opts"), (c.ppi, c.only_this, c.delete_cropped.unwrap_or(true))));
}

/// Compresses as chosen and says in the status bar what it saved.
fn compress(app: &mut WordApp, c: krub_icons::picture_pane::Compress) {
    match app.run("picture.compress", json!({"ppi": c.ppi, "deleteCropped": c.delete_cropped.unwrap_or(true), "all": !c.only_this})) {
        Ok(r) => {
            let kb = |v: &serde_json::Value| v.as_u64().unwrap_or(0) / 1024;
            let msg = match r["pictures"].as_u64().unwrap_or(0) {
                0 => tl!("Pictures are already at or below that resolution").to_string(),
                n => crate::i18n::fmt(
                    tl!("Compressed {n} picture(s): {before} KB → {after} KB"),
                    &[("n", &n.to_string()), ("before", &kb(&r["before"]).to_string()), ("after", &kb(&r["after"]).to_string())],
                ),
            };
            app.status(msg);
        }
        Err(e) => app.status(e),
    }
}

/// The right-click menu's Compress Pictures: target resolution, selected picture or all pictures
/// in the document, and delete cropped areas.
pub(crate) fn compress_menu(app: &mut WordApp, ui: &mut Ui) {
    let mut c = compress_choice(ui.ctx());
    let mut delete = c.delete_cropped.unwrap_or(true);
    ui.label(egui::RichText::new(tl!("Compression options")).strong());
    kit::check(ui, &mut c.only_this, tl!("Apply only to this picture"));
    kit::check(ui, &mut delete, tl!("Delete cropped areas of pictures"));
    c.delete_cropped = Some(delete);
    ui.separator();
    ui.label(egui::RichText::new(tl!("Resolution")).strong());
    for (v, label) in [
        (330, tl!("HD (330 ppi): good quality for high-definition displays")),
        (220, tl!("Print (220 ppi): excellent quality on most printers and screens")),
        (150, tl!("Web (150 ppi): good for web pages and projectors")),
        (96, tl!("E-mail (96 ppi): minimise document size for sharing")),
    ] {
        if kit::radio(ui, c.ppi == v, label).clicked() {
            c.ppi = v;
        }
    }
    keep_compress_choice(ui.ctx(), c);
    ui.separator();
    if kit::Pill::new(tl!("Compress")).centred().show(ui).clicked() {
        compress(app, c);
        ui.close();
    }
}

impl Host<'_> {
    /// Picture › Crop: Crop on the page and Reset Crop, then each side's crop.
    fn picture_crop(&mut self, ui: &mut Ui) {
        use krub_icons::picture_pane::CropEdit;
        use krub_icons::shape_pane::Host as _;
        let crop0 = match wordcraft_engine::cmd::objects::selected(&self.app.session) {
            Some((_, wordcraft_doc::para::InlineObject::Image { crop, .. })) => crop,
            _ => [0.0; 4],
        };
        let cropping = crate::crop::active(self.app).is_some();
        let sides = crop0.map(|c| c * 100.0);
        let edit = krub_icons::picture_pane::crop(
            ui,
            &|s| tl!(s).to_string(),
            sides,
            100.0 * (1.0 - wordcraft_geom::MIN_CROP_VISIBLE),
            cropping,
            &mut |ui, n| self.number(ui, n),
        );
        match edit {
            Some(CropEdit::Mode) => {
                let _ = self.app.run("ui.crop", json!({}));
            }
            Some(CropEdit::Reset) => {
                let _ = self.app.run("picture.crop", json!({"left": 0.0, "top": 0.0, "right": 0.0, "bottom": 0.0, "keepScale": true}));
            }
            Some(CropEdit::Side(i, v)) => {
                let mut c = crop0;
                if let Some(side) = c.get_mut(i) {
                    *side = v / 100.0;
                }
                // The side just set stops where the opposite one leaves off.
                let other = c.get((i + 2) % 4).copied().unwrap_or(0.0);
                if let Some(side) = c.get_mut(i) {
                    *side = side.min(1.0 - other - wordcraft_geom::MIN_CROP_VISIBLE).max(0.0);
                }
                let _ = self.app.run("picture.crop", json!({"left": c[0], "top": c[1], "right": c[2], "bottom": c[3], "keepScale": true}));
            }
            None => {}
        }
    }
}

/// Keeps the Diagram pane's sub-panel and the engine's Text Pane flag (`smartArt.textPane`, which
/// scripts use too) the same: the command opens the pane at Text, or goes back to the layouts.
/// Runs before the panes, and again after them (`shown`: whether the Diagram pane was drawn).
pub(crate) fn follow_text_pane(app: &mut WordApp, ctx: &egui::Context, shown: Option<bool>) {
    use krub_icons::diagram_pane::{Tab, set_tab};
    let seen_id = egui::Id::new("smart_art_text_seen");
    let seen = ctx.data(|d| d.get_temp::<bool>(seen_id)).unwrap_or(false);
    let flag = app.session.view.smart_art_pane;
    match shown {
        None if flag != seen && crate::ribbon::has_smart_art_selected(&app.session) => {
            set_tab(ctx, if flag { Tab::Text } else { Tab::Layout });
            if flag {
                ctx.data_mut(|d| d.remove::<bool>(egui::Id::new(SMART_ART_CLOSED)));
                crate::panes::set_right_collapsed(ctx, false);
            }
            ctx.data_mut(|d| d.insert_temp(seen_id, flag));
        }
        // Closed: the next command opens it again.
        Some(false) if seen => {
            app.session.view.smart_art_pane = false;
            ctx.data_mut(|d| d.insert_temp(seen_id, false));
        }
        _ => {}
    }
}

/// The Diagram pane (owner, 2026-12-22): Layout and Style, and Text, the former SmartArt Text Pane
/// ([`krub_icons::diagram_pane`], shared with PhutKrub).
pub fn show_smart_art(app: &mut WordApp, ui: &mut Ui) {
    use krub_icons::diagram_pane::{Tab, tabs};
    if crate::panes::header(ui, "Diagram") {
        close_pane(ui.ctx(), SMART_ART_CLOSED);
        return;
    }
    let Some(g) = wordcraft_engine::cmd::smart_art::selected_smart_art(&app.session) else { return };
    locked_banner(app, ui);
    let tab = tabs(ui, &|s| tl!(s).to_string());
    let text = tab == Tab::Text;
    app.session.view.smart_art_pane = text;
    ui.data_mut(|d| d.insert_temp(egui::Id::new("smart_art_text_seen"), text));
    egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("smart_art_pane_scroll", text)).show(ui, |ui| match tab {
        Tab::Layout => crate::dialogs_smart_art::layout_tab(app, ui, &g),
        Tab::Text => crate::dialogs_smart_art::text_tab(app, ui, &g),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use wordcraft_engine::Session;

    fn window(app: WordApp) -> egui_kittest::Harness<'static, WordApp> {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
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

    /// A selected shape opens the Shape pane and a selected chart the Chart pane, in place of the
    /// Shape Format and Chart Design tabs; each closes when the selection moves on.
    #[test]
    fn shapes_and_charts_open_their_panes() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.shape", json!({"kind": "rectangle"})).unwrap();
        let mut h = window(app);
        assert!(h.query_by_label("Size and Arrange").is_some(), "the Shape pane is open");
        let tabs = crate::ribbon::contextual_tabs(&h.state().session);
        assert!(!tabs.contains(&"Shape Format"), "{tabs:?}");
        h.state_mut().run("select.collapse", json!({"end": true})).unwrap();
        h.state_mut().run("text.insert", json!({"text": "x"})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Size and Arrange").is_none(), "closed with nothing selected");
        h.state_mut().run("insert.chart", json!({"type": "column"})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Chart Elements").is_some(), "the Chart pane is open");
        assert!(!crate::ribbon::contextual_tabs(&h.state().session).contains(&"Chart Design"));
        // The type, its elements, Size and Arrange are all there; a type picked keeps the data.
        let chart = |h: &egui_kittest::Harness<'static, WordApp>| wordcraft_engine::cmd::chart::selected_chart(&h.state().session).unwrap();
        let before = chart(&h);
        for label in ["Chart type", "Data", "Size", "Arrange", "Lock"] {
            assert!(h.query_by_label(label).is_some(), "{label}");
        }
        h.get_by_label("Pie").click();
        h.run_steps(3);
        assert_eq!((chart(&h).kind, &chart(&h).series), (ChartType::Pie, &before.series));
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Legend").click();
        h.run_steps(3);
        h.get_by_label("Left").click();
        h.run_steps(3);
        assert_eq!(chart(&h).legend, Some(wordcraft_doc::chart::LegendPos::Left));
        close_pane(&h.ctx, CHART_CLOSED);
        h.run_steps(3);
        assert!(h.query_by_label("Chart Elements").is_none(), "its × closes it");
    }

    /// A caret beside an in-line shape or picture, with nothing selected, shows the Text pane,
    /// not the object's pane; selecting the object again brings its pane back (owner, 2026-12-01).
    #[test]
    fn a_caret_beside_an_object_keeps_the_text_pane() {
        let picture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/khiankrub-192.png");
        for (insert, params, label) in
            [("insert.shape", json!({"kind": "rectangle"}), "Size and Arrange"), ("insert.picture", json!({"path": picture}), "Reset Crop")]
        {
            let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
            app.run(insert, params).unwrap();
            let object = app.session.sel.clone();
            let mut h = window(app);
            assert!(h.query_by_label(label).is_some(), "{insert}: its pane is open while it is selected");
            for end in [true, false] {
                h.state_mut().session.sel = object.clone();
                h.state_mut().run("select.collapse", json!({"end": end})).unwrap();
                h.run_steps(3);
                assert!(h.query_by_label(label).is_none(), "{insert}: a caret {} it shows the Text pane", if end { "after" } else { "before" });
                assert_eq!(crate::panes::right_active(&h.ctx), Some("text"), "{insert}");
            }
            h.state_mut().session.sel = object;
            h.run_steps(3);
            assert!(h.query_by_label(label).is_some(), "{insert}: selecting it again opens its pane");
        }
    }

    /// A new text box, with the caret in its text, opens the Shape pane; the pane works on the
    /// box, and the caret stays in its text (owner, 2026-11-28).
    #[test]
    fn a_text_box_being_typed_in_opens_the_shape_pane() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("text.insert", json!({"text": "Some text"})).unwrap();
        app.run("insert.textBox", json!({"text": "Label"})).unwrap();
        assert!(app.session.sel.is_collapsed() && wordcraft_engine::cmd::objects::selected(&app.session).is_none(), "the caret is in the box");
        let mut h = window(app);
        assert!(h.query_by_label("Size and Arrange").is_some(), "the Shape pane is open");
        let caret = h.state().session.sel.clone();
        assert!(matches!(caret.focus.story, wordcraft_doc::StoryRef::Part(_)), "the caret is still in the box: {caret:?}");
        // What the pane runs reaches the box, and the caret comes back to its text.
        let boxed = editing_text_box(h.state()).expect("editing a text box");
        let state = h.state_mut();
        let was = std::mem::replace(&mut state.session.sel, boxed);
        state.run("shape.fill", json!({"color": "4472C4"})).unwrap();
        state.session.sel = was;
        h.run_steps(3);
        let (pos, _) = wordcraft_engine::cmd::objects::text_box_target(&h.state().session).unwrap();
        let o = h.state().session.doc.para_at(&pos).unwrap().object_at(pos.off).unwrap().clone();
        assert!(matches!(o, wordcraft_doc::para::InlineObject::Shape { fill: Some(c), .. } if c.hex() == "4472C4"), "{o:?}");
        assert_eq!(h.state().session.sel, caret, "the caret stays in the text box");
        // Leaving the box closes the pane.
        h.state_mut().session.sel = wordcraft_engine::Selection::caret(wordcraft_doc::Pos::body(0, 2));
        h.run_steps(3);
        assert!(h.query_by_label("Size and Arrange").is_none(), "closed once the caret leaves the box");
    }

    /// A selected picture opens the Picture pane and a SmartArt graphic the SmartArt pane, in
    /// place of the Picture Format and SmartArt Design tabs.
    #[test]
    fn pictures_and_smart_art_open_their_panes() {
        let picture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/khiankrub-192.png");
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.picture", json!({"path": picture})).unwrap();
        let mut h = window(app);
        assert!(h.query_by_label("Reset Crop").is_some(), "the Picture pane is open");
        assert!(!crate::ribbon::contextual_tabs(&h.state().session).contains(&"Picture Format"));
        h.state_mut().run("select.collapse", json!({"end": true})).unwrap();
        h.state_mut().run("text.insert", json!({"text": "x"})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Reset Crop").is_none(), "closed with nothing selected");
        h.state_mut().run("insert.smartArt", json!({"layout": "process"})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Layout and Style").is_some(), "the Diagram pane is open");
        assert!(!crate::ribbon::contextual_tabs(&h.state().session).contains(&"SmartArt Design"));
        // A layout tile in the pane changes the layout.
        h.get_by_label("More Layouts").click();
        h.run_steps(3);
        h.get_by_label(tl!(wordcraft_doc::smart_art::SmartArtLayout::Cycle.label())).click();
        h.run_steps(3);
        let g = wordcraft_engine::cmd::smart_art::selected_smart_art(&h.state().session).unwrap();
        assert_eq!(g.layout, wordcraft_doc::smart_art::SmartArtLayout::Cycle);
    }

    /// The Picture pane sets its buttons and boxes in even grids (owner, 2026-11-22): Adjust in two
    /// columns, the crop boxes two to a row, Size's boxes in one line, all inside the pane, in
    /// each of its three sub-panels (owner, 2026-12-22).
    #[test]
    fn the_picture_pane_sits_in_even_grids() {
        let picture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/khiankrub-192.png");
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.picture", json!({"path": picture})).unwrap();
        let mut h = window(app);
        type H<'a> = egui_kittest::Harness<'a, WordApp>;
        let rect = |h: &H, l: &str| h.get_by_label(tl!(l)).rect();
        let even = |h: &H, rows: &[[&str; 2]]| {
            let first = rows[0].map(|l| rect(h, l));
            for row in rows {
                let r = row.map(|l| rect(h, l));
                assert!((r[0].top() - r[1].top()).abs() < 0.5, "{row:?} are one row");
                for (a, b) in r.iter().zip(&first) {
                    assert!((a.left() - b.left()).abs() < 0.5 && (a.width() - b.width()).abs() < 0.5, "{row:?} line up");
                }
            }
        };
        let inside = |h: &H, labels: &[&str]| {
            let dock = crate::panes::pane_rect(&h.ctx, "right_dock").unwrap();
            for l in labels {
                let r = rect(h, l);
                assert!(r.left() >= dock.left() && r.right() <= dock.right() + 0.5, "{l} at {r:?} is outside the pane {dock:?}");
            }
        };
        even(&h, &[["Corrections", "Color"], ["Icon Color", "Transparency"], ["Change Picture", "Reset Picture"]]);
        even(&h, &[["Left", "Right"], ["Top", "Bottom"]]);
        inside(&h, &["Reset Picture", "Reset Crop", "Apply only to this picture", "Delete cropped areas of pictures"]);
        h.get_by_label(tl!("Styles")).click();
        h.run_steps(3);
        let styles = ["Simple Frame", "Thick Frame", "Rounded"].map(|l| rect(&h, l));
        assert!(styles.iter().all(|r| (r.top() - styles[0].top()).abs() < 0.5 && (r.width() - styles[0].width()).abs() < 0.5), "one row of tiles");
        inside(&h, &["Rounded", "Soft Edge", "Thick"]);
        h.get_by_label(tl!("Size and Arrange")).click();
        h.run_steps(3);
        even(
            &h,
            &[
                ["Bring to Front", "Bring Forward"],
                ["Send to Back", "Send Backward"],
                ["Rotate", "Align"],
                ["Group", "Ungroup"],
                ["Lock", "Alt Text"],
            ],
        );
        even(&h, &[["Position", "Wrap Text"]]);
        inside(&h, &["Bring Forward", "Group", "Alt Text", "Wrap Text"]);
    }

    /// Every width of the picture's border uses the colour chosen beside it, and the styles and
    /// the crop boxes run their commands.
    #[test]
    fn the_picture_pane_runs_its_commands() {
        let picture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/khiankrub-192.png");
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.picture", json!({"path": picture})).unwrap();
        let mut h = window(app);
        let now = |h: &egui_kittest::Harness<WordApp>| match wordcraft_engine::cmd::objects::selected(&h.state().session) {
            Some((_, wordcraft_doc::para::InlineObject::Image { media, crop, w, h, .. })) => (media, crop, w, h),
            o => panic!("a picture is selected: {o:?}"),
        };
        let before = now(&h);
        h.get_by_label(tl!("Styles")).click();
        h.run_steps(3);
        h.get_by_label(tl!("Rounded")).click();
        h.run_steps(3);
        let styled = now(&h);
        assert_ne!(styled.0, before.0, "a style changes the picture");
        h.get_by_label(tl!("Thick")).click();
        h.run_steps(3);
        assert_ne!(now(&h).0, styled.0, "a border is drawn on it");
        h.get_by_label(tl!("Picture")).click();
        h.run_steps(3);
        // A crop box trims the picture without squeezing it, and Reset Crop brings its size back.
        let whole = now(&h);
        // The first pair of boxes is Left and Right: the leftmost step up on that row is Left's.
        let up = tl!("Increase").to_string();
        let first = |n: &egui_kittest::Node| (n.rect().top().round() as i32, n.rect().left() as i32);
        h.get_all_by_label(&up).min_by_key(first).unwrap().click();
        h.run_steps(3);
        let cropped = now(&h);
        let c = cropped.1[0];
        assert!(c > 0.0, "the step crops: {:?}", cropped.1);
        assert!((cropped.2 - whole.2 * (1.0 - c)).abs() < 0.1 && cropped.3 == whole.3, "{cropped:?}");
        h.get_by_label(tl!("Reset Crop")).click();
        h.run_steps(3);
        assert_eq!(now(&h).1, [0.0; 4]);
        assert!((now(&h).2 - whole.2).abs() < 0.1 && (now(&h).3 - whole.3).abs() < 0.1, "the size is back");
    }

    /// The Shape pane's WordArt buttons stay a two-by-two grid however long their names run
    /// (owner, 2026-11-22: a long Thai name widened its button and pushed the row out of line).
    #[test]
    fn shape_pane_buttons_keep_their_grid() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.shape", json!({"kind": "rectangle"})).unwrap();
        let h = window(app);
        let rect = |l: &str| h.get_by_label(tl!(l)).rect();
        let (a, b, c, d) = (rect("Styles"), rect("Text Fill"), rect("Text Outline"), rect("Text Effects"));
        for x in [b, c, d] {
            assert!((x.width() - a.width()).abs() < 0.5, "one width");
        }
        assert!((a.top() - b.top()).abs() < 0.5 && (c.top() - d.top()).abs() < 0.5, "two rows");
        assert!((a.left() - c.left()).abs() < 0.5 && (b.left() - d.left()).abs() < 0.5, "two columns");
    }

    #[test]
    fn object_pane_odd_grid_buttons_match_column_width() {
        let check = |h: &egui_kittest::Harness<WordApp>, a: &str, b: &str, c: &str| {
            let ra = h.get_by_label(tl!(a)).rect();
            let rb = h.get_by_label(tl!(b)).rect();
            let rc = h.get_by_label(tl!(c)).rect();
            assert!((ra.width() - rb.width()).abs() < 0.5, "{a} vs {b}");
            assert!((rc.width() - ra.width()).abs() < 0.5 && (rc.left() - ra.left()).abs() < 0.5, "{c} matches {a}");
        };
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.shape", json!({"kind": "rectangle"})).unwrap();
        let mut h = window(app);
        h.get_by_label(tl!("Size and Arrange")).click();
        h.run_steps(2);
        check(&h, "Position", "Wrap Text", "Position");
        h.get_by_label(tl!("Fill and Line")).click();
        h.run_steps(2);
        check(&h, "Text Direction", "Align Text", "Create Link");
        h.state_mut().run("select.collapse", json!({"end": true})).unwrap();
        h.state_mut().run("insert.chart", json!({"type": "column"})).unwrap();
        h.run_steps(3);
        check(&h, "Position", "Wrap Text", "Edit Data");
        h.state_mut().run("select.collapse", json!({"end": true})).unwrap();
        h.state_mut().run("insert.smartArt", json!({"layout": "process"})).unwrap();
        h.run_steps(3);
        let [a, b] = ["Reset Graphic", "Lock"].map(|l| h.get_by_label(tl!(l)).rect());
        assert!((a.width() - b.width()).abs() < 0.5 && (a.top() - b.top()).abs() < 0.5, "one row of two: {a:?} {b:?}");
    }
}
