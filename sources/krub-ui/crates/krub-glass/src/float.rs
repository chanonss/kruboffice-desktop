//! Side panels floating over the document: where each lies, sliding in and out, and the room the
//! document keeps clear for them.

use egui::{Align, Area, Context, Id, Layout, Margin, Order, Pos2, Rect, Ui, UiBuilder, vec2};

use crate::{GAP, Glass, panel_rect, slide};

/// The room the side panels take beside the document (points), on the screen's left and right:
/// now, and once they stop sliding.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub left: f32,
    pub right: f32,
    pub left_to: f32,
    pub right_to: f32,
}

impl Sides {
    /// Whether a panel is sliding.
    pub fn moving(&self) -> bool {
        self.left != self.left_to || self.right != self.right_to
    }

    /// How much wider (or narrower) the document's room will be once they stop.
    pub fn to_come(&self) -> f32 {
        self.left + self.right - self.left_to - self.right_to
    }

    /// What of `area` no panel covers now, and once they stop.
    pub fn clear(&self, area: Rect) -> (Rect, Rect) {
        let between = |left: f32, right: f32| {
            let min = (area.min.x + left).min(area.max.x);
            Rect::from_min_max(egui::pos2(min, area.min.y), egui::pos2((area.max.x - right).max(min), area.max.y))
        };
        (between(self.left, self.right), between(self.left_to, self.right_to))
    }

    /// Find the place of the panel `spec` in `room` (the canvas below the ribbon and above the
    /// status bar), sliding when it is shown or hidden, and count it in the room taken. `None`
    /// when nothing of it shows.
    pub fn place(&mut self, ctx: &Context, room: Rect, spec: Spec) -> Option<Place> {
        let Spec { name, right, width, shown, animate } = spec;
        let at = slide(ctx, Id::NULL.with(("krub_side_pane_slide", name)), shown, animate);
        let each = width + GAP;
        let (now, to) = if right { (&mut self.right, &mut self.right_to) } else { (&mut self.left, &mut self.left_to) };
        let before = *now;
        *now += each * at;
        *to += if shown { each } else { 0.0 };
        if at <= 0.0 {
            ctx.data_mut(|d| d.remove::<Rect>(rect_id(name)));
            return None;
        }
        let rect = panel_rect(room, right, width, before / each, at);
        let rect = rect.translate(vec2(rect.min.x.round() - rect.min.x, 0.0));
        // A second panel slides out from behind the first.
        let mut clip = room;
        if right {
            clip.max.x -= before
        } else {
            clip.min.x += before
        }
        ctx.data_mut(|d| d.insert_temp(rect_id(name), rect));
        Some(Place { name, rect, clip, top: room.min.y })
    }
}

/// A side panel: which, on which side, how wide, whether it is to show, and whether it slides.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub right: bool,
    pub width: f32,
    pub shown: bool,
    pub animate: bool,
}

/// Where a side panel lies in this frame ([`Sides::place`]).
#[derive(Clone, Copy, Debug)]
pub struct Place {
    name: &'static str,
    pub rect: Rect,
    /// What of it may show.
    clip: Rect,
    /// The lower edge of the ribbon over it.
    top: f32,
}

/// The layer a panel is drawn on is called this.
#[allow(deprecated)] // egui 0.36 has only `new`
pub fn pane_id(name: &'static str) -> Id {
    Id::new(name)
}

pub(crate) fn rect_id(name: &'static str) -> Id {
    Id::NULL.with(("krub_side_pane_rect", name))
}

/// Where the panel `name` lies on the screen now; `None` while hidden.
pub fn pane_rect(ctx: &Context, name: &'static str) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(rect_id(name)))
}

/// Whether `pos` is over one of the panels `names` (the gap around a panel is the document's).
pub fn is_panel_point(ctx: &Context, names: &[&'static str], pos: Pos2) -> bool {
    names.iter().any(|n| pane_rect(ctx, n).is_some_and(|r| r.contains(pos)))
}

/// A press on the ribbon or a side panel (`chrome`) brings its layer to the front, over an open
/// window (Find and Replace, say): put the windows back above it.
pub fn keep_windows_above(ctx: &Context, chrome: &[Id]) {
    if !ctx.input(|i| i.pointer.any_pressed()) {
        return;
    }
    let windows: Vec<egui::LayerId> =
        ctx.memory(|m| m.layer_ids().filter(|l| l.order == Order::Middle && !chrome.contains(&l.id) && m.areas().is_visible(l)).collect());
    for w in windows {
        ctx.move_to_top(w);
    }
}

impl Glass {
    /// A side panel at `place`: a rounded sheet of this glass on a layer above the document, its
    /// content `margin` from its edge. It takes every click, drag and turn of the wheel on it.
    pub fn float<R>(&self, ctx: &Context, place: Place, opacity: f32, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
        let Place { name, rect, clip, top } = place;
        Area::new(pane_id(name))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .default_size(rect.size())
            .movable(false)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(clip);
                ui.expand_to_include_rect(rect);
                self.panel(ui, rect, ui.visuals().dark_mode, opacity, top);
                let mut inside = ui.new_child(UiBuilder::new().max_rect(rect - margin).layout(Layout::top_down(Align::Min)));
                inside.set_clip_rect(clip.intersect(rect.shrink(1.0)));
                add(&mut inside)
            })
            .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn spec(name: &'static str, right: bool, width: f32, shown: bool) -> Spec {
        Spec { name, right, width, shown, animate: false }
    }

    #[test]
    fn the_document_gets_what_the_panels_leave() {
        let ctx = Context::default();
        let room = Rect::from_min_max(pos2(0.0, 100.0), pos2(1440.0, 870.0));
        let mut s = Sides::default();
        let left = s.place(&ctx, room, spec("l", false, 236.0, true)).map(|p| p.rect);
        let right = s.place(&ctx, room, spec("r", true, 280.0, true)).map(|p| p.rect);
        assert_eq!(left, Some(Rect::from_min_max(pos2(8.0, 108.0), pos2(244.0, 862.0))));
        assert_eq!(right, Some(Rect::from_min_max(pos2(1152.0, 108.0), pos2(1432.0, 862.0))));
        assert_eq!(s.clear(room).0, Rect::from_min_max(pos2(244.0, 100.0), pos2(1152.0, 870.0)));
        assert!(!s.moving() && s.to_come() == 0.0);
        assert!(is_panel_point(&ctx, &["l", "r"], pos2(9.0, 200.0)));
        assert!(!is_panel_point(&ctx, &["l", "r"], pos2(4.0, 200.0)), "the gap is the document's");
        assert!(s.place(&ctx, room, spec("l", false, 236.0, false)).is_none());
        assert_eq!(pane_rect(&ctx, "l"), None);
    }

    #[test]
    fn a_room_smaller_than_the_panels_leaves_nothing_but_no_nonsense() {
        let s = Sides { left: 244.0, right: 288.0, left_to: 244.0, right_to: 288.0 };
        let c = s.clear(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 100.0))).0;
        assert!(c.width() >= 0.0 && c.max.x <= 300.0, "{c:?}");
    }
}
