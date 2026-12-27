//! PhutKrub's own rows of the Shape pane (the former Format Shape pane, folded into it by the
//! owner's decision of 2026-12-22): every kind of fill, the outline's details, the fine tuning of
//! the effects, 3-D, the text box and the rest of size and position.

use std::ops::RangeInclusive;

use deckcraft_model::Shape;
use deckcraft_model::style::Effects;
use egui::Ui;
use krub_icons::kit;
use serde_json::json;

use super::rows::{check, choice, color, command, line_choice, menu, number, section, shown};
use super::{Fill, ShapeKind, SlideApp, cref_param, effect_presets, run, scheme};

/// Percent transparency (0 = opaque) of a solid fill, the same number `shape.fill`'s
/// `transparency` parameter writes as an alpha transform. Anything else (no fill, a
/// gradient, a picture, a pattern) is 0.
pub(super) fn solid_fill_transparency_percent(fill: Option<&Fill>) -> f32 {
    let Some(Fill::Solid { color }) = fill else {
        return 0.0;
    };
    ((1.0 - color.alpha()) * 100.0) as f32
}

/// Fraction to pass to `shape.fill` when the slider moved. An unchanged value (a focus
/// loss, or switching to another shape) is `None`, so the pane does not rewrite the fill.
pub(super) fn fill_transparency_to_apply(shown_percent: f32, seed_percent: f32) -> Option<f64> {
    if !shown_percent.is_finite() {
        return None;
    }
    let shown = shown_percent.clamp(0.0, 100.0);
    if (shown - seed_percent).abs() <= 0.01 {
        return None;
    }
    Some(f64::from(shown) / 100.0)
}

/// A group keeps no slide background fill of its own. It shows Slide background fill when every
/// shape or text box in it has one, including when the group keeps a fill that a picture in it uses.
fn members_have_background_fill(sh: &Shape) -> bool {
    if !matches!(sh.kind, ShapeKind::Group { .. }) {
        return false;
    }
    let (mut any, mut all) = (false, true);
    deckcraft_model::walk(sh.children(), &mut |m, _| {
        if matches!(m.kind, ShapeKind::Shape) {
            any = true;
            all &= m.fill == Some(Fill::Background);
        }
    });
    any && all
}

/// Only a shape or text box saves a slide background fill. A group offers it when it holds one.
fn selection_takes_background_fill(app: &SlideApp) -> bool {
    let mut ok = false;
    if let Some(st) = app.session.active() {
        for s in st.selected_shapes() {
            deckcraft_model::walk(std::slice::from_ref(s), &mut |m, _| ok |= matches!(m.kind, ShapeKind::Shape));
        }
    }
    ok
}

/// Asks for a picture file and makes it the selected shapes' fill.
fn pick_fill_picture(app: &mut SlideApp) {
    if let Some(pick) = app.services.pick_open.as_mut()
        && let Some(path) = pick("picture")
        && let Some(Ok(bytes)) = app.services.read.as_ref().map(|r| r(&path))
    {
        run(app, "shape.fill", json!({"picture": deckcraft_engine::cmd::base64_encode(&bytes)}));
    }
}

// ---------- Fill ----------

/// The kinds of fill, in the list's order.
const FILLS: [(&str, &str); 7] = [
    ("No fill", "none"),
    ("Solid fill", "solid"),
    ("Gradient fill", "gradient"),
    ("Picture or texture fill", "picture"),
    ("Pattern fill", "pattern"),
    ("Slide background fill", "background"),
    ("Automatic", "auto"),
];

