//! Original border diagrams, painted with the same strokes as worksheet cells.

use egui::{Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use gridcraft_engine::model::{BorderStyle, Borders, Theme};

use crate::grid::paint_border;
use crate::theme::{self, Tokens};

/// Active/inactive colours for KrubOffice border diagrams: navy active edges over 55% yellow
/// guides (45% yellow + light navy on dark surfaces), staying legible on low-contrast screens.
fn border_diagram_colors(ctx: &egui::Context, ink: Color32) -> (Color32, Color32) {
    let dark = ctx.theme() == egui::Theme::Dark;
    let disabled = ink == Tokens::get(ctx).text_disabled || ink.a() < 200;
    if disabled {
        return (ink, ink.gamma_multiply(0.45));
    }
    let active = if dark { Color32::from_rgb(0x7A, 0xA7, 0xFF) } else { Color32::from_rgb(0x1E, 0x3A, 0x8A) };
    let guide = Color32::from_rgb(0xF2, 0xB7, 0x05).gamma_multiply(if dark { 0.45 } else { 0.55 });
    (active, guide)
}

/// A labelled menu button with a two-by-two diagram to distinguish inside edges
/// from the selection outline. Labels stay available to accessibility tools.
pub(crate) fn preset_button(ui: &mut Ui, label: &str, preset: &str) -> Response {
    let response = ui.add(egui::Button::new("").frame(false).min_size(vec2(254.0, 26.0)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let t = Tokens::get(ui.ctx());
    let rect = Rect::from_center_size(pos2(response.rect.left() + 16.0, response.rect.center().y), vec2(20.0, 16.0));
    let (active_col, guide_col) = border_diagram_colors(ui.ctx(), if ui.is_enabled() { t.text } else { t.text_disabled });
    let lines = preset_lines(rect, preset);
    for (points, style) in lines {
        if style == BorderStyle::None {
            ui.painter().line_segment(points, Stroke::new(1.5, guide_col));
        }
    }
    for (points, style) in lines {
        match style {
            BorderStyle::None => {}
            BorderStyle::Thin => {
                ui.painter().line_segment(points, Stroke::new(1.5, active_col));
            }
            style => paint_border(ui.painter(), points, style, active_col),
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

/// The ribbon's Borders picture in `rect`: active lines in navy over 55% yellow guides.
pub(crate) fn paint_button(p: &egui::Painter, rect: Rect, preset: &str, ink: Color32) {
    let (active_col, guide_col) = border_diagram_colors(p.ctx(), ink);
    let lines = preset_lines(rect, preset);
    for (points, style) in lines {
        if style == BorderStyle::None {
            p.line_segment(points, Stroke::new(1.5, guide_col));
        }
    }
    for (points, style) in lines {
        match style {
            BorderStyle::None => {}
            BorderStyle::Double => {
                for dy in [-2.5, 0.0] {
                    p.line_segment(points.map(|p| p + vec2(0.0, dy)), Stroke::new(1.2, active_col));
                }
            }
            style => {
                let width = if style == BorderStyle::Thick { 2.4 } else { 1.5 };
                p.line_segment(points, Stroke::new(width, active_col));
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
/// buttons: a two-by-two cell with navy active edges over 55% yellow guides at the same weight.
pub(crate) fn paint_kind(p: &egui::Painter, rect: Rect, kind: &str, ink: Color32) {
    let size = rect.width().min(rect.height());
    if !size.is_finite() || size <= 0.5 {
        return;
    }
    let scale = size / 24.0;
    let origin = rect.center() - vec2(size, size) * 0.5;
    let pt = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let (active_col, guide_col) = border_diagram_colors(p.ctx(), ink);
    let w = (1.8 * scale).max(1.4);
    let solid = Stroke::new(w, active_col);
    let guide = Stroke::new(w, guide_col);
    let outer = matches!(kind, "all" | "outside");
    let inner = matches!(kind, "all" | "inside");
    let edges = [
        ((4.0, 4.0), (20.0, 4.0), outer || kind == "top"),
        ((4.0, 20.0), (20.0, 20.0), outer || kind == "bottom"),
        ((4.0, 4.0), (4.0, 20.0), outer || kind == "left"),
        ((20.0, 4.0), (20.0, 20.0), outer || kind == "right"),
        ((4.0, 12.0), (20.0, 12.0), inner || kind == "insideHorizontal"),
        ((12.0, 4.0), (12.0, 20.0), inner || kind == "insideVertical"),
    ];
    for (a, b, on) in edges {
        if !on {
            p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], guide);
        }
    }
    for (a, b, on) in edges {
        if on {
            p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], solid);
        }
    }
    match kind {
        "diagonalDown" => {
            p.line_segment([pt(4.0, 4.0), pt(20.0, 20.0)], solid);
        }
        "diagonalUp" => {
            p.line_segment([pt(4.0, 20.0), pt(20.0, 4.0)], solid);
        }
        _ => {}
    }
}
