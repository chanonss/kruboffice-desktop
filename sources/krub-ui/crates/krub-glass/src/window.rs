//! A floating window of the glass: a rounded sheet with a header it is dragged by, over the
//! document, as wide as its page asks and as tall as what is in it (owner, 2026-12-23, draft A of
//! the File panel). It grows and shrinks smoothly from one page to the next.

use egui::{Align, Area, Context, Id, Layout, Order, Pos2, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::{GAP, Glass, ease_out, float};

/// A floating window's corner radius.
pub const WINDOW_RADIUS: f32 = 20.0;
/// The header's height.
pub const HEADER_H: f32 = 54.0;
/// The tallest a window's content gets before it scrolls.
pub const MAX_BODY: f32 = 650.0;
/// How long a window takes to open, and to go from one size to another.
const MOVE_SECS: f64 = 0.2;
/// The least room a window keeps for its content by moving up in a short application window.
const MIN_BODY: f32 = 320.0;
/// How far above its place a window starts when it opens.
const RISE: f32 = 12.0;

/// One floating window, in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// The window's name, also its layer's id ([`crate::pane_id`]).
    pub name: &'static str,
    /// The page it shows: each has a scroll position and a height of its own.
    pub page: Id,
    pub width: f32,
    /// The content's height when it fills the window by itself; `None` takes the height of the
    /// content, scrolling past [`MAX_BODY`].
    pub fill: Option<f32>,
    /// Where its top is until it is dragged (points from the top of the application window).
    pub top: f32,
    /// The transparency setting, 0 (clear) to 1 (solid).
    pub opacity: f32,
    pub animate: bool,
}

/// What a window remembers from frame to frame.
#[derive(Clone, Copy, Debug, Default)]
struct Memory {
    /// How far it was dragged from its place.
    moved: Vec2,
    /// The last pass it was drawn in: a window not drawn in the pass before opens anew.
    pass: u64,
    opened: f64,
    /// The size it goes from and to, and since when.
    from: Vec2,
    to: Vec2,
    since: f64,
}

impl Memory {
    fn size(&self, now: f64) -> Vec2 {
        let t = ((now - self.since) / MOVE_SECS).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * ease_out(t)
    }

    /// Go to `size` from `now` on, at once without `animate`.
    fn resize(&mut self, size: Vec2, now: f64, animate: bool) {
        if !animate {
            *self = Memory { from: size, to: size, since: now, ..*self };
        } else if (self.to - size).abs().max_elem() > 0.5 {
            *self = Memory { from: self.size(now), to: size, since: now, ..*self };
        }
    }
}

/// Where a window of `size` lies in `screen`: its top at `top` and its middle in the middle, moved
/// by `moved`, but never with its header out of reach. Returns the part of `moved` that counted.
fn place(screen: Rect, size: Vec2, top: f32, moved: Vec2) -> (Rect, Vec2) {
    let home = pos2(screen.center().x - size.x / 2.0, top);
    let (left, right) = (screen.min.x + GAP, (screen.max.x - GAP - size.x).max(screen.min.x + GAP));
    let (high, low) = (screen.min.y + GAP, (screen.max.y - GAP - HEADER_H).max(screen.min.y + GAP));
    let at: Pos2 = pos2((home.x + moved.x).clamp(left, right), (home.y + moved.y).clamp(high, low));
    (Rect::from_min_size(at, size), at - home)
}

/// The hairline under a window's `header`.
pub fn header_line(ui: &Ui, header: Rect) {
    let line = if ui.visuals().dark_mode { egui::Color32::from_white_alpha(30) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 26) };
    ui.painter().hline(header.x_range().shrink(1.0), header.max.y, egui::Stroke::new(1.0, line));
}

impl Glass {
    /// Draw the window: `head` in its header (the empty parts of which drag it) and `body` under
    /// it. Returns where it lies. Not drawing it for a frame closes it.
    pub fn window(&self, ctx: &Context, window: Window, head: impl FnOnce(&mut Ui), body: impl FnOnce(&mut Ui)) -> Rect {
        let Window { name, page, width, fill, top, opacity, animate } = window;
        let screen = ctx.content_rect();
        let key = Id::NULL.with(("krub_glass_window", name));
        let height_key = key.with(page);
        let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());