/// The Fill section's rows: the kind of fill in one list, then the rows of that kind.
pub(super) fn fill(app: &mut SlideApp, ui: &mut Ui, sh: &Shape, automatic: Option<egui::Color32>) {
    let members_background = members_have_background_fill(sh);
    let kind = match &sh.fill {
        _ if members_background => "background",
        Some(Fill::None) => "none",
        Some(Fill::Solid { .. }) => "solid",
        Some(Fill::Gradient(_)) => "gradient",
        Some(Fill::Picture(_)) => "picture",
        Some(Fill::Pattern(_)) => "pattern",
        Some(Fill::Background) => "background",
        _ => "auto",
    };
    let background_ok = selection_takes_background_fill(app);
    let kinds: Vec<(&str, &str)> = FILLS.into_iter().filter(|(_, k)| *k != "background" || background_ok).collect();
    match choice(ui, "Fill type", kind, &kinds) {
        Some("none") => run(app, "shape.fill", json!({"none": true})),
        Some("solid") => run(app, "shape.fill", json!({"color": "accent1"})),
        Some("gradient") => {
            let stops = json!([[0, "accent1"], [1, {"scheme": "accent1", "lumMod": 50000}]]);
            run(app, "shape.fill", json!({"gradient": {"stops": stops, "angle": 90}}));
        }
        Some("pattern") => run(app, "shape.fill", json!({"pattern": {"preset": "pct25", "fg": "accent1", "bg": "bg1"}})),
        Some("picture") => pick_fill_picture(app),
        Some("background") => run(app, "shape.fill", json!({"background": true})),
        Some(_) => run(app, "shape.fill", json!({"reset": true})),
        None => {}
    }
    let sc = scheme(app);
    // The colour sets a solid fill, so it shows only for a solid or automatic one. A gradient takes
    // its colours from its stops, and a pattern from its Foreground and Background.
    if matches!(kind, "solid" | "auto") {
        let now = match &sh.fill {
            Some(Fill::Solid { color }) => Some(shown(color, &sc)),
            _ => automatic,
        };
        if let Some(c) = color(ui, "Color", "Fill color", now, &sc, Some("No Fill")) {
            set_fill_color(app, c.as_ref());
        }
    }
    // `shape.fill {transparency}` changes a solid fill (an automatic one through its effective
    // colour) and a picture fill; a gradient has a transparency per stop.
    if !members_background && matches!(sh.fill, None | Some(Fill::Solid { .. } | Fill::Picture(_))) {
        let seed = match &sh.fill {
            Some(Fill::Picture(pf)) => ((1.0 - pf.alpha.unwrap_or(1.0)) * 100.0) as f32,
            fill => solid_fill_transparency_percent(fill.as_ref()),
        };
        if let Some(t) = number(ui, "Transparency", f64::from(seed), 0.0..=100.0, 1.0, "%").and_then(|v| fill_transparency_to_apply(v as f32, seed)) {
            run(app, "shape.fill", json!({"transparency": t}));
        }
    }
    // A group that keeps a fill for its pictures shows no editor for that fill while its shapes
    // have the slide background fill.
    match sh.fill.as_ref().filter(|_| !members_background) {
        Some(Fill::Picture(pf)) => picture_fill_options(app, ui, pf),
        Some(Fill::Gradient(g)) => {
            if let Some(ng) = crate::fillui::gradient_editor(ui, "shape-grad", g, &sc) {
                run(app, "shape.fill", json!({"gradient": crate::fillui::gradient_json(&ng)}));
            }
            if let Some(rot) = check(ui, "Rotate with shape", g.rotate_with_shape) {
                let ng = deckcraft_model::style::Gradient { rotate_with_shape: rot, ..g.clone() };
                run(app, "shape.fill", json!({"gradient": crate::fillui::gradient_json(&ng)}));
            }
        }
        Some(Fill::Pattern(pt)) => {
            if let Some(np) = crate::fillui::pattern_editor(ui, pt, &sc) {
                run(app, "shape.fill", json!({"pattern": crate::fillui::pattern_json(&np)}));
            }
        }
        _ => {}
    }
}

/// Fill with `color` (`None`: no fill), and remember it for Last Fill.
fn set_fill_color(app: &mut SlideApp, color: Option<&deckcraft_model::ColorRef>) {
    match color {
        Some(c) => {
            app.last_fill = cref_param(c);
            run(app, "shape.fill", json!({"color": cref_param(c)}));
        }
        None => run(app, "shape.fill", json!({"none": true})),
    }
}

/// A picture or texture fill: its picture, tiling, offsets and turning with the shape.
fn picture_fill_options(app: &mut SlideApp, ui: &mut Ui, pf: &deckcraft_model::style::PictureFill) {
    let insert = kit::row(ui, tl!("Picture source"), |ui, _, w| kit::Pill::new(tl!("Insert…")).icon("picture").width(w).show(ui).clicked());
    if insert {
        pick_fill_picture(app);
    }
    picture_props(app, ui, pf, "shape.fill");
    if let Some(rot) = check(ui, "Rotate with shape", !pf.upright) {
        run(app, "shape.fill", json!({"pictureProps": {"rotateWithShape": rot}}));
    }
}

