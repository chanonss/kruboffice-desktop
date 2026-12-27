//! A panel sliding in from its edge and out again.

use egui::{Context, Id};

/// How long a panel takes to slide in or out.
pub const SLIDE_SECS: f64 = 0.28;

/// Fast at first, slowing down to its place.
pub fn ease_out(t: f32) -> f32 {
    let left = 1.0 - t.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// Where one panel is on its way: 0 is out of sight, 1 in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    from: f32,
    to: f32,
    start: f64,
}

impl Slide {
    /// At rest, shown or not.
    pub fn at_rest(shown: bool) -> Slide {
        let v = if shown { 1.0 } else { 0.0 };
        Slide { from: v, to: v, start: 0.0 }
    }

    /// The place at `now`.
    pub fn at(&self, now: f64) -> f32 {
        let t = ((now - self.start) / SLIDE_SECS).clamp(0.0, 1.0) as f32;
        if self.from == self.to { self.to } else { self.from + (self.to - self.from) * ease_out(t) }
    }

    /// Whether it still moves at `now`.
    pub fn moving(&self, now: f64) -> bool {
        self.at(now) != self.to
    }

    /// Show or hide it from `now` on: from where it is, or at once without `animate`.
    pub fn show(&mut self, shown: bool, now: f64, animate: bool) {
        let to = if shown { 1.0 } else { 0.0 };
        if !animate {
            *self = Slide::at_rest(shown);
        } else if self.to != to {
            *self = Slide { from: self.at(now), to, start: now };
        }
    }
}

/// The place (0 to 1) of the panel `id`, which should be `shown` or not. A panel seen for the
/// first time is where it should be; later changes slide with `animate`, asking for the frames.
pub fn slide(ctx: &Context, id: Id, shown: bool, animate: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let mut s = ctx.data(|d| d.get_temp::<Slide>(id)).unwrap_or(Slide::at_rest(shown));
    s.show(shown, now, animate);
    ctx.data_mut(|d| d.insert_temp(id, s));
    if s.moving(now) {
        ctx.request_repaint();
    }
    s.at(now)
}