        let width = width.min(screen.width() - 2.0 * GAP).max(1.0);
        let top = (screen.min.y + top).min(screen.max.y - GAP - HEADER_H - MIN_BODY).max(screen.min.y + GAP);
        let room = (screen.max.y - GAP - top - HEADER_H).max(1.0);
        // The content's height, known from the last time this page was drawn.
        let measured: Option<f32> = ctx.data(|d| d.get_temp(height_key));
        let view = fill.or(measured).unwrap_or(MAX_BODY).min(if fill.is_some() { room } else { room.min(MAX_BODY) });

        let known: Option<Memory> = ctx.data(|d| d.get_temp(key));
        let mut m = known.unwrap_or_default();
        let opening = known.is_none() || pass > m.pass + 1;
        m.pass = pass;
        let size = vec2(width, HEADER_H + view);
        if opening {
            m.opened = if animate { now } else { f64::NEG_INFINITY };
            m.resize(size, now, false);
        } else if fill.is_some() || measured.is_some() {
            m.resize(size, now, animate);
        }
        let shown = ease_out(((now - m.opened) / MOVE_SECS).clamp(0.0, 1.0) as f32);
        let drawn = m.size(now);
        let (mut rect, moved) = place(screen, drawn, top, m.moved);
        m.moved = moved;
        rect = rect.translate(vec2(0.0, -RISE * (1.0 - shown)));
        if shown < 1.0 || drawn != m.to {
            ctx.request_repaint();
        }

        let area = Area::new(float::pane_id(name)).order(Order::Middle).fixed_pos(rect.min).default_size(rect.size());
        area.movable(false).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.expand_to_include_rect(rect);
            self.sheet(ui, rect, ui.visuals().dark_mode, opacity);
            ui.multiply_opacity(shown);