/// How a picture fills a shape or a slide: tiled, with the tiles' offsets, scale, alignment and
/// mirroring, or stretched, with its offsets. `cmd` takes them as `pictureProps`.
pub(super) fn picture_props(app: &mut SlideApp, ui: &mut Ui, pf: &deckcraft_model::style::PictureFill, cmd: &str) {
    use deckcraft_model::style::PictureMode;
    let set = |app: &mut SlideApp, key: &str, v: serde_json::Value| run(app, cmd, json!({"pictureProps": {key: v}}));
    if let Some(tile) = check(ui, "Tile picture as texture", matches!(pf.mode, PictureMode::Tile { .. })) {
        set(app, "tile", json!(tile));
    }
    match &pf.mode {
        PictureMode::Tile { tx, ty, sx, sy, flip, align } => {
            for (label, value, step, suffix, key, scale) in [
                ("Offset X", *tx, 1.0, " pt", "offsetX", 1.0),
                ("Offset Y", *ty, 1.0, " pt", "offsetY", 1.0),
                ("Scale X", sx * 100.0, 5.0, "%", "scaleX", 0.01),
                ("Scale Y", sy * 100.0, 5.0, "%", "scaleY", 0.01),
            ] {
                if let Some(v) = number(ui, label, value, -100_000.0..=100_000.0, step, suffix) {
                    set(app, key, json!(v * scale));
                }
            }
            let aligns = [
                ("Top left", "tl"),
                ("Top", "t"),
                ("Top right", "tr"),
                ("Left", "l"),
                ("Center", "ctr"),
                ("Right", "r"),
                ("Bottom left", "bl"),
                ("Bottom", "b"),
                ("Bottom right", "br"),
            ];
            if let Some(v) = choice(ui, "Alignment", align, &aligns) {
                set(app, "align", json!(v));
            }
            let mirrors = [("None", "none"), ("Horizontal", "x"), ("Vertical", "y"), ("Both", "xy")];
            if let Some(v) = choice(ui, "Mirror type", flip, &mirrors) {
                set(app, "mirror", json!(v));
            }
        }
        PictureMode::Stretch { fill_rect } => {
            for (i, label) in ["Offset left", "Offset top", "Offset right", "Offset bottom"].into_iter().enumerate() {
                let Some(side) = fill_rect.get(i) else { continue };
                if let Some(v) = number(ui, label, side * 100.0, -1000.0..=1000.0, 1.0, "%") {
                    let mut rect = *fill_rect;
                    if let Some(r) = rect.get_mut(i) {
                        *r = v / 100.0;
                    }
                    set(app, "stretch", json!(rect));
                }
            }
        }
    }
}

// ---------- Line ----------

