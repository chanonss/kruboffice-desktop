//! A ribbon button and its ∨ as one button (owner, 2026-12-23): the measurements the three apps
//! draw it with ([`width`], [`parts`]), and the checks behind each app's `one_button` test. The
//! test points at each half and hands over what was painted.

use egui::epaint::ClippedShape;
use egui::{Color32, Pos2, Rect, Shape, pos2};

/// Room between each end of the button and what is drawn in it: the icon at the left, the ∨ at the
/// right. The lit shape's round ends take some of it (owner, 2026-12-23: a wider lit area).
pub const PAD: f32 = 9.0;
/// Room between the icon and the ∨.
const GAP: f32 = 5.0;
/// Width of the ∨.
const MARK: f32 = 6.0;

/// Width of a button with a ∨ whose icon is `icon` wide.
pub const fn width(icon: f32) -> f32 {
    PAD + icon + GAP + MARK + PAD
}

/// Where the parts of a button with a ∨ are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// A click here runs the command…
    pub main: Rect,
    /// …and here opens the menu.
    pub arrow: Rect,
    /// The middle of the icon.
    pub icon: Pos2,
    /// The middle of the ∨.
    pub mark: Pos2,
}

/// The parts of the button in `rect`, [`width`] wide for the same `icon`.
pub fn parts(rect: Rect, icon: f32) -> Parts {
    let y = rect.center().y;
    let edge = rect.max.x - PAD - MARK - GAP * 0.5;
    Parts {
        main: rect.with_max_x(edge),
        arrow: rect.with_min_x(edge),
        icon: pos2(rect.min.x + PAD + icon * 0.5, y),
        mark: pos2(rect.max.x - PAD - MARK * 0.5, y),
    }
}

/// How a button and the ∨ beside it look while the pointer is on one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// One lit shape behind both.
    One,
    /// Only one half is lit, a second shape shows inside, or a line stands before the ∨.
    Apart,
    /// Nothing is lit (a disabled button, or no button at all).
    Unlit,
}

/// The look of `main` and the `arrow` at its right in one painted frame.
pub fn look(shapes: &[ClippedShape], main: Rect, arrow: Rect) -> Look {
    let face = main.union(arrow);
    let (mut whole, mut parts, mut line) = (Vec::new(), Vec::new(), false);
    for s in shapes {
        visit(&s.shape, &mut |shape| match shape {
            Shape::Rect(r) if r.fill != Color32::TRANSPARENT && face.expand(1.5).contains_rect(r.rect) && r.rect.height() >= face.height() * 0.7 => {
                if r.rect.width() >= face.width() - 3.0 {
                    whole.push(r.fill);
                } else if r.rect.width() >= arrow.width() * 0.6 {
                    parts.push(r.fill);
                }
            }
            Shape::LineSegment { points: [a, b], .. } => {
                let between = (a.x - main.max.x).abs() < 3.0 && (a.x - b.x).abs() < 0.5;
                line |= between && face.contains(*a) && face.contains(*b) && (a.y - b.y).abs() >= face.height() * 0.5;
            }
            _ => {}
        });
    }
    // A half's own fill in the whole's colour can't be told from it.
    match whole.last() {
        Some(fill) if !line && parts.iter().all(|p| p == fill && fill.is_opaque()) => Look::One,
        None if parts.is_empty() && !line => Look::Unlit,
        _ => Look::Apart,
    }
}

/// The room left at each end of the lit shape behind `main` and `arrow` (the same rectangle twice
/// for a button that only opens a menu) by what is drawn in it. `None`: nothing is lit.
pub fn margins(shapes: &[ClippedShape], main: Rect, arrow: Rect) -> Option<[f32; 2]> {
    let face = main.union(arrow);
    let (mut lit, mut inside) = (None, Rect::NOTHING);
    for s in shapes {
        visit(&s.shape, &mut |shape| {
            let r = shape.visual_bounding_rect();
            if !r.is_positive() || !face.expand(1.5).contains_rect(r) {
                return;
            }
            if r.width() >= face.width() - 4.0 && r.height() >= face.height() * 0.7 {
                (lit, inside) = (Some(r), Rect::NOTHING);
            } else {
                inside = inside.union(r);
            }
        });
    }
    lit.filter(|_| inside.is_positive()).map(|lit| [inside.min.x - lit.min.x, lit.max.x - inside.max.x])
}

fn visit(shape: &Shape, f: &mut impl FnMut(&Shape)) {
    if let Shape::Vec(all) = shape {
        for s in all {
            visit(s, f);
        }
    } else {
        f(shape);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use egui::{Event, RawInput, Response, Sense, Ui, vec2};

    use super::*;

    const HOVER: Color32 = Color32::from_rgb(0xFD, 0xF3, 0xD2);

    fn undo(ui: &mut Ui) -> Response {
        let (r, resp) = ui.allocate_exact_size(crate::qat::BUTTON, Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 4.0, HOVER);
        }
        resp
    }

    /// The look with the pointer on each half in turn.
    fn looks(enabled: bool, joined: bool) -> [Look; 2] {
        let ctx = egui::Context::default();
        let mut rects = [Rect::NOTHING; 2];
        let mut frame = |at: Option<Pos2>| {
            let events = at.map(Event::PointerMoved).into_iter().collect();
            let input = RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 60.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                ui.horizontal(|ui| {
                    let mut both = |ui: &mut Ui| {
                        let main = undo(ui);
                        let arrow =
                            crate::qat::history_arrow(ui, crate::compat::scope_id(ui).with("arrow"), enabled, Color32::BLACK, Color32::GRAY, HOVER);
                        rects = [main.rect, arrow.rect];
                        (main, arrow)
                    };
                    if joined {
                        crate::qat::one_button(ui, enabled, HOVER, both);
                    } else {
                        both(ui);
                    }
                });
            });
            out.textures_delta.clear();
            (out.shapes, rects)
        };
        let (_, [main, arrow]) = frame(None);
        [main, arrow].map(|r| {
            frame(Some(pos2(r.center().x, r.center().y)));
            let (shapes, [m, a]) = frame(None);
            look(&shapes, m, a)
        })
    }

    #[test]
    fn the_parts_fill_the_button_and_leave_room_at_both_ends() {
        for icon in [20.0, 22.0] {
            let rect = Rect::from_min_size(pos2(7.0, 3.0), vec2(width(icon), 28.0));
            let p = parts(rect, icon);
            assert_eq!(p.main.union(p.arrow), rect);
            assert_eq!(p.main.max.x, p.arrow.min.x);
            assert_eq!(p.icon.x - icon * 0.5 - rect.min.x, PAD);
            assert_eq!(rect.max.x - p.mark.x - MARK * 0.5, PAD);
            assert!(p.main.max.x > p.icon.x + icon * 0.5 && p.arrow.min.x < p.mark.x - MARK * 0.5);
        }
    }

    #[test]
    fn undo_and_its_arrow_light_as_one_button() {
        assert_eq!(looks(true, true), [Look::One; 2]);
    }

    #[test]
    fn two_buttons_side_by_side_are_caught() {
        assert_eq!(looks(true, false), [Look::Apart; 2]);
    }
}
