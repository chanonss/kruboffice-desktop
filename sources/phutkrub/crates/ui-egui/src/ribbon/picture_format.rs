//! The Picture pane's menus: corrections, colour, artistic effects, transparency, background,
//! crop and compression, and the pictures of the styles.

use krub_icons::picture_pane::Compress;

use super::galleries::shapes_gallery;
use super::{Color32, CornerRadius, Rect, SlideApp, Stroke, Ui, Value, json, pos2, run, scheme, theme, vec2, widgets};

/// Remove Background ▾: three tolerances.
pub(crate) fn background_menu(app: &mut SlideApp, ui: &mut Ui) {
    for (label, tol) in [("Remove Background", 20.0), ("Remove More (looser)", 35.0), ("Remove Less (tighter)", 10.0)] {
        if ui.button(tl!(label)).clicked() {
            run(app, "picture.removeBackground", json!({"tolerance": tol}));
        }
    }
}

/// Corrections ▾: brightness and contrast.
pub(crate) fn corrections_menu(app: &mut SlideApp, ui: &mut Ui) {
    for b in [-0.4, -0.2, 0.0, 0.2, 0.4] {
        if ui.button(format!("{} {:+}%", tl!("Brightness"), (b * 100.0) as i32)).clicked() {
            run(app, "picture.adjust", json!({"brightness": b}));
        }
    }
    ui.separator();
    for c in [-0.4, -0.2, 0.0, 0.2, 0.4] {
        if ui.button(format!("{} {:+}%", tl!("Contrast"), (c * 100.0) as i32)).clicked() {
            run(app, "picture.adjust", json!({"contrast": c}));
        }
    }
}

/// Color ▾: saturation, recolouring and a transparent colour.
pub(crate) fn color_menu(app: &mut SlideApp, ui: &mut Ui) {
    for s in [0.0, 0.33, 0.66, 1.0, 1.5, 2.0, 3.0] {
        if ui.button(crate::i18n::fmtp(tl!("Saturation {}%"), &[&((s * 100.0) as i32)])).clicked() {
            run(app, "picture.adjust", json!({"saturation": s}));
        }
    }
    ui.separator();
    ui.label(tl!("Recolor"));
    let sc = scheme(app);
    let presets = deckcraft_engine::cmd::recolor::presets();
    let names: Vec<String> = presets.iter().map(|(_, l)| l.clone()).collect();
    if let Some(i) = widgets::gallery(
        ui,
        presets.len(),
        vec2(40.0, 30.0),
        None,
        |p, r, i| {
            if let Some((id, _)) = presets.get(i) {
                paint_recolor(p, r, id, &sc);
            }
        },
        |i| names.get(i).cloned().unwrap_or_default(),
    ) && let Some((id, _)) = presets.get(i)
    {
        run(app, "picture.recolor", json!({"preset": id}));
    }
    ui.separator();
    // As in PowerPoint, the pointer picks the colour in the picture itself: a colour
    // chosen from a grid almost never matches a photo's pixels.
    if ui.button(tl!("Set Transparent Color")).on_hover_text(tl!("Click a colour in the picture to make it transparent")).clicked() {
        crate::eyedropper::request_transparent_color(ui.ctx());
        ui.close();
    }
}

/// Artistic Effects ▾.
pub(crate) fn artistic_menu(app: &mut SlideApp, ui: &mut Ui) {
    if ui.button(tl!("None")).clicked() {
        run(app, "picture.artisticEffect", json!({"effect": "none"}));
    }
    for (e, l) in deckcraft_engine::cmd::artistic::EFFECTS {
        if ui.button(tl!(*l)).clicked() {
            run(app, "picture.artisticEffect", json!({"effect": e}));
        }
    }
}

/// Transparency ▾: the whole picture.
pub(crate) fn transparency_menu(app: &mut SlideApp, ui: &mut Ui) {
    for tr in [0.0, 0.15, 0.3, 0.5, 0.65, 0.8, 0.95] {
        if ui.button(format!("{}%", (tr * 100.0) as i32)).clicked() {
            run(app, "picture.adjust", json!({"transparency": tr}));
        }
    }
}