/// The rest of the outline: automatic, compound, cap and join types, and the begin and end arrows
/// with their sizes.
pub(super) fn line_details(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    use deckcraft_model::style::{Compound, LineCap, LineJoin};
    use krub_icons::line_style::Look;
    let l = sh.line.clone().unwrap_or_default();
    let set = |app: &mut SlideApp, key: &str, v: Option<&str>| {
        if let Some(v) = v {
            run(app, "shape.line", json!({key: v}));
        }
    };
    let compound = match l.compound.unwrap_or_default() {
        Compound::Single => "single",
        Compound::Double => "double",
        Compound::ThickThin => "thickThin",
        Compound::ThinThick => "thinThick",
        Compound::Triple => "triple",
    };
    let v = line_choice(
        ui,
        "Compound type",
        compound,
        &[
            ("Single", "single", Some(Look::Solid)),
            ("Double", "double", Some(Look::Double)),
            ("Thick Thin", "thickThin", Some(Look::ThickThin)),
            ("Thin Thick", "thinThick", Some(Look::ThinThick)),
            ("Triple", "triple", Some(Look::ThickBetweenThin)),
        ],
    );
    set(app, "compound", v);
    let cap = match l.cap.unwrap_or_default() {
        LineCap::Flat => "flat",
        LineCap::Round => "round",
        LineCap::Square => "square",
    };
    let v = choice(ui, "Cap type", cap, &[("Flat", "flat"), ("Round", "round"), ("Square", "square")]);
    set(app, "cap", v);
    let join = match l.join.unwrap_or_default() {
        LineJoin::Round => "round",
        LineJoin::Bevel => "bevel",
        LineJoin::Miter => "miter",
    };
    let v = choice(ui, "Join type", join, &[("Round", "round"), ("Bevel", "bevel"), ("Miter", "miter")]);
    set(app, "join", v);
    let arrows = [("None", "none"), ("Arrow", "triangle"), ("Open Arrow", "arrow"), ("Stealth", "stealth"), ("Diamond", "diamond"), ("Oval", "oval")];
    let sizes = [("Small", "sm"), ("Medium", "med"), ("Large", "lg")];
    for (label, key, size_label, size_key, end) in
        [("Begin arrow", "head", "Begin size", "headSize", &l.head), ("End arrow", "tail", "End size", "tailSize", &l.tail)]
    {
        let v = choice(ui, label, end.as_ref().map_or("none", |e| e.kind.as_str()), &arrows);
        set(app, key, v);
        if let Some(e) = end {
            let v = choice(ui, size_label, &e.w, &sizes);
            set(app, size_key, v);
        }
    }
    if kit::Pill::new(tl!("Automatic line")).icon("reset-picture").on(sh.line.is_none()).centred().show(ui).clicked() {
        run(app, "shape.line", json!({"reset": true}));
    }
}

// ---------- Effects ----------

/// Rows of numbers of one effect: `(label, value, range, unit, property, scale)`; a change runs
/// `shape.effects` with `{key: {property: value × scale}}`.
type FxRow<'a> = (&'a str, f64, RangeInclusive<f64>, &'a str, &'a str, f64);

fn fx_rows(app: &mut SlideApp, ui: &mut Ui, key: &str, rows: &[FxRow]) {
    for (label, value, range, suffix, prop, scale) in rows {
        // Shown whole: a transparency kept as 0.45 reads back as 55.000000000000007 %.
        if let Some(v) = number(ui, label, (value * 100.0).round() / 100.0, range.clone(), 1.0, suffix) {
            run(app, "shape.effects", json!({key: {*prop: v * scale}}));
        }
    }
}

/// Under the shadow tiles, once there is a shadow: its colour, transparency, size, blur, angle and
/// distance.
pub(super) fn shadow_details(app: &mut SlideApp, ui: &mut Ui, fx: &Effects) {
    let Some(sw) = fx.inner_shadow.as_ref().or(fx.outer_shadow.as_ref()) else { return };
    let sc = scheme(app);
    if let Some(c) = color(ui, "Color", "Shadow color", Some(shown(&sw.color, &sc)), &sc, None) {
        run(app, "shape.effects", json!({"shadowProps": {"color": c.as_ref().map(cref_param)}}));
    }
    fx_rows(
        app,
        ui,
        "shadowProps",
        &[
            ("Transparency", (1.0 - sw.color.alpha()) * 100.0, 0.0..=100.0, "%", "transparency", 0.01),
            ("Size", sw.sx * 100.0, 1.0..=200.0, "%", "size", 0.01),
            ("Blur", sw.blur, 0.0..=100.0, " pt", "blur", 1.0),
            ("Angle", sw.dir, 0.0..=359.0, "°", "dir", 1.0),
            ("Distance", sw.dist, 0.0..=200.0, " pt", "dist", 1.0),
        ],
    );
}

/// Preset radii as a joined strip, the current one gold: `(shown, name, radius)`.
fn radius_strip(ui: &mut Ui, key: &str, current: f64, items: &[(String, String, f64)]) -> Option<f64> {
    let slots: Vec<kit::Slot> =
        items.iter().map(|(label, name, r)| kit::Slot { name, ..kit::Slot::text(label, (r - current).abs() < 1e-6) }).collect();
    let w = ui.available_width();
    kit::strip(ui, krub_icons::pane_ui::id(("phut_radius", key)), w, &slots).and_then(|i| items.get(i)).map(|i| i.2)
}

