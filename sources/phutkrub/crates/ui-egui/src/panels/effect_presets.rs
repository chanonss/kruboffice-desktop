//! The Shape pane's Effects: shadow tiles that draw what each preset does to a small card, so the
//! choice is made by looking rather than by reading names, and the radii offered for Glow and Soft Edges.

use deckcraft_model::style::Effects;
use egui::{Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use krub_icons::kit;

use crate::theme::Tokens;

/// Each preset's id, the text on its tile and what it is called in full.
const SHADOWS: [(&str, &str, &str); 6] = [
    ("none", "None", "No shadow"),
    ("outer", "Outer", "Outer shadow"),
    ("bottom", "Bottom", "Bottom shadow"),
    ("center", "Centered", "Centered shadow"),
    ("inner", "Inner", "Inner shadow"),
    ("perspective", "Perspective", "Perspective shadow"),
];
/// The glow radii (pt) offered.
pub(super) const GLOWS: [f64; 4] = [5.0, 8.0, 11.0, 18.0];
/// The soft-edge radii (pt) offered; 0 is "none".
pub(super) const SOFT_EDGES: [f64; 6] = [0.0, 1.0, 2.5, 5.0, 10.0, 25.0];

/// The `shape.effects` shadow preset id that `fx`'s current shadow came from.
pub(super) fn shadow_preset_id(fx: &Effects) -> &'static str {
    if fx.inner_shadow.is_some() {
        return "inner";
    }
    match &fx.outer_shadow {
        None => "none",
        Some(s) if s.align == "bl" => "perspective",
        Some(s) if s.dist == 0.0 => "center",
        Some(s) if s.dir == 90.0 => "bottom",
        Some(_) => "outer",
    }
}

/// The shadow presets as tiles in three columns; the id of the one clicked.
pub(super) fn shadow_tiles(ui: &mut Ui, current: &str) -> Option<&'static str> {
    let w = kit::col_w(ui, 3);
    let mut picked = None;
    kit::grid(ui, |ui| {
        for (id, label, name) in SHADOWS {
            let draw = |ui: &Ui, r: Rect, _: Color32| paint_shadow(ui.painter(), r, id);
            if kit::Tile::new(tl!(label), kit::Pic::Draw(&draw)).name(tl!(name)).on(id == current).width(w).show(ui).clicked() {
                picked = Some(id);
            }
        }
    });
    picked
}

/// The sample card every preview draws on, centred in `tile`.
fn card(tile: Rect) -> Rect {
    Rect::from_center_size(tile.center(), vec2(22.0, 16.0))
}

fn card_fill(p: &Painter, r: Rect) {
    p.rect_filled(r, CornerRadius::same(2), Tokens::get(p.ctx()).accent);
}

/// `layers` rounded rects growing from `r` by up to `spread`, each faint, so the edge falls off.
fn halo(p: &Painter, r: Rect, spread: f32, color: Color32, layers: u32) {
    for i in (1..=layers).rev() {
        let k = i as f32 / layers as f32;
        let a = (f32::from(color.a()) * (1.0 - k * 0.8) / layers as f32 * 2.0).min(255.0) as u8;
        p.rect_filled(
            r.expand(spread * k),
            CornerRadius::same((2.0 + spread * k) as u8),
            // pane_guard: a shadow in the little picture
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a),
        );
    }
}

fn paint_shadow(p: &Painter, tile: Rect, id: &str) {
    let r = card(tile);
    // pane_guard: a shadow in the little picture
    let ink = Color32::from_rgba_unmultiplied(0, 0, 0, 120);
    match id {
        "outer" => halo(p, r.translate(vec2(3.0, 3.0)), 3.0, ink, 4),
        "bottom" => halo(p, r.translate(vec2(0.0, 4.0)), 3.0, ink, 4),
        "center" => halo(p, r, 5.0, ink, 5),
        "perspective" => {
            let base = r.max.y + 1.0;
            let slant = [pos2(r.min.x - 6.0, base), pos2(r.max.x - 8.0, base), pos2(r.max.x - 2.0, base + 5.0), pos2(r.min.x - 12.0, base + 5.0)];
            // pane_guard: a shadow in the little picture
            p.add(egui::Shape::convex_polygon(slant.to_vec(), Color32::from_rgba_unmultiplied(0, 0, 0, 90), Stroke::NONE));
        }
        _ => {}
    }
    card_fill(p, r);
    if id == "inner" {
        for i in 0..4 {
            let a = 110 - i * 25;
            p.rect_stroke(
                r.shrink(i as f32),
                CornerRadius::same(2),
                // pane_guard: a shadow in the little picture
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, a as u8)),
                StrokeKind::Inside,
            );
        }
    }
    if id == "none" {
        p.line_segment([tile.left_bottom() + vec2(6.0, -6.0), tile.right_top() + vec2(-6.0, 6.0)], Stroke::new(1.5, Tokens::get(p.ctx()).text_faint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_model::style::Shadow;
    use deckcraft_model::{ColorRef, SchemeSlot};

    fn shadow(dist: f64, dir: f64, align: &str, inner: bool) -> Shadow {
        Shadow {
            color: ColorRef::scheme(SchemeSlot::Dk1),
            blur: 4.0,
            dist,
            dir,
            inner,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: align.into(),
            rotate_with_shape: false,
        }
    }

    #[test]
    fn shadow_preset_id_names_each_preset() {
        let with = |o: Option<Shadow>, i: Option<Shadow>| Effects { outer_shadow: o, inner_shadow: i, ..Effects::default() };
        assert_eq!(shadow_preset_id(&with(None, None)), "none");
        assert_eq!(shadow_preset_id(&with(Some(shadow(3.0, 45.0, "tl", false)), None)), "outer");
        assert_eq!(shadow_preset_id(&with(Some(shadow(3.0, 90.0, "tl", false)), None)), "bottom");
        assert_eq!(shadow_preset_id(&with(Some(shadow(0.0, 45.0, "tl", false)), None)), "center");
        assert_eq!(shadow_preset_id(&with(Some(shadow(0.0, 90.0, "bl", false)), None)), "perspective");
        assert_eq!(shadow_preset_id(&with(None, Some(shadow(3.0, 45.0, "tl", true)))), "inner");
    }
}
