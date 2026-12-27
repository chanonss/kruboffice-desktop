//! Whether the blur is worth its time on this computer.

/// Frames slower than this (30 a second) are too slow.
const SLOW: f32 = 1.0 / 30.0;
/// Frames looked at before deciding.
const LOOK: usize = 40;
/// The blur goes when frames without it take less than this share of the time.
const WORTH: f32 = 0.7;
/// After finding that the blur isn't what is slow, frames before looking again.
const REST: usize = 1200;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    /// Blurring.
    #[default]
    On,
    /// Slow with the blur (the usual frame took this long): seeing how it goes without.
    Trying(f32),
    /// Too slow for the blur.
    Off,
    /// Slow without the blur too: it stays on, for this many frames before looking again.
    Kept(usize),
}

/// Watches how long frames take, and turns the blur off when it is what makes them slow.
#[derive(Clone, Debug, Default)]
pub struct Pace {
    state: State,
    times: Vec<f32>,
}

impl Pace {
    /// Whether to blur.
    pub fn blur(&self) -> bool {
        matches!(self.state, State::On | State::Kept(_))
    }

    /// A frame that followed on the last one took `dt` seconds.
    pub fn frame(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || self.state == State::Off {
            return;
        }
        if let State::Kept(left) = self.state {
            self.state = if left == 0 { State::On } else { State::Kept(left - 1) };
            return;
        }
        self.times.push(dt);
        if self.times.len() < LOOK {
            return;
        }
        let usual = median(&mut self.times);
        self.times.clear();
        self.state = match self.state {
            State::On if usual > SLOW => State::Trying(usual),
            State::Trying(with) if usual < with * WORTH => State::Off,
            State::Trying(_) => State::Kept(REST),
            other => other,
        };
    }
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}