/// The glow radii offered at a click; the glow keeps its colour and transparency.
pub(super) fn glow_presets(app: &mut SlideApp, ui: &mut Ui, fx: &Effects) {
    let mut items = vec![("0".to_string(), tl!("No glow").to_string(), 0.0)];
    items.extend(effect_presets::GLOWS.map(|r| (r.to_string(), crate::i18n::fmt(tl!("{r} pt glow"), &[("r", &r.to_string())]), r)));
    if let Some(r) = radius_strip(ui, "glow", fx.glow.as_ref().map_or(0.0, |g| g.radius), &items) {
        run(app, "shape.effects", json!({"glowProps": {"radius": r}}));
    }
}

/// The soft-edge radii offered at a click.
pub(super) fn soft_edge_presets(app: &mut SlideApp, ui: &mut Ui, fx: &Effects) {
    let items = effect_presets::SOFT_EDGES.map(|r| {
        let name = if r == 0.0 { tl!("No soft edges").to_string() } else { crate::i18n::fmt(tl!("{r} pt soft edges"), &[("r", &r.to_string())]) };
        (r.to_string(), name, r)
    });
    if let Some(r) = radius_strip(ui, "soft", fx.soft_edge.unwrap_or(0.0), &items) {
        run(app, "shape.effects", json!({"softEdges": r}));
    }
}

/// Effects' own sections: Reflection, 3-D Format, 3-D Rotation, and Reset Effects.
pub(super) fn more_effects(app: &mut SlideApp, ui: &mut Ui, fx: &Effects) {
    section(ui, "reflection", "Reflection", true, |ui| {
        let slots = ["None", "Tight", "Half", "Full"].map(|l| kit::Slot::text(tl!(l), l == "None" && fx.reflection.is_none()));
        let w = ui.available_width();
        if let Some(v) = kit::strip(ui, krub_icons::pane_ui::id("phut_reflection"), w, &slots).and_then(|i| ["none", "tight", "half", "full"].get(i))
        {
            run(app, "shape.effects", json!({"reflection": v}));
        }
        if let Some(r) = &fx.reflection {
            fx_rows(
                app,
                ui,
                "reflectionProps",
                &[
                    ("Transparency", (1.0 - r.start_alpha) * 100.0, 0.0..=100.0, "%", "transparency", 0.01),
                    ("Size", r.end_pos * 100.0, 0.0..=100.0, "%", "size", 0.01),
                    ("Distance", r.dist, 0.0..=100.0, " pt", "dist", 1.0),
                    ("Blur", r.blur, 0.0..=100.0, " pt", "blur", 1.0),
                ],
            );
        }
    });
    three_d(app, ui, fx.raw3d.as_deref());
    if kit::Pill::new(tl!("Reset Effects")).icon("reset-picture").centred().show(ui).clicked() {
        run(app, "shape.effects", json!({"reset": true}));
    }
}

/// A list of `options`; picking one runs `shape.effects` with `{threeD: {key: option}}`.
fn three_d_choice(app: &mut SlideApp, ui: &mut Ui, label: &str, key: &str, cur: &str, options: &[&str]) {
    let names: Vec<String> = options.iter().map(|o| preset_label(o)).collect();
    let items: Vec<kit::Choice<&str>> = options.iter().zip(&names).map(|(o, n)| kit::Choice::new(*o, tl!(n))).collect();
    let label = tl!(label);
    let shown = preset_label(cur);
    let picked = kit::row(ui, label, |ui, id, w| {
        let (resp, picked) = kit::choose(ui, label, w, options.iter().copied().find(|o| *o == cur), &shown, &items);
        let _ = resp.labelled_by(id);
        picked
    });
    if let Some(o) = picked.filter(|o| *o != cur) {
        run(app, "shape.effects", json!({"threeD": {key: o}}));
    }
}

/// A number running `shape.effects` with `{threeD: {key: value}}` when it changes.
fn three_d_number(app: &mut SlideApp, ui: &mut Ui, label: &str, value: f64, suffix: &str, key: &str) {
    if let Some(v) = number(ui, label, value, -100_000.0..=100_000.0, 1.0, suffix) {
        run(app, "shape.effects", json!({"threeD": {key: v}}));
    }
}