/// Crop to Shape ▾: the picture cut to a preset shape.
pub(crate) fn crop_to_shape_menu(app: &mut SlideApp, ui: &mut Ui) {
    if let Some(p) = shapes_gallery(ui) {
        run(app, "shape.change", json!({"preset": p}));
    }
}

/// Crop every side ▾: the same cut on all four sides.
pub(crate) fn crop_even_menu(app: &mut SlideApp, ui: &mut Ui) {
    for (l, v) in [("Crop 10% each side", 0.1), ("Crop 20% each side", 0.2)] {
        if ui.button(tl!(l)).clicked() {
            run(app, "picture.crop", json!({"left": v, "top": v, "right": v, "bottom": v, "keepSize": false}));
            ui.close();
        }
    }
}

/// A Picture Styles gallery tile: a landscape "picture" in the style's shape and frame.
pub(crate) fn paint_picture_style(p: &egui::Painter, r: Rect, lk: Option<deckcraft_engine::cmd::picture_style::Look>) {
    let Some(lk) = lk else { return };
    let r = r.shrink(7.0);
    if lk.shadow.is_some() {
        p.rect_filled(r.translate(vec2(2.0, 2.0)), CornerRadius::same(2), Color32::from_black_alpha(60));
    }
    let sky = Color32::from_rgb(0x7F, 0xB2, 0xE5);
    let frame = lk.frame.map(|(c, w)| Stroke::new((w as f32 / 2.5).clamp(1.0, 4.0), theme::to_color32(c)));
    let edge = Stroke::new(0.5, Color32::from_gray(150));
    match lk.preset {
        "ellipse" => {
            p.add(egui::Shape::ellipse_filled(r.center(), r.size() / 2.0, sky));
            p.add(egui::Shape::ellipse_stroke(r.center(), r.size() / 2.0, frame.unwrap_or(edge)));
        }
        preset => {
            let round = if preset == "rect" { 0 } else { 6 };
            p.rect_filled(r, CornerRadius::same(round), sky);
            p.rect_stroke(r, CornerRadius::same(round), frame.unwrap_or(edge), egui::StrokeKind::Middle);
        }
    }
    // Hills, so the tile reads as a picture.
    let base = r.bottom() - r.height() * 0.15;
    p.line_segment(
        [pos2(r.left() + r.width() * 0.2, base), pos2(r.center().x, r.top() + r.height() * 0.45)],
        Stroke::new(1.5, Color32::from_rgb(0x3A, 0x7D, 0x44)),
    );
    p.line_segment(
        [pos2(r.center().x, r.top() + r.height() * 0.45), pos2(r.right() - r.width() * 0.2, base)],
        Stroke::new(1.5, Color32::from_rgb(0x3A, 0x7D, 0x44)),
    );
    if lk.reflection {
        p.rect_filled(
            Rect::from_min_max(pos2(r.left(), r.bottom() + 1.0), pos2(r.right(), r.bottom() + 5.0)),
            CornerRadius::ZERO,
            sky.gamma_multiply(0.3),
        );
    }
}