            let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER_H));
            // Before what is in the header, so its buttons and its field keep their own presses.
            let drag = ui.interact(header, key.with("drag"), Sense::click_and_drag());
            if drag.dragged() {
                m.moved += drag.drag_delta();
            }
            let inside = header.shrink2(vec2(12.0, 0.0));
            head(&mut ui.new_child(UiBuilder::new().max_rect(inside).layout(Layout::left_to_right(Align::Center))));
            header_line(ui, header);

            // Laid out at the size the window is going to, so nothing wraps anew on the way.
            // When the body scrolls, inset the scroll area from the right edge and bottom rounded
            // corner so the vertical scrollbar never sticks out past the 16 pt corner radius.
            let scrolling = measured.is_some_and(|h| h > view + 0.5);
            let scroll_inset_x = if scrolling { 4.0 } else { 0.0 };
            let scroll_inset_bottom = if scrolling { 10.0 } else { 0.0 };
            let under = Rect::from_min_size(pos2(rect.center().x - width / 2.0, header.max.y + 0.5), vec2(width, view));
            let mut content = ui.new_child(UiBuilder::new().max_rect(under).layout(Layout::top_down(Align::Min)));
            content.set_clip_rect(Rect::from_min_max(under.min, rect.max - vec2(0.0, 1.0)).intersect(rect.shrink(1.0)).intersect(screen));
            if fill.is_some() {
                body(&mut content);
                return;
            }
            let scroll_rect = Rect::from_min_max(
                under.min,
                pos2((under.max.x - scroll_inset_x).max(under.min.x + 1.0), (under.max.y - scroll_inset_bottom).max(under.min.y + 1.0)),
            );
            let mut scroll_ui = content.new_child(UiBuilder::new().max_rect(scroll_rect).layout(Layout::top_down(Align::Min)));
            let scroll =
                egui::ScrollArea::vertical().id_salt(height_key).auto_shrink([false, false]).max_height((view - scroll_inset_bottom).max(1.0));
            let out = scroll.show(&mut scroll_ui, |ui| {
                ui.set_width(ui.available_width());
                body(ui);
            });
            let height = out.content_size.y.ceil();
            if measured.is_none_or(|old| (old - height).abs() > 0.5) {
                ctx.data_mut(|d| d.insert_temp(height_key, height));
                ctx.request_repaint();
            }
        });
        ctx.data_mut(|d| {
            d.insert_temp(key, m);
            d.insert_temp(float::rect_id(name), rect);
        });
        rect
    }

    /// Forget where the window `name` lies, when it is closed: a click there is the document's.
    pub fn window_closed(ctx: &Context, name: &'static str) {
        ctx.data_mut(|d| d.remove::<Rect>(float::rect_id(name)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { min: Pos2::ZERO, max: pos2(1440.0, 900.0) };

    #[test]
    fn a_window_opens_in_the_middle_and_keeps_its_header_in_reach() {
        let size = vec2(620.0, 500.0);
        let (r, moved) = place(SCREEN, size, 122.0, Vec2::ZERO);
        assert_eq!((r.min, moved), (pos2(410.0, 122.0), Vec2::ZERO));
        // Dragged far away it stops at the edges, and coming back it moves at once.
        let (r, moved) = place(SCREEN, size, 122.0, vec2(5000.0, 5000.0));
        assert_eq!(r.min, pos2(1440.0 - GAP - 620.0, 900.0 - GAP - HEADER_H));
        assert_eq!(place(SCREEN, size, 122.0, moved).0, r);
        let (r, _) = place(SCREEN, size, 122.0, vec2(-5000.0, -5000.0));
        assert_eq!(r.min, pos2(GAP, GAP));
        // An application window smaller than it: no nonsense.
        let (r, _) = place(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 40.0)), size, 8.0, Vec2::ZERO);
        assert_eq!(r.min, pos2(GAP, GAP));
    }

    #[test]
    fn it_goes_smoothly_from_one_size_to_another_or_at_once() {
        let mut m = Memory::default();
        m.resize(vec2(600.0, 300.0), 0.0, false);
        assert_eq!(m.size(0.0), vec2(600.0, 300.0));
        m.resize(vec2(860.0, 600.0), 1.0, true);
        assert_eq!(m.size(1.0), vec2(600.0, 300.0));
        let half = m.size(1.1);
        assert!(half.x > 600.0 && half.x < 860.0);
        // Turned round on the way: from where it is.
        m.resize(vec2(600.0, 300.0), 1.1, true);
        assert_eq!(m.size(1.1), half);
        assert_eq!(m.size(9.0), vec2(600.0, 300.0));
        m.resize(vec2(700.0, 200.0), 9.0, false);
        assert_eq!(m.size(9.0), vec2(700.0, 200.0));
    }

    #[test]
    fn it_takes_the_height_of_its_content_and_scrolls_past_the_most() {
        let ctx = Context::default();
        let glass = Glass::new(None);
        let show = |height: f32| {
            let mut rect = Rect::NOTHING;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(SCREEN), ..Default::default() };
                ctx.begin_pass(input);
                let w = Window { name: "w", page: Id::NULL.with(height as i32), width: 620.0, fill: None, top: 122.0, opacity: 0.5, animate: false };
                rect = glass.window(
                    &ctx,
                    w,
                    |_| {},
                    |ui| {
                        ui.allocate_space(vec2(100.0, height));
                    },
                );
                ctx.end_pass().textures_delta.clear();
            }
            rect
        };
        assert!((show(200.0).height() - HEADER_H - 200.0).abs() < 2.0);
        assert_eq!(show(5000.0).height(), HEADER_H + MAX_BODY);
        assert_eq!(crate::pane_rect(&ctx, "w").map(|r| r.width()), Some(620.0));
        Glass::window_closed(&ctx, "w");
        assert_eq!(crate::pane_rect(&ctx, "w"), None);
    }
}