/// 3-D Format and 3-D Rotation, folded at first.
fn three_d(app: &mut SlideApp, ui: &mut Ui, raw: Option<&str>) {
    use deckcraft_engine::cmd::three_d::{BEVELS, CAMERAS, LIGHTS, MATERIALS, Shape3d};
    let s3 = raw.map(Shape3d::parse).unwrap_or_default();
    let with_none: Vec<&str> = std::iter::once("none").chain(BEVELS.iter().copied()).collect();
    section(ui, "format3d", "3-D Format", false, |ui| {
        for (label, key, b) in [("Top bevel", "bevelTop", &s3.top), ("Bottom bevel", "bevelBottom", &s3.bottom)] {
            ui.push_id(key, |ui| {
                three_d_choice(app, ui, label, key, b.as_ref().map_or("none", |b| b.preset.as_str()), &with_none);
                if let Some(b) = b {
                    three_d_number(app, ui, "Width", b.w, " pt", &format!("{key}W"));
                    three_d_number(app, ui, "Height", b.h, " pt", &format!("{key}H"));
                }
            });
        }
        three_d_number(app, ui, "Depth", s3.depth, " pt", "depth");
        three_d_number(app, ui, "Contour", s3.contour, " pt", "contour");
        three_d_choice(app, ui, "Material", "material", &s3.material, MATERIALS);
        three_d_choice(app, ui, "Lighting", "lighting", &s3.light, LIGHTS);
    });
    section(ui, "rotation3d", "3-D Rotation", false, |ui| {
        three_d_choice(app, ui, "Presets", "camera", &s3.camera, CAMERAS);
        let (rx, ry, rz) = s3.rot.unwrap_or((0.0, 0.0, 0.0));
        three_d_number(app, ui, "X Rotation", rx, "°", "rotX");
        three_d_number(app, ui, "Y Rotation", ry, "°", "rotY");
        three_d_number(app, ui, "Z Rotation", rz, "°", "rotZ");
        three_d_number(app, ui, "Distance from ground", s3.z, " pt", "z");
        let reset = ui.add_enabled_ui(raw.is_some(), |ui| kit::Pill::new(tl!("Reset 3-D")).icon("reset-picture").centred().show(ui)).inner;
        if reset.clicked() {
            run(app, "shape.effects", json!({"threeD": {"reset": true}}));
        }
    });
}

// ---------- Text ----------

/// The Text sub-panel: the text's colour, transparency and outline, then the text box.
pub(super) fn text(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let sc = scheme(app);
    let first = sh.text.as_ref().and_then(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter()).next());
    let solid = |f: Option<&Fill>| match f {
        Some(Fill::Solid { color }) => Some(shown(color, &sc)),
        _ => None,
    };
    let fill = solid(first.and_then(|r| r.props.fill.as_ref()));
    let outline = solid(first.and_then(|r| r.props.outline.as_ref()).and_then(|l| l.fill.as_ref()));
    section(ui, "textColor", "Text color", true, |ui| {
        // With no colour of its own the text takes its style's: the field says Automatic.
        let picked = kit::row(ui, tl!("Color"), |ui, _, _| {
            if fill.is_some() {
                return super::rows::color_field(ui, "Text Fill", fill, &sc, None).1;
            }
            let r = kit::Field::new(tl!("Text Fill"), tl!("Automatic")).show(ui);
            let mut picked = None;
            crate::widgets::color_popup(&r).show(|ui| picked = crate::widgets::color_grid(ui, &sc, None, None));
            picked
        });
        if let Some(c) = picked {
            let c = c.as_ref().map_or(json!("tx1"), |c| json!(cref_param(c)));
            run(app, "format.color", json!({"color": c}));
        }
        let now = (text_transparency_of(sh) * 100.0).round();
        if let Some(v) = number(ui, "Transparency", now, 0.0..=100.0, 1.0, "%") {
            run(app, "format.textTransparency", json!({"value": v / 100.0}));
        }
        if let Some(c) = color(ui, "Text Outline", "Text Outline", outline, &sc, Some("No Outline")) {
            run(app, "format.textOutline", json!({"color": c.as_ref().map(cref_param)}));
        }
        let w = ui.available_width();
        menu(ui, "text-effects", "Text Effects", w, true, |ui| crate::ribbon::text_effects_menu(app, ui));
    });
    let body = sh.text.as_ref().map(|t| t.body.clone()).unwrap_or_default();
    section(ui, "textBox", "Text Box", true, |ui| text_box(app, ui, &body));
    section(ui, "textMargins", "Margins", true, |ui| margins(app, ui, &body));
}

