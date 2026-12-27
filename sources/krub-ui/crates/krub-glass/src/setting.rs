//! The transparency setting: a slider from clear to solid with a line at 50%, the default, that the
//! handle settles on. The same in the three apps' Options.

use egui::style::HandleShape;
use egui::{Color32, CornerRadius, FontId, PointerButton, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

/// The setting's default, where the line is.
pub const DEFAULT: f32 = 0.5;
/// How near the line, in percent, a dragged or clicked handle settles on it.
const REACH: i32 = 3;
/// The control's width, without the value after it; less where there is less room.
pub const WIDTH: f32 = 260.0;
const ICON: f32 = 18.0;
const SPACE: f32 = 6.0;
/// Room for the value: "100%".
const VALUE: f32 = 36.0;
/// The narrowest the control gets.
const MIN_WIDTH: f32 = 100.0;
/// The size of the words under the slider.
const SMALL: f32 = 11.0;

/// The words and colours of the setting, from the app.
#[derive(Clone, Copy)]
pub struct Setting<'a> {
    /// Its name, for assistive technology.
    pub name: &'a str,
    /// The words under the slider's two ends.
    pub clear: &'a str,
    pub solid: &'a str,
    pub dim: Color32,
    pub accent: Color32,
}

/// `v` in whole percent, from 0 to 100; the default for junk.
fn percent(v: f32) -> i32 {
    if v.is_finite() { (v.clamp(0.0, 1.0) * 100.0).round() as i32 } else { percent(DEFAULT) }
}

/// Where the handle goes when the pointer puts it at `v`: a whole percent, and the default near it.
pub fn settle(v: f32) -> f32 {
    let p = percent(v);
    if (p - percent(DEFAULT)).abs() <= REACH { DEFAULT } else { p as f32 / 100.0 }
}

/// Half the handle's width, as egui draws it: the ends of the track it can't go past.
fn handle_radius(style: &egui::Style, track: Rect) -> f32 {
    let radius = track.height() / 2.5;
    match style.visuals.handle_shape {
        HandleShape::Circle => radius,
        HandleShape::Rect { aspect_ratio } => radius * aspect_ratio,
    }
}

