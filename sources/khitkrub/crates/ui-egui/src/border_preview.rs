//! Original border diagrams, painted with the same strokes as worksheet cells.

use egui::{Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use gridcraft_engine::model::{BorderStyle, Borders, Theme};

use crate::grid::paint_border;
use crate::theme::{self, Tokens};

/// A labelled menu button with a two-by-two diagram to distinguish inside edges
/// from the selection outline. Labels stay available to accessibility tools.
pub(crate) fn preset_button(ui: &mut Ui, label: &str, preset: &str) -> Response {
    let response = ui.add(egui::Button::new("").frame(false).min_size(vec2(254.0, 26.0)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let t = Tokens::get(ui.ctx());
    let rect = Rect::from_center_size(pos2(response.rect.left() + 16.0, response.rect.center().y), vec2(20.0, 16.0));
    for (points, style) in preset_lines(rect, preset) {
        if style == BorderStyle::None {
            ui.painter().extend(egui::Shape::dotted_line(&points, t.text_disabled, 3.0, 0.45));
        } else {
            paint_border(ui.painter(), points, style, t.text);
        }
    }
    ui.painter().text(pos2(response.rect.left() + 36.0, response.rect.center().y), Align2::LEFT_CENTER, label, theme::ui_font(12.5), t.text);
    response
}

/// The six lines of a two-by-two cell diagram in `rect` and the style `preset` gives each.
fn preset_lines(rect: Rect, preset: &str) -> [([egui::Pos2; 2], BorderStyle); 6] {
    use BorderStyle::{Double, None, Thick, Thin};
    let [top, bottom, left, right, across, down] = match preset {
        "bottom" => [None, Thin, None, None, None, None],
        "top" => [Thin, None, None, None, None, None],
        "left" => [None, None, Thin, None, None, None],
        "right" => [None, None, None, Thin, None, None],
        "all" => [Thin; 6],
        "outside" => [Thin, Thin, Thin, Thin, None, None],
        "thickOutside" => [Thick, Thick, Thick, Thick, None, None],
        "doubleBottom" => [None, Double, None, None, None, None],
        "thickBottom" => [None, Thick, None, None, None, None],
        "topBottom" => [Thin, Thin, None, None, None, None],
        "topThickBottom" => [Thin, Thick, None, None, None, None],
        "topDoubleBottom" => [Thin, Double, None, None, None, None],
        "inside" => [None, None, None, None, Thin, Thin],
        _ => [None; 6],
    };
    [
        ([rect.left_top(), rect.right_top()], top),
        ([rect.left_bottom(), rect.right_bottom()], bottom),
        ([rect.left_top(), rect.left_bottom()], left),
        ([rect.right_top(), rect.right_bottom()], right),
        ([rect.left_center(), rect.right_center()], across),
        ([rect.center_top(), rect.center_bottom()], down),
    ]
}

/// The ribbon's Borders picture in `rect`: the lines `preset` sets in `ink`, over light guides.
pub(crate) fn paint_button(p: &egui::Painter, rect: Rect, preset: &str, ink: Color32) {
    let lines = preset_lines(rect, preset);
    for (points, _) in lines {
        p.line_segment(points, Stroke::new(1.0, ink.gamma_multiply(0.3)));
    }
    for (points, style) in lines {
        match style {
            BorderStyle::None => {}
            BorderStyle::Double => {
                for dy in [-2.5, 0.0] {
                    p.line_segment(points.map(|p| p + vec2(0.0, dy)), Stroke::new(1.2, ink));
                }
            }
            style => {
                let width = if style == BorderStyle::Thick { 2.6 } else { 1.6 };
                p.line_segment(points, Stroke::new(width, ink));
            }
        }
    }
}

/// Preview only reads the dialog draft. A white worksheet surface keeps automatic
/// and explicit border colors faithful in both light and dark application themes.
pub(crate) fn sample(ui: &mut Ui, borders: &Borders, theme: &Theme) {
    ui.add_space(8.0);
    ui.label("Preview");
    let (area, response) = ui.allocate_exact_size(vec2(248.0, 104.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Border preview"));
    let t = Tokens::get(ui.ctx());
    ui.painter().rect_filled(area, 4.0, t.grid_bg);
    ui.painter().rect_stroke(area, 4.0, Stroke::new(1.0, t.input_border), StrokeKind::Inside);
    let rect = area.shrink2(vec2(30.0, 20.0));
    let edges = [
        (borders.top, [rect.left_top(), rect.right_top()]),
        (borders.bottom, [rect.left_bottom(), rect.right_bottom()]),
        (borders.left, [rect.left_top(), rect.left_bottom()]),
        (borders.right, [rect.right_top(), rect.right_bottom()]),
        (borders.diag_down, [rect.left_top(), rect.right_bottom()]),
        (borders.diag_up, [rect.left_bottom(), rect.right_top()]),
    ];
    for (line, points) in edges.iter().take(4) {
        if line.is_none() {
            ui.painter().extend(egui::Shape::dotted_line(points, Color32::from_gray(190), 4.0, 0.5));
        }
    }
    for (line, points) in edges {
        if !line.is_none() {
            let color = line.color.resolve(theme).map(theme::color32).unwrap_or(Color32::BLACK);
            paint_border(ui.painter(), points, line.style, color);
        }
    }
}

/// The picture of border `kind` (a `home.borders` preset) in `rect`, as KhianKrub draws its border
/// buttons: a two-by-two cell whose lines `kind` sets are solid and the rest light solid guides.
pub(crate) fn paint_kind(p: &egui::Painter, rect: Rect, kind: &str, ink: Color32) {
    let size = rect.width().min(rect.height());
    if !size.is_finite() || size <= 0.5 {
        return;
    }
    let scale = size / 24.0;
    let origin = rect.center() - vec2(size, size) * 0.5;
    let pt = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let solid = Stroke::new((1.45 * scale).max(0.85), ink);
    let guide = Stroke::new((1.0 * scale).max(0.8), ink.gamma_multiply(0.42));
    let edge = |a: (f32, f32), b: (f32, f32), on: bool| {
        p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], if on { solid } else { guide });
    };
    let outer = matches!(kind, "all" | "outside");
    let inner = matches!(kind, "all" | "inside");
    edge((4.0, 4.0), (20.0, 4.0), outer || kind == "top");
    edge((4.0, 20.0), (20.0, 20.0), outer || kind == "bottom");
    edge((4.0, 4.0), (4.0, 20.0), outer || kind == "left");
    edge((20.0, 4.0), (20.0, 20.0), outer || kind == "right");
    edge((4.0, 12.0), (20.0, 12.0), inner || kind == "insideHorizontal");
    edge((12.0, 4.0), (12.0, 20.0), inner || kind == "insideVertical");
    match kind {
        "diagonalDown" => edge((4.0, 4.0), (20.0, 20.0), true),
        "diagonalUp" => edge((4.0, 20.0), (20.0, 4.0), true),
        _ => {}
    }
}