fn text_box(app: &mut SlideApp, ui: &mut Ui, body: &deckcraft_model::text::BodyProps) {
    use deckcraft_model::text::{Anchor, AutoFit};
    let anchors = [("Top", "top", Anchor::Top), ("Middle", "middle", Anchor::Middle), ("Bottom", "bottom", Anchor::Bottom)];
    let slots = anchors.map(|(l, _, a)| kit::Slot::text(tl!(l), body.anchor == Some(a)));
    let picked = kit::row(ui, tl!("Vertical alignment"), |ui, _, w| kit::strip(ui, krub_icons::pane_ui::id("phut_text_anchor"), w, &slots));
    if let Some((_, a, _)) = picked.and_then(|i| anchors.get(i)) {
        run(app, "format.anchor", json!({"anchor": a}));
    }
    let fit = match &body.autofit {
        Some(AutoFit::Shrink { .. }) => "shrink",
        Some(AutoFit::Shape) => "resize",
        _ => "none",
    };
    if let Some(m) =
        choice(ui, "Autofit", fit, &[("Do not Autofit", "none"), ("Shrink text on overflow", "shrink"), ("Resize shape to fit text", "resize")])
    {
        run(app, "format.autofit", json!({"mode": m}));
    }
    if let Some(n) = number(ui, "Columns", f64::from(body.columns.unwrap_or(1)), 1.0..=16.0, 1.0, "") {
        let n = n.round() as u32;
        let mut p = json!({"count": n});
        if body.col_spacing.is_none_or(|s| s <= 0.0) {
            p["spacing"] = json!(18);
        }
        run(app, "format.columns", p);
    }
    if let Some(on) = check(ui, "Wrap text in shape", body.wrap.unwrap_or(true)) {
        run(app, "format.wrap", json!({"on": on}));
    }
    if kit::Pill::new(tl!("Columns…")).icon("columns").centred().show(ui).clicked() {
        run(app, "format.columns", json!({}));
    }
}

/// The space around the text, two sides to a row, in the display unit.
fn margins(app: &mut SlideApp, ui: &mut Ui, b: &deckcraft_model::text::BodyProps) {
    let len = app.session.prefs.units;
    let ppu = len.points_per_unit();
    let sides = [
        ("Left / Right", [("Left", "left", b.inset_l.unwrap_or(7.2)), ("Right", "right", b.inset_r.unwrap_or(7.2))]),
        ("Top / Bottom", [("Top", "top", b.inset_t.unwrap_or(3.6)), ("Bottom", "bottom", b.inset_b.unwrap_or(3.6))]),
    ];
    for (label, pair) in sides {
        kit::row(ui, tl!(label), |ui, _, w| {
            let each = ((w - kit::GAP) / 2.0).floor();
            ui.spacing_mut().item_spacing.x = kit::GAP;
            for (name, key, v) in pair {
                let side = ui.scope_id().with(("margin", key));
                let mut value = v / ppu;
                let field = krub_icons::num_field::NumField::new(&mut value)
                    .range(0.0..=1000.0)
                    .clamp_existing_to_range(false)
                    .speed(0.05)
                    .max_decimals(2)
                    .suffix(len.suffix())
                    .custom_parser(super::rows::read_number)
                    .on_commit()
                    .pane(each, [tl!("Increase"), tl!("Decrease")]);
                let r = ui.push_id(side, |ui| ui.add(field)).inner;
                if r.accessible_name(tl!(name)).on_hover_text(tl!(name)).changed() {
                    run(app, "format.margins", json!({key: value.max(0.0) * ppu}));
                }
            }
        });
    }
}

// ---------- Size and Arrange ----------

