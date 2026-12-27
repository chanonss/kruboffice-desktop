//! Colours to choose from, round everywhere (owner, 2026-12-23): the menus of colours, the chips
//! that show a colour now, and the free choice of one. The three apps draw every such place with
//! this, so the sizes, the thin line round a colour, and the gold ring of the chosen one are the
//! same. `pane_guard::check_swatches` finds the ones that aren't.

use egui::ecolor::Hsva;
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::compat::Role;
use crate::kit::Colors;

/// A colour's place in a menu of colours; the circle is [`RING`] smaller on each side.
pub const CELL: f32 = 20.0;
/// The narrowest place in a pane without room for [`CELL`].
pub const MIN_CELL: f32 = 16.0;
/// A colour's place where there are only a few, such as the highlighters.
pub const LARGE_CELL: f32 = 26.0;
/// Between two places, across and down.
pub const GAP: f32 = 2.0;
/// A colour shown beside a name or a box.
pub const CHIP: f32 = 16.0;
/// The room around the circle for the ring of the chosen colour.
pub const RING: f32 = 2.0;

/// The side of a place when `columns` of them share `width`.
pub fn cell_for(width: f32, columns: usize) -> f32 {
    let n = columns.max(1) as f32;
    ((width - (n - 1.0) * GAP) / n).floor().clamp(MIN_CELL, CELL)
}

/// The thin line round a colour: it shows white on a light pane and black on a dark one.
fn outline(ui: &Ui) -> Stroke {
    let ink = Colors::of(ui).text;
    Stroke::new(1.0, dim(ui, Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 84)))
}

fn dim(ui: &Ui, c: Color32) -> Color32 {
    if ui.is_enabled() { c } else { c.gamma_multiply(0.5) }
}

fn radius(r: Rect) -> f32 {
    (r.width().min(r.height()) / 2.0).max(0.0)
}

/// Paints a colour as a circle in the middle of `r`; `None` (no colour) is an empty circle with a
/// line across.
pub fn dot(ui: &Ui, r: Rect, color: Option<Color32>) {
    let (at, d) = (r.center(), radius(r));
    match color {
        Some(c) => {
            ui.painter().circle(at, d - 0.5, dim(ui, c), outline(ui));
        }
        None => {
            let ink = Stroke::new(1.0, dim(ui, Colors::of(ui).muted));
            let k = (d - 0.5) * std::f32::consts::FRAC_1_SQRT_2;
            ui.painter().circle_stroke(at, d - 0.5, ink);
            ui.painter().line_segment([at + vec2(-k, k), at + vec2(k, -k)], ink);
        }
    }
}

/// A set of colours as a row of circles in the middle of `r`, apart from each other where there is
/// room and overlapping where there is not.
pub fn dots(ui: &Ui, r: Rect, colors: &[Color32]) {
    let d = r.height().min(r.width()).max(0.0);
    let step = match colors.len() {
        0 | 1 => 0.0,
        n => (d + GAP).min((r.width() - d) / (n - 1) as f32).max(0.0),
    };
    let left = r.center().x - (step * colors.len().saturating_sub(1) as f32 + d) / 2.0;
    for (i, c) in colors.iter().enumerate() {
        dot(ui, Rect::from_min_size(egui::pos2(left + step * i as f32, r.center().y - d / 2.0), Vec2::splat(d)), Some(*c));
    }
}