impl Setting<'_> {
    /// Draws the control and changes `value` (0 clear, 1 solid). Pointing settles on the line; the
    /// arrow keys go through every percent; double-clicking the handle goes back to the default.
    pub fn show(&self, ui: &mut Ui, value: &mut f32) -> Response {
        let before = percent(*value);
        let mut v = before as f32 / 100.0;
        let width = (ui.available_width() - SPACE - VALUE).clamp(MIN_WIDTH, WIDTH);
        let mut out = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(SPACE, 4.0);
                let out = ui
                    .horizontal(|ui| {
                        if self.squares(ui, false).clicked() {
                            v = (percent(v) - 10).clamp(0, 100) as f32 / 100.0;
                        }
                        let r = self.slider(ui, &mut v, width);
                        if self.squares(ui, true).clicked() {
                            v = (percent(v) + 10).clamp(0, 100) as f32 / 100.0;
                        }
                        ui.label(egui::RichText::new(format!("{}%", percent(v))).size(12.0).strong().color(self.accent));
                        r
                    })
                    .inner;
                self.ends(ui, out.rect.center().x, width);
                out
            })
            .inner;
        if percent(v) != before {
            *value = v;
            out.mark_changed();
        }
        out
    }

    fn slider(&self, ui: &mut Ui, v: &mut f32, width: f32) -> Response {
        let was = *v;
        // The line is drawn before the slider, so the handle covers it.
        let line = ui.painter().add(Shape::Noop);
        ui.spacing_mut().slider_width = width - 2.0 * (ICON + SPACE);
        let r = ui
            .scope(|ui| {
                // A track that shows on any theme's cards; solid, so the line stays behind the handle.
                let track = crate::over(self.dim, 0.3, ui.visuals().panel_fill);
                ui.visuals_mut().widgets.inactive.bg_fill = track;
                ui.add(egui::Slider::new(v, 0.0..=1.0).step_by(0.01).smart_aim(false).show_value(false))
            })
            .inner;
        let x = r.rect.center().x;
        let half = r.rect.height() / 2.0 - 1.0;
        let y = r.rect.center().y;
        ui.painter().set(line, Shape::line_segment([pos2(x, y - half), pos2(x, y + half)], Stroke::new(1.5, self.dim)));
        *v = percent(*v) as f32 / 100.0;
        if r.interact_pointer_pos().is_some() {
            *v = settle(*v);
        }
        // Whether the last press and the one before it were on the handle: the first press of a
        // double-click moves the handle under the pointer, so only the press before tells.
        let id = r.id.with("on_handle");
        let (pressed, double, at) =
            ui.input(|i| (i.pointer.primary_pressed(), i.pointer.button_double_clicked(PointerButton::Primary), i.pointer.interact_pos()));
        if let Some(at) = at.filter(|p| r.rect.contains(*p)) {
            let radius = handle_radius(ui.style(), r.rect);
            let reach = radius + 2.0;
            let handle = r.rect.left() + radius + was * (r.rect.width() - 2.0 * radius);
            if pressed {
                let last = ui.data(|d| d.get_temp::<(bool, bool)>(id)).unwrap_or_default().1;
                ui.data_mut(|d| d.insert_temp(id, (last, (at.x - handle).abs() <= reach)));
            }
            if double && ui.data(|d| d.get_temp::<(bool, bool)>(id)).is_some_and(|(first, _)| first) {
                *v = DEFAULT;
            }
        }
        let (enabled, shown) = (ui.is_enabled(), f64::from(*v));
        r.widget_info(|| egui::WidgetInfo::slider(enabled, shown, self.name));
        r
    }

    /// Two overlapping squares: outlined at the clear end, filled at the solid end.
    /// Clicking steps the slider by -10% (clear) or +10% (solid).
    fn squares(&self, ui: &mut Ui, solid: bool) -> Response {
        let (r, resp) = ui.allocate_exact_size(vec2(ICON, ICON), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r.expand(2.0), CornerRadius::same(4), self.dim.gamma_multiply(0.15));
        }
        let base = if resp.hovered() { self.accent } else { self.dim };
        for (at, ink) in [(vec2(1.0, 2.0), base.gamma_multiply(0.55)), (vec2(7.0, 7.0), base)] {
            let square = Rect::from_min_size(r.min + at, vec2(9.0, 9.0));
            if solid {
                ui.painter().rect_filled(square, CornerRadius::same(2), ink);
            } else {
                ui.painter().rect_stroke(square, CornerRadius::same(2), Stroke::new(1.2, base), StrokeKind::Inside);
            }
        }
        let label = if solid { self.solid } else { self.clear };
        #[allow(deprecated)]
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label));
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(label)
    }

    /// The words under the two ends, and "50%" under the line at `x` where it has room.
    fn ends(&self, ui: &mut Ui, x: f32, width: f32) {
        let size = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), FontId::proportional(SMALL), self.dim).size();
        let (clear, solid, half) = (size(self.clear), size(self.solid), size("50%"));
        let gap = 10.0;
        // Where the two don't fit on one line, the solid end's words go under the other's.
        let one_line = clear.x + gap + solid.x <= width + SPACE + VALUE;
        let (w, h) =
            if one_line { (width.max(clear.x + gap + solid.x), clear.y.max(solid.y)) } else { (width.max(clear.x).max(solid.x), clear.y + solid.y) };
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let below = if one_line { 0.0 } else { clear.y };
        let clear = Rect::from_min_size(r.min, clear);
        let solid = Rect::from_min_size(pos2(r.right() - solid.x, r.top() + below), solid);
        let middle = Rect::from_min_size(pos2(x - half.x / 2.0, r.top()), half);
        self.words(ui, clear, self.clear);
        if one_line && middle.left() >= clear.right() + gap && middle.right() <= solid.left() - gap {
            self.words(ui, middle, "50%");
        }
        self.words(ui, solid, self.solid);
    }

    fn words(&self, ui: &mut Ui, at: Rect, text: &str) {
        ui.put(at, egui::Label::new(egui::RichText::new(text).font(FontId::proportional(SMALL)).color(self.dim)).extend());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, Pos2, RawInput};

    struct Bench {
        ctx: Context,
        value: f32,
        time: f64,
        rect: Rect,
        id: Option<egui::Id>,
    }

    impl Bench {
        fn new(value: f32) -> Self {
            let mut b = Bench { ctx: Context::default(), value, time: 0.0, rect: Rect::NOTHING, id: None };
            b.frame(vec![]);
            b.frame(vec![]);
            b
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (mut value, mut seen) = (self.value, None);
            let mut out = self.ctx.run_ui(input, |ui| {
                let setting = Setting { name: "Transparency", clear: "Clear", solid: "Solid", dim: Color32::GRAY, accent: Color32::BLUE };
                let r = setting.show(ui, &mut value);
                seen = Some((r.rect, r.id));
            });
            out.textures_delta.clear();
            self.value = value;
            if let Some((rect, id)) = seen {
                (self.rect, self.id) = (rect, Some(id));
            }
        }

        fn at(&self, percent: f32) -> Pos2 {
            let radius = handle_radius(&self.ctx.global_style(), self.rect);
            pos2(self.rect.left() + radius + percent / 100.0 * (self.rect.width() - 2.0 * radius), self.rect.center().y)
        }

        fn button(&mut self, percent: f32, pressed: bool) {
            let pos = self.at(percent);
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
            ]);
        }

        fn click(&mut self, percent: f32) {
            self.button(percent, true);
            self.button(percent, false);
        }

        fn shown(&self) -> i32 {
            percent(self.value)
        }
    }

    #[test]
    fn a_dragged_handle_settles_on_the_line_and_leaves_it_again() {
        let mut b = Bench::new(0.2);
        b.button(20.0, true);
        for (to, want) in [(30, 30), (46, 46), (47, 50), (49, 50), (50, 50), (53, 50), (54, 54), (80, 80), (52, 50), (46, 46), (0, 0), (100, 100)] {
            let pos = b.at(to as f32);
            b.frame(vec![Event::PointerMoved(pos)]);
            assert_eq!(b.shown(), want, "dragged to {to}");
        }
        assert_eq!(settle(0.48), DEFAULT, "exactly the default, not near it");
    }

    #[test]
    fn a_click_near_the_line_settles_too() {
        for (at, want) in [(48.0, 50), (52.0, 50), (45.0, 45), (55.0, 55)] {
            let mut b = Bench::new(0.1);
            b.click(at);
            assert_eq!(b.shown(), want, "clicked at {at}");
        }
    }

    #[test]
    fn the_arrow_keys_go_through_every_value() {
        let mut b = Bench::new(0.45);
        if let Some(id) = b.id {
            b.ctx.memory_mut(|m| m.request_focus(id));
        }
        b.frame(vec![]);
        for (key, from, to) in [(Key::ArrowRight, 45, 56), (Key::ArrowLeft, 56, 44)] {
            let mut now: i32 = from;
            while now != to {
                b.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
                b.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
                now += (to - from).signum();
                assert_eq!(b.shown(), now);
            }
        }
    }

    #[test]
    fn double_clicking_the_handle_goes_back_to_the_default() {
        let mut b = Bench::new(0.8);
        b.click(80.0);
        assert_eq!(b.shown(), 80);
        b.click(80.0);
        assert_eq!(b.shown(), 50);
        // Elsewhere on the track it is two clicks.
        let mut b = Bench::new(0.8);
        b.click(20.0);
        b.click(20.0);
        assert_eq!(b.shown(), 20);
    }

    #[test]
    fn junk_shows_the_default() {
        assert_eq!((percent(f32::NAN), percent(-3.0), percent(9.0)), (50, 0, 100));
    }
}
