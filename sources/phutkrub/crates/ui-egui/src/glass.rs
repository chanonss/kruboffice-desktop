//! The two docked ribbon styles' bars and the capsules around groups of buttons. The glass of the
//! floating ribbon and the side panels is [`krub_glass`], shared by the three apps.
//!
//! Pure-Rust, zero-panic, zero-`unsafe` implementation using layered translucent gradients and
//! seamless frosted pill capsules so the effect works identically on macOS, Windows, Linux, WASM,
//! and headless screenshots at 60+ FPS.

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, CornerRadius, Painter, Rect, Stroke, pos2};

/// Paint a 3-stop smooth vertical colour gradient into `rect`.
fn paint_vertical_gradient(painter: &Painter, rect: Rect, top: Color32, mid: Color32, mid_t: f32, bottom: Color32) {
    if !rect.is_positive() {
        return;
    }
    let my = rect.min.y + rect.height() * mid_t.clamp(0.0, 1.0);
    let mut mesh = Mesh::default();
    let uv = egui::epaint::WHITE_UV;
    mesh.vertices = vec![
        Vertex { pos: rect.left_top(), uv, color: top },
        Vertex { pos: rect.right_top(), uv, color: top },
        Vertex { pos: pos2(rect.min.x, my), uv, color: mid },
        Vertex { pos: pos2(rect.max.x, my), uv, color: mid },
        Vertex { pos: rect.left_bottom(), uv, color: bottom },
        Vertex { pos: rect.right_bottom(), uv, color: bottom },
    ];
    mesh.indices = vec![0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4];
    painter.add(egui::Shape::mesh(mesh));
}

/// Interpolate an alpha byte along `t ∈ [0.0, 1.0]` with `0.5` hitting `mid`.
fn lerp_alpha(t: f32, clear: u8, mid: u8, solid: u8) -> u8 {
    let t = t.clamp(0.0, 1.0);
    let val = if t <= 0.5 {
        let u = t * 2.0;
        f32::from(clear) + (f32::from(mid) - f32::from(clear)) * u
    } else {
        let u = (t - 0.5) * 2.0;
        f32::from(mid) + (f32::from(solid) - f32::from(mid)) * u
    };
    val.round().clamp(0.0, 255.0) as u8
}

/// Seamless feathered translucent veil behind Style 1's floating icon capsules.
pub(crate) fn paint_glass_veil(painter: &Painter, rect: Rect, dark: bool, canvas_bg: Color32, opacity: f32) {
    if !rect.is_positive() {
        return;
    }
    let t = opacity.clamp(0.0, 1.0);
    painter.rect_filled(rect, CornerRadius::ZERO, canvas_bg);
    let (tint_top, tint_mid, tint_bot) = if dark {
        (
            Color32::from_rgba_unmultiplied(20, 23, 32, lerp_alpha(t, 120, 214, 255)),
            Color32::from_rgba_unmultiplied(20, 23, 32, lerp_alpha(t, 64, 132, 245)),
            Color32::from_rgba_unmultiplied(20, 23, 32, lerp_alpha(t, 0, 0, 220)),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(244, 247, 252, lerp_alpha(t, 118, 206, 255)),
            Color32::from_rgba_unmultiplied(244, 247, 252, lerp_alpha(t, 60, 124, 245)),
            Color32::from_rgba_unmultiplied(244, 247, 252, lerp_alpha(t, 0, 0, 220)),
        )
    };
    paint_vertical_gradient(painter, rect, tint_top, tint_mid, 0.48, tint_bot);
}

/// Single continuous translucent icon bar for Style 3 (`ClassicGlass`).
pub(crate) fn paint_glass_strip(painter: &Painter, rect: Rect, dark: bool, canvas_bg: Color32) {
    if !rect.is_positive() {
        return;
    }
    painter.rect_filled(rect, CornerRadius::ZERO, canvas_bg);
    let (top, bot, border) = if dark {
        (
            Color32::from_rgba_unmultiplied(34, 40, 54, 214),
            Color32::from_rgba_unmultiplied(24, 28, 40, 196),
            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 214),
            Color32::from_rgba_unmultiplied(245, 248, 254, 192),
            Color32::from_rgba_unmultiplied(15, 23, 42, 18),
        )
    };
    paint_vertical_gradient(painter, rect, top, bot, 0.55, bot);
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, border));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use serde_json::json;

    use crate::theme::RibbonStyle;
    use crate::{Services, SlideApp};

    #[test]
    fn ribbon_style_command_defaults_switches_and_rejects_unknown() {
        let mut app = SlideApp::new(deckcraft_engine::Session::with_new(), Services::default());
        assert_eq!(app.ui.ribbon_style, RibbonStyle::FullGlass);
        assert_eq!(app.run("ui.ribbonStyle", json!({})).unwrap()["style"], "full-glass");
        assert_eq!(app.run("ui.ribbonStyle", json!({"value": "navy-bubbles"})).unwrap()["style"], "navy-bubbles");
        assert_eq!(app.ui.ribbon_style, RibbonStyle::NavyBubbles);
        assert_eq!(app.run("ui.ribbonStyle", json!({"value": "classic-glass"})).unwrap()["style"], "classic-glass");
        assert_eq!(app.ui.ribbon_style, RibbonStyle::ClassicGlass);
        assert!(app.run("ui.ribbonStyle", json!({"value": "unknown-style"})).is_err());
    }

    #[test]
    fn ribbon_style_round_trips_in_ui_state_and_defaults_unknown() {
        for style in RibbonStyle::ALL {
            let s = serde_json::to_string(&style).unwrap();
            let back: RibbonStyle = serde_json::from_str(&s).unwrap();
            assert_eq!(back, style);
        }
        let fallback: RibbonStyle = serde_json::from_str("\"unknown-style\"").unwrap();
        assert_eq!(fallback, RibbonStyle::FullGlass);
    }
}