/// Scale Height and Scale Width, under the shared size rows. Scale is measured from the size the
/// shape had when the pane first showed it, like the Size and Position dialog.
pub(super) fn scale(app: &mut SlideApp, ui: &mut Ui, sh: &Shape, keep_ratio: bool) {
    let Some(st) = app.session.active() else { return };
    let (single, uid) = (st.selected_shapes().len() == 1, st.uid);
    let x = deckcraft_engine::cmd::xfrm_of(&st.doc, &st.selection, sh);
    let base_id = egui::Id::unique(("fmt-scale-base", uid, sh.id.0));
    let (base_w, base_h): (f64, f64) = ui.data_mut(|d| d.get_temp(base_id).unwrap_or((x.w, x.h)));
    ui.data_mut(|d| d.insert_temp(base_id, (base_w, base_h)));
    ui.add_enabled_ui(single, |ui| {
        for (label, cur, base, key) in [("Scale Height", x.h, base_h, "h"), ("Scale Width", x.w, base_w, "w")] {
            let pct = if base > 0.0 { cur / base * 100.0 } else { 100.0 };
            if let Some(v) = number(ui, label, pct, 0.0..=100_000.0, 1.0, "%").filter(|v| *v > 0.0) {
                let mut p = json!({key: base * v / 100.0});
                if keep_ratio {
                    p["lockAspect"] = json!(true);
                }
                run(app, "shape.sizePosition", p);
            }
        }
    });
}

/// Arrange's own rows: Group, Ungroup and Regroup, turning by 90°, and Distribute.
pub(super) fn arrange(app: &mut SlideApp, ui: &mut Ui, to: &str) {
    let w = kit::col_w(ui, 2);
    let turn = crate::ribbon::enabled(app, "arrange.rotateRight");
    kit::grid(ui, |ui| {
        command(app, ui, "distribute-h", "Distribute Horizontally", w, "arrange.distribute", json!({"dir": "horizontal", "to": to}));
        command(app, ui, "distribute-v", "Distribute Vertically", w, "arrange.distribute", json!({"dir": "vertical", "to": to}));
        command(app, ui, "group", "Group", w, "arrange.group", json!({}));
        command(app, ui, "ungroup", "Ungroup", w, "arrange.ungroup", json!({}));
        command(app, ui, "group", "Regroup", w, "arrange.regroup", json!({}));
        menu(ui, "rotate", "Rotate", w, turn, |ui| {
            crate::ribbon::picture_menu_item(app, ui, "pm_rotate_right", tl!("Rotate Right 90°"), "arrange.rotateRight", json!({}));
            crate::ribbon::picture_menu_item(app, ui, "pm_rotate_left", tl!("Rotate Left 90°"), "arrange.rotateLeft", json!({}));
        });
    });
}

/// Position: from the slide's corner to the shape's corner or centre.
pub(super) fn position(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let Some(st) = app.session.active() else { return };
    let single = st.selected_shapes().len() == 1;
    let x = deckcraft_engine::cmd::xfrm_of(&st.doc, &st.selection, sh);
    let len = app.session.prefs.units;
    let ppu = len.points_per_unit();
    section(ui, "position", "Position", true, |ui| {
        let origin_id = egui::Id::unique("fmt-origin-center");
        let mut center: bool = single && ui.data(|d| d.get_temp(origin_id)).unwrap_or(false);
        ui.add_enabled_ui(single, |ui| {
            let now = if center { "center" } else { "corner" };
            if let Some(v) = choice(ui, "From", now, &[("Top Left Corner", "corner"), ("Center", "center")]) {
                center = v == "center";
                ui.data_mut(|d| d.insert_temp(origin_id, center));
            }
        });
        // `shape.move` takes the top-left corner, so a centre reading is shifted by half the size.
        let (dx, dy) = if center { (x.w / 2.0, x.h / 2.0) } else { (0.0, 0.0) };
        for (label, v, off, key) in [("Horizontal", x.x + dx, dx, "x"), ("Vertical", x.y + dy, dy, "y")] {
            if let Some(v) = number(ui, label, v / ppu, -100_000.0..=100_000.0, 0.1, len.suffix()) {
                run(app, "shape.move", json!({key: v * ppu - off}));
            }
        }
    });
}

/// "perspectiveHeroicLeftFacing" → "Perspective heroic left facing".
fn preset_label(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The transparency (0–1) of a shape's first text run as stored on it.
pub(crate) fn text_transparency_of(sh: &Shape) -> f64 {
    let run = sh.text.as_ref().and_then(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter()).next());
    match run.and_then(|r| r.props.fill.as_ref()) {
        Some(Fill::Solid { color }) => 1.0 - color.alpha(),
        Some(Fill::Gradient(g)) => g.stops.first().map_or(0.0, |s| 1.0 - s.color.alpha()),
        _ => 0.0,
    }
}