/// Several colours as the slices of one circle (a theme's, or those of the authors).
pub fn slices(ui: &Ui, r: Rect, colors: &[Color32]) {
    let (at, d) = (r.center(), radius(r) - 0.5);
    let n = colors.len();
    if n < 2 {
        return dot(ui, r, colors.first().copied());
    }
    let mut mesh = egui::Mesh::default();
    const STEPS: usize = 48;
    for (i, c) in colors.iter().enumerate() {
        let ink = dim(ui, *c);
        let steps = (STEPS / n).max(2);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(at, ink);
        for k in 0..=steps {
            let turn = (i as f32 + k as f32 / steps as f32) / n as f32;
            mesh.colored_vertex(at + d * Vec2::angled(turn * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2), ink);
            if k > 0 {
                mesh.add_triangle(base, base + k as u32, base + k as u32 + 1);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().circle_stroke(at, d, outline(ui));
}

/// A circle whose colour changes across it: `color` gives it at a point, from -1 to 1 each way.
/// A see-through colour lies on white.
pub fn shaded(ui: &Ui, r: Rect, color: impl Fn(Vec2) -> Color32) {
    const RINGS: u32 = 6;
    const STEPS: u32 = 32;
    let (at, d) = (r.center(), radius(r) - 0.5);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(at, dim(ui, color(Vec2::ZERO)));
    for ring in 1..=RINGS {
        for k in 0..STEPS {
            let v = Vec2::angled(k as f32 / STEPS as f32 * std::f32::consts::TAU) * (ring as f32 / RINGS as f32);
            mesh.colored_vertex(at + v * d, dim(ui, color(v)));
            let next = (k + 1) % STEPS;
            let (a, b) = (1 + (ring - 1) * STEPS + k, 1 + (ring - 1) * STEPS + next);
            if ring == 1 {
                mesh.add_triangle(0, a, b);
            } else {
                mesh.add_triangle(a - STEPS, a, b);
                mesh.add_triangle(a - STEPS, b, b - STEPS);
            }
        }
    }
    ui.painter().circle_filled(at, d, dim(ui, Color32::WHITE));
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().circle_stroke(at, d, outline(ui));
}

/// The ring round a colour that is chosen (`on`), under the pointer or has the keyboard.
pub fn ring(ui: &Ui, r: Rect, resp: &Response, on: bool) {
    let live = ui.is_enabled() && (resp.hovered() || resp.has_focus());
    if on || live {
        ui.painter().circle_stroke(r.center(), radius(r) - 1.0, Stroke::new(if on { 2.0 } else { 1.5 }, dim(ui, Colors::of(ui).gold_border)));
    }
}

/// A colour to choose: the whole square place takes the click. `name` says it to a pointer that
/// rests on it and to assistive technology; `on` is the chosen one.
pub fn button(ui: &mut Ui, cell: f32, color: Option<Color32>, name: &str, on: bool) -> Response {
    drawn_button(ui, cell, name, on, |ui, r| dot(ui, r, color))
}

/// [`button`] with something else drawn in the circle's place ([`shaded`] or [`slices`]).
pub fn drawn_button(ui: &mut Ui, cell: f32, name: &str, on: bool, draw: impl FnOnce(&Ui, Rect)) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(cell, cell), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, enabled, on, name));
    if ui.is_rect_visible(r) {
        draw(ui, r.shrink(RING + 0.5));
        ring(ui, r, &resp, on);
    }
    if name.is_empty() { resp } else { resp.on_hover_text(name) }
}

/// A colour shown where a line of text runs; it can't be clicked.
pub fn chip(ui: &mut Ui, color: Option<Color32>) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(CHIP, CHIP), Sense::hover());
    dot(ui, r, color);
    resp
}

/// The row above or below the colours for none of them ("No Fill", "Automatic"): its circle and
/// its name. `color` is what it stands for: `None` for no colour, or the one used by itself.
pub fn row(ui: &mut Ui, color: Option<Color32>, name: &str, on: bool) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let c = Colors::of(ui);
    let text = ui.painter().layout_no_wrap(name.to_string(), font, dim(ui, c.text));
    let wide = (CELL + 6.0 + text.size().x + 8.0).max((CELL * 10.0 + GAP * 9.0).min(ui.available_width()));
    let (r, resp) = ui.allocate_exact_size(vec2(wide, CELL + 4.0), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, enabled, on, name));
    if resp.hovered() && enabled {
        ui.painter().rect_filled(r, r.height() / 2.0, c.track);
    }
    let place = Rect::from_center_size(pos2(r.left() + CELL / 2.0, r.center().y), Vec2::splat(CELL));
    dot(ui, place.shrink(RING + 0.5), color);
    if on || resp.has_focus() {
        ring(ui, place, &resp, on);
    }
    ui.painter().galley(pos2(place.right() + 6.0, r.center().y - text.size().y / 2.0), text, c.text);
    resp
}

/// The chosen colour of a menu, given to the first place that shows it: the same colour can stand
/// among the theme's and the standard ones, and only one gets the ring.
#[derive(Clone, Copy, Debug)]
pub struct Chosen(Option<Color32>);

impl Chosen {
    pub fn new(color: Option<Color32>) -> Self {
        Chosen(color.map(|c| c.to_opaque()))
    }

    /// Whether `color` is the chosen one and has not been shown yet.
    pub fn take(&mut self, color: Color32) -> bool {
        let found = self.0 == Some(color.to_opaque());
        if found {
            self.0 = None;
        }
        found
    }
}

