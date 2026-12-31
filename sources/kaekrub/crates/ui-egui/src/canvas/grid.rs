//! KaeKrub: View ▸ Grid, lines over each page every [`crate::PdfCraftApp::grid_spacing_mm`] from its top left corner
//! as it is shown, and View ▸ Snap to grid, the same lines as targets for what is moved or resized on the page.

use craft::behavior::Axis;
use craft::behavior::geometry::{SnapKind, SnapTarget};
use egui::{Color32, Painter, Rect, Stroke};

use super::PageXform;

/// Points in a millimetre.
const POINTS_PER_MM: f64 = 72.0 / 25.4;

/// The closest two lines are drawn on screen, in points: closer, every second line (or third, …) is drawn instead.
const MIN_GAP: f32 = 6.0;

/// The most lines drawn across or down one page.
const MAX_LINES: usize = 400;

/// The spacing of `mm` millimetres in points.
pub(crate) fn points(mm: u16) -> f64 {
    f64::from(mm) * POINTS_PER_MM
}

/// How many screen points one of the page's points takes.
fn scale(xf: &PageXform) -> f32 {
    let shown = if xf.rot % 180 == 90 { xf.ph } else { xf.pw };
    xf.rect.width() / shown.max(1.0)
}

/// Where the lines `step` apart stand from `low` to `high`, the edges left out.
fn positions(low: f32, high: f32, step: f32) -> impl Iterator<Item = f32> {
    let count = if step > 0.0 && step.is_finite() { (((high - low) / step).ceil().max(0.0) as usize).min(MAX_LINES) } else { 0 };
    (1..count).map(move |k| low + k as f32 * step).filter(move |at| *at < high - 0.01)
}

/// Draws the grid of `spacing` points over the page `xf` places, inside `clip`, in the `dark` theme's colour or the
/// light one's.
pub(crate) fn paint(painter: &Painter, xf: &PageXform, spacing: f64, clip: Rect, dark: bool) {
    let page = xf.rect;
    let mut step = spacing as f32 * scale(xf);
    if !step.is_finite() || step <= 0.0 || !page.is_positive() {
        return;
    }
    while step < MIN_GAP {
        step *= 2.0;
    }
    let color = if dark { Color32::from_rgba_unmultiplied(110, 150, 230, 70) } else { Color32::from_rgba_unmultiplied(60, 110, 200, 60) };
    let stroke = Stroke::new(1.0, color);
    let painter = painter.with_clip_rect(clip.intersect(page));
    for x in positions(page.left(), page.right(), step) {
        painter.vline(x, page.y_range(), stroke);
    }
    for y in positions(page.top(), page.bottom(), step) {
        painter.hline(page.x_range(), y, stroke);
    }
}

/// The grid's lines on `page`, `step` apart from its top left corner, as snap targets spanning the page; `page` and
/// `step` in the same units (the page's points, or the screen's).
pub(crate) fn targets(page: Rect, step: f64) -> Vec<SnapTarget> {
    let mut out = Vec::new();
    let step = step as f32;
    let span = |a: f32, b: f32| Some((f64::from(a), f64::from(b)));
    for x in positions(page.left(), page.right(), step) {
        let mut target = SnapTarget::new(Axis::Y, f64::from(x), SnapKind::Grid);
        target.span = span(page.top(), page.bottom());
        out.push(target);
    }
    for y in positions(page.top(), page.bottom(), step) {
        let mut target = SnapTarget::new(Axis::X, f64::from(y), SnapKind::Grid);
        target.span = span(page.left(), page.right());
        out.push(target);
    }
    out
}

/// [`targets`] on screen, for the page `xf` places, `spacing` points apart.
pub(crate) fn screen_targets(xf: &PageXform, spacing: f64) -> Vec<SnapTarget> {
    targets(xf.rect, spacing * f64::from(scale(xf)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn the_lines_stand_every_step_inside_the_page() {
        let page = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 70.0));
        let lines = targets(page, 25.0);
        let upright: Vec<f64> = lines.iter().filter(|t| t.along == Axis::Y).map(|t| t.position).collect();
        let level: Vec<f64> = lines.iter().filter(|t| t.along == Axis::X).map(|t| t.position).collect();
        assert_eq!(upright, [35.0, 60.0, 85.0]);
        assert_eq!(level, [45.0]);
        assert!(lines.iter().all(|t| t.kind == SnapKind::Grid));
        assert!((points(10) - 28.346).abs() < 0.001);
    }
}
