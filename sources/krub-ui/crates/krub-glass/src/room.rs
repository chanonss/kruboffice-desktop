//! A window too narrow for a panel on both sides of the page: the left one gives way.

/// How much wider than needed the window must be before the panel comes back, so that it doesn't
/// flicker at the edge.
pub const SLACK: f32 = 24.0;

/// Closes one panel by itself when the window can't show both beside the page, and opens it again
/// when it can. A panel the person opens in a narrow window stays open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MakeRoom {
    narrow: bool,
    /// Both panels were wanted where only one fits.
    crowded: bool,
    /// This closed the panel, and the person hasn't opened it since.
    closed: bool,
}

impl MakeRoom {
    /// Whether the panel is to show in this frame. `window` is the window's width, `need` that of
    /// the page and both panels, `shown` whether the panel is open and `other` whether the
    /// panel on the other side is.
    pub fn step(&mut self, window: f32, need: f32, shown: bool, other: bool) -> bool {
        let edge = if self.narrow { need + SLACK } else { need };
        if window.is_finite() && need.is_finite() {
            self.narrow = window < edge;
        }
        let before = std::mem::replace(&mut self.crowded, self.narrow && other);
        if shown {
            self.closed = self.crowded && !before;
            return !self.closed;
        }
        let back = self.closed && !self.narrow;
        self.closed &= !back;
        back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEED: f32 = 1370.0;

    #[test]
    fn it_closes_when_narrow_and_comes_back_when_wide() {
        let mut m = MakeRoom::default();
        assert!(m.step(1440.0, NEED, true, true));
        assert!(!m.step(1369.0, NEED, true, true));
        assert!(!m.step(1375.0, NEED, false, true), "within the slack nothing changes");
        assert!(!m.step(1368.0, NEED, false, true));
        assert!(m.step(1400.0, NEED, false, true));
        assert!(m.step(1375.0, NEED, true, true), "nor on the way back");
    }

    #[test]
    fn a_panel_the_person_closed_stays_closed() {
        let mut m = MakeRoom::default();
        assert!(!m.step(1440.0, NEED, false, true));
        assert!(!m.step(1100.0, NEED, false, true));
        assert!(!m.step(1440.0, NEED, false, true));
    }

    #[test]
    fn a_panel_opened_by_hand_in_a_narrow_window_stays_until_wide_and_narrow_again() {
        let mut m = MakeRoom::default();
        assert!(!m.step(1100.0, NEED, true, true), "starting narrow");
        for w in [1100.0, 1000.0, 1300.0] {
            assert!(m.step(w, NEED, true, true), "{w}");
        }
        assert!(m.step(1440.0, NEED, true, true));
        assert!(!m.step(1100.0, NEED, true, true));
        // Opened, then closed by hand: it doesn't come back by itself.
        assert!(m.step(1100.0, NEED, true, true));
        assert!(!m.step(1100.0, NEED, false, true));
        assert!(!m.step(1440.0, NEED, false, true));
    }

    #[test]
    fn one_panel_alone_may_stay_and_the_second_one_takes_its_place() {
        let mut m = MakeRoom::default();
        assert!(m.step(1100.0, NEED, true, false));
        assert!(!m.step(1100.0, NEED, true, true), "the other panel is opened");
        assert!(!m.step(1100.0, NEED, false, false), "closing it brings nothing up over the page");
        assert!(m.step(1440.0, NEED, false, false));
    }

    #[test]
    fn a_width_that_is_no_number_changes_nothing() {
        let mut m = MakeRoom::default();
        assert!(m.step(f32::NAN, NEED, true, true));
        assert!(m.step(1440.0, f32::INFINITY, true, true));
    }
}