/// The round handle on a field or a bar of colours, filled with the colour it stands on.
pub fn handle(ui: &Ui, at: Pos2, color: Color32) {
    ui.painter().circle(at, 7.0, color.to_opaque(), Stroke::new(2.0, Color32::WHITE));
    ui.painter().circle_stroke(at, 8.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
}

/// Any colour: saturation across and brightness up, with the hues on a bar below, both `width`
/// wide. `names` are the field's and the bar's. Returns whether `color` changed.
pub fn picker(ui: &mut Ui, color: &mut Hsva, width: f32, names: [&str; 2]) -> bool {
    let line = outline(ui);
    let mut changed = false;
    let (field, resp) = ui.allocate_exact_size(vec2(width, (width * 0.6).round()), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(Role::Slider, true, names[0]));
    if let Some(p) = resp.interact_pointer_pos().filter(|_| field.is_positive()) {
        color.s = ((p.x - field.left()) / field.width()).clamp(0.0, 1.0);
        color.v = 1.0 - ((p.y - field.top()) / field.height()).clamp(0.0, 1.0);
        changed = true;
    }
    const N: u32 = 16;
    let mut mesh = egui::Mesh::default();
    for j in 0..=N {
        for i in 0..=N {
            let (s, v) = (i as f32 / N as f32, 1.0 - j as f32 / N as f32);
            mesh.colored_vertex(field.lerp_inside(vec2(s, 1.0 - v)), Color32::from(Hsva { h: color.h, s, v, a: 1.0 }));
            if i < N && j < N {
                let a = j * (N + 1) + i;
                mesh.add_triangle(a, a + 1, a + N + 1);
                mesh.add_triangle(a + 1, a + N + 2, a + N + 1);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(field, 0.0, line, egui::StrokeKind::Outside);

    ui.add_space(6.0);
    let (bar, resp) = ui.allocate_exact_size(vec2(width, 14.0), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(Role::Slider, true, names[1]));
    if let Some(p) = resp.interact_pointer_pos().filter(|_| bar.is_positive()) {
        // Short of the end, which is the first hue again.
        color.h = ((p.x - bar.left()) / bar.width()).clamp(0.0, 0.999);
        changed = true;
    }
    let mut mesh = egui::Mesh::default();
    for i in 0..=36u32 {
        let t = i as f32 / 36.0;
        let ink = Color32::from(Hsva { h: t, s: 1.0, v: 1.0, a: 1.0 });
        mesh.colored_vertex(bar.lerp_inside(vec2(t, 0.0)), ink);
        mesh.colored_vertex(bar.lerp_inside(vec2(t, 1.0)), ink);
        if i > 0 {
            let k = i * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(bar, 0.0, line, egui::StrokeKind::Outside);
    handle(ui, field.lerp_inside(vec2(color.s, 1.0 - color.v)), Color32::from(*color));
    handle(ui, bar.lerp_inside(vec2(color.h, 0.5)), Color32::from(Hsva { h: color.h, s: 1.0, v: 1.0, a: 1.0 }));
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_places_fit_a_menu_and_shrink_in_a_narrow_pane() {
        assert_eq!(cell_for(218.0, 10), CELL);
        assert_eq!(cell_for(900.0, 10), CELL);
        assert_eq!(cell_for(200.0, 10), 18.0);
        assert_eq!(cell_for(10.0, 10), MIN_CELL);
        assert_eq!(cell_for(f32::NAN, 0).max(MIN_CELL), MIN_CELL);
    }

    #[test]
    fn only_the_first_place_of_the_chosen_colour_has_the_ring() {
        let mut chosen = Chosen::new(Some(Color32::RED));
        assert!(!chosen.take(Color32::BLUE));
        assert!(chosen.take(Color32::RED));
        assert!(!chosen.take(Color32::RED));
        assert!(!Chosen::new(None).take(Color32::RED));
    }

    /// Everything a place of a menu draws, for one frame.
    fn shapes(add: impl Fn(&mut Ui)) -> Vec<egui::Shape> {
        fn flat(s: egui::Shape, out: &mut Vec<egui::Shape>) {
            match s {
                egui::Shape::Vec(v) => v.into_iter().for_each(|s| flat(s, out)),
                s => out.push(s),
            }
        }
        let mut out = Vec::new();
        let ctx = egui::Context::default();
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        full.textures_delta.clear();
        full.shapes.into_iter().for_each(|s| flat(s.shape, &mut out));
        out
    }

    #[test]
    fn a_colour_is_a_circle_with_a_line_round_it() {
        let drawn = shapes(|ui| {
            button(ui, CELL, Some(Color32::RED), "Red", true);
        });
        let circles: Vec<_> = drawn
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Circle(c) => Some(c),
                _ => None,
            })
            .collect();
        assert!(circles.iter().any(|c| c.fill == Color32::RED && c.stroke.width > 0.0));
        assert!(circles.iter().any(|c| c.fill == Color32::TRANSPARENT && c.stroke.width == 2.0), "the ring of the chosen one");
        let square = |s: &egui::Shape| matches!(s, egui::Shape::Rect(r) if r.fill == Color32::RED);
        assert!(!drawn.iter().any(square));
        // No colour: a line across an empty circle.
        let none = shapes(|ui| {
            button(ui, CELL, None, "No Fill", false);
        });
        assert!(none.iter().any(|s| matches!(s, egui::Shape::LineSegment { .. })));
    }
}