/// A Recolor gallery tile: a dark-to-light ramp as the preset would draw it.
fn paint_recolor(p: &egui::Painter, r: Rect, id: &str, sc: &deckcraft_color::ColorScheme) {
    let mut adj = deckcraft_model::style::PictureAdjust::default();
    deckcraft_engine::cmd::recolor::apply(&mut adj, id);
    let r = r.shrink(3.0);
    let n = 8;
    for k in 0..n {
        let t = k as f64 / (n - 1) as f64;
        // A colourful ramp, so "No Recolor" shows colour and the presets show their mapping.
        let src = [t * 255.0, (0.4 + 0.6 * t) * 200.0, (1.0 - t) * 220.0];
        let y = 0.299 * src[0] + 0.587 * src[1] + 0.114 * src[2];
        let mut rgb = if adj.grayscale { [y; 3] } else { src };
        if adj.brightness != 0.0 || adj.contrast != 0.0 {
            rgb = rgb.map(|v| (v - 127.5) * (1.0 + adj.contrast) + 127.5 + adj.brightness * 255.0);
        }
        if let Some((d, l)) = &adj.duotone {
            let (d, l) = (d.resolve(sc, None), l.resolve(sc, None));
            let u = y / 255.0;
            rgb =
                [d.r as f64 + (l.r as f64 - d.r as f64) * u, d.g as f64 + (l.g as f64 - d.g as f64) * u, d.b as f64 + (l.b as f64 - d.b as f64) * u];
        }
        if let Some(th) = adj.bilevel {
            rgb = [if y >= th * 255.0 { 255.0 } else { 0.0 }; 3];
        }
        let c = Color32::from_rgb(rgb[0].clamp(0.0, 255.0) as u8, rgb[1].clamp(0.0, 255.0) as u8, rgb[2].clamp(0.0, 255.0) as u8);
        let w = r.width() / n as f32;
        p.rect_filled(Rect::from_min_size(pos2(r.left() + k as f32 * w, r.top()), vec2(w + 0.5, r.height())), CornerRadius::ZERO, c);
    }
    p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(0.5, Color32::from_gray(160)), egui::StrokeKind::Outside);
}

fn compress_id() -> egui::Id {
    egui::Id::unique("compress_pictures_opts")
}

/// The compression choices, kept for the session.
pub(crate) fn compress_choice(ctx: &egui::Context) -> Compress {
    ctx.data(|d| d.get_temp(compress_id())).unwrap_or(Compress { ppi: 220, only_this: true, delete_cropped: Some(true) })
}

pub(crate) fn keep_compress_choice(ctx: &egui::Context, c: Compress) {
    ctx.data_mut(|d| d.insert_temp(compress_id(), c));
}

/// Compress the pictures as chosen, and say in the status bar what it saved.
pub(crate) fn compress(app: &mut SlideApp, c: Compress) {
    let p = json!({"ppi": c.ppi, "deleteCropped": c.delete_cropped.unwrap_or(true), "all": !c.only_this});
    match app.session.execute("picture.compress", &p) {
        Ok(r) => {
            let kb = |v: &Value| v.as_u64().unwrap_or(0) / 1024;
            let msg = match r["pictures"].as_u64().unwrap_or(0) {
                0 => tl!("Pictures are already at or below that resolution").to_string(),
                n => crate::i18n::fmt(
                    tl!("Compressed {n} picture(s): {before} KB → {after} KB"),
                    &[("n", &n.to_string()), ("before", &kb(&r["before"]).to_string()), ("after", &kb(&r["after"]).to_string())],
                ),
            };
            app.set_status(msg);
        }
        Err(e) => app.set_status(e.to_string()),
    }
}

/// Compress Pictures options, as in PowerPoint's dialog: resolution, apply to this picture or
/// all, delete cropped areas. The choices last for the session.
pub(crate) fn compress_menu(app: &mut SlideApp, ui: &mut Ui) {
    let mut choice = compress_choice(ui.ctx());
    let mut delete_cropped = choice.delete_cropped.unwrap_or(true);
    ui.label(egui::RichText::new(tl!("Compression options")).strong());
    ui.checkbox(&mut choice.only_this, tl!("Apply only to this picture"));
    ui.checkbox(&mut delete_cropped, tl!("Delete cropped areas of pictures"));
    ui.separator();
    ui.label(egui::RichText::new(tl!("Resolution")).strong());
    for (v, label) in [
        (330, tl!("HD (330 ppi): good quality for high-definition displays")),
        (220, tl!("Print (220 ppi): excellent quality on most printers and screens")),
        (150, tl!("Web (150 ppi): good for web pages and projectors")),
        (96, tl!("E-mail (96 ppi): minimise document size for sharing")),
    ] {
        ui.radio_value(&mut choice.ppi, v, label);
    }
    choice.delete_cropped = Some(delete_cropped);
    keep_compress_choice(ui.ctx(), choice);
    ui.separator();
    if ui.button(tl!("Compress")).clicked() {
        compress(app, choice);
        ui.close();
    }
}
