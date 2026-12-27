//! The two docked ribbon styles' bars and the capsules around groups of buttons. The glass of the
//! floating ribbon, formula bar and side panel is [`krub_glass`], shared by the three apps.
//!
//! Pure-Rust, zero-panic, zero-`unsafe` implementation using layered translucent gradients and
//! luminous glass pills so the effect works identically on macOS, Windows, Linux, WASM, and
//! headless snapshots.

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Painter, Rect, Shape, Stroke, pos2};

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
    painter.add(Shape::mesh(mesh));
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

/// Soft frosted veil behind Style 1's floating icon capsules, with a delicate bottom hairline so
/// the Formula Bar below separates cleanly.
pub(crate) fn paint_glass_veil(painter: &Painter, rect: Rect, dark: bool, base: Color32, opacity: f32) {
    if !rect.is_positive() {
        return;
    }
    let t = opacity.clamp(0.0, 1.0);
    painter.rect_filled(rect, 0.0, base);
    let (tint_top, tint_mid, tint_bot, border) = if dark {
        (
            Color32::from_rgba_unmultiplied(24, 29, 40, lerp_alpha(t, 130, 224, 255)),
            Color32::from_rgba_unmultiplied(20, 24, 34, lerp_alpha(t, 96, 180, 250)),
            Color32::from_rgba_unmultiplied(18, 21, 30, lerp_alpha(t, 72, 148, 244)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(238, 243, 249, lerp_alpha(t, 136, 232, 255)),
            Color32::from_rgba_unmultiplied(244, 247, 252, lerp_alpha(t, 108, 200, 252)),
            Color32::from_rgba_unmultiplied(248, 250, 253, lerp_alpha(t, 88, 175, 248)),
            Color32::from_rgba_unmultiplied(15, 23, 42, 20),
        )
    };
    paint_vertical_gradient(painter, rect, tint_top, tint_mid, 0.52, tint_bot);
    painter.line_segment([pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, border));
}

/// Single continuous translucent icon bar for Style 3 (`ClassicGlass`).
pub(crate) fn paint_glass_strip(painter: &Painter, rect: Rect, dark: bool, base: Color32) {
    if !rect.is_positive() {
        return;
    }
    painter.rect_filled(rect, 0.0, base);
    let (top, bot, border) = if dark {
        (
            Color32::from_rgba_unmultiplied(34, 40, 54, 218),
            Color32::from_rgba_unmultiplied(24, 28, 40, 200),
            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 224),
            Color32::from_rgba_unmultiplied(245, 248, 254, 204),
            Color32::from_rgba_unmultiplied(15, 23, 42, 20),
        )
    };
    paint_vertical_gradient(painter, rect, top, bot, 0.55, bot);
    painter.line_segment([pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, border));
}

#[cfg(test)]
mod tests {
    use crate::theme::RibbonStyle;
    use crate::{Services, SheetApp};
    use gridcraft_engine::Session;
    use serde_json::json;

    #[test]
    fn ribbon_style_codes_and_labels_roundtrip() {
        assert_eq!(RibbonStyle::default(), RibbonStyle::FullGlass);
        for style in RibbonStyle::ALL {
            assert_eq!(RibbonStyle::from_code(style.code()), Some(style));
            let s: String = style.into();
            assert_eq!(RibbonStyle::from(s), style);
            assert!(!style.label().to_lowercase().contains("liquid glass"));
            assert!(!style.label().to_lowercase().contains("iwork"));
        }
        assert_eq!(RibbonStyle::from("invalid-style".to_string()), RibbonStyle::FullGlass);
        assert!(RibbonStyle::NavyBubbles.has_bubbles());
        assert!(!RibbonStyle::NavyBubbles.full_glass());
        assert!(RibbonStyle::FullGlass.has_bubbles());
        assert!(RibbonStyle::FullGlass.full_glass());
        assert!(!RibbonStyle::ClassicGlass.has_bubbles());
        assert!(!RibbonStyle::ClassicGlass.full_glass());
    }

    #[test]
    fn ribbon_style_command_defaults_switches_and_rejects_unknown() {
        let mut session = Session::new();
        session.new_workbook();
        let mut app = SheetApp::new(session, Services::default());
        assert_eq!(app.ui.ribbon_style, RibbonStyle::FullGlass);
        assert_eq!(app.run("ui.ribbonStyle", json!({})).unwrap()["style"], "full-glass");
        assert_eq!(app.run("ui.ribbonStyle", json!({"value": "navy-bubbles"})).unwrap()["style"], "navy-bubbles");
        assert_eq!(app.ui.ribbon_style, RibbonStyle::NavyBubbles);
        assert_eq!(app.run("ui.ribbonStyle", json!({"value": "classic-glass"})).unwrap()["style"], "classic-glass");
        assert_eq!(app.ui.ribbon_style, RibbonStyle::ClassicGlass);
        assert!(app.run("ui.ribbonStyle", json!({"value": "unknown-style"})).is_err());
    }
}
