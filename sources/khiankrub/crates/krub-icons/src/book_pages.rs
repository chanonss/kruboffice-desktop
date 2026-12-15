//! Book Pages (`bookPages`, BOOKVIEW.1): the cover page alone, top right, over a spread of two
//! facing pages, as the view lays them out. Original KrubOffice drawing in the style of the
//! Tabler set (24-unit grid, 1.75 line, round corners); design A approved by the owner on
//! 2026-12-15. The cover's title line takes the coloured set's blue when that is on.

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, vec2};

use crate::tabler_colour::{Hue, Part};

/// Every name drawn here.
pub const ALL: [&str; 1] = ["bookPages"];

/// Draw `name` in `r`; `false` when `name` is not one of [`ALL`].
pub fn paint(p: &Painter, r: Rect, name: &str, ink: Color32, disabled: bool) -> bool {
    if !ALL.contains(&name) {
        return false;
    }
    let size = r.width().min(r.height());
    if !size.is_finite() || size <= 0.5 || !r.center().is_finite() {
        return true;
    }
    let ink = if disabled { ink.gamma_multiply(0.35) } else { ink };
    let blue = if !disabled && crate::tabler_colour::enabled(p.ctx()) {
        let part = [Part { index: 0, hue: Hue::Blue, stroke: true, tint: false }];
        crate::tabler_colour::colours(&part, 0, ink).0
    } else {
        ink
    };
    let s = size / 24.0;
    let o = r.center() - vec2(12.0 * s, 12.0 * s);
    let pt = |x: f32, y: f32| -> Pos2 { o + vec2(x, y) * s };
    let width = (1.75 * s).max(0.9);
    let stroke = Stroke::new(width, ink);
    // The cover, top right, then the spread below it.
    for (x0, y0) in [(12.8, 2.5), (4.0, 13.0), (12.8, 13.0)] {
        let page = Rect::from_min_max(pt(x0, y0), pt(x0 + 7.2, y0 + 8.5));
        p.rect_stroke(page, 1.2 * s, stroke, StrokeKind::Middle);
    }
    // The cover's title.
    let (a, b) = (pt(15.0, 5.5), pt(17.8, 5.5));
    for end in [a, b] {
        p.circle_filled(end, width * 0.5, blue);
    }
    p.line_segment([a, b], Stroke::new(width, blue));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn draws_book_pages_and_nothing_else() {
        let ctx = egui::Context::default();
        let p = Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        for size in [0.0, 16.0, 20.0, 32.0, f32::NAN] {
            let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(size, size));
            assert!(paint(&p, r, "bookPages", Color32::BLACK, false));
            assert!(paint(&p, r, "bookPages", Color32::WHITE, true));
        }
        assert!(!paint(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0)), "multiplePages", Color32::BLACK, false));
    }
}
