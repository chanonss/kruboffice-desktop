//! Crop mode (Picture Format ▸ Crop): black crop handles on the picture's box. Dragging one moves
//! that side of the box over the picture, which stays where it is on the slide, so one side can
//! be cropped alone (feedback: "crop half of a picture"). Dragging inside the box moves the
//! picture under the crop. Both are one undo step each.
//!
//! The crop is stored as fractions of the image (left, top, right, bottom); the box shows the
//! part between them. All the maths here is in the box's own frame (before its rotation and
//! flips), where the box is `0..w × 0..h`.

use super::{Drag, Point, Result, Session, ShapeId, ShapeKind, Value, Xfrm, cmd, xfrm_of};

/// The smallest side a crop leaves, in points, so the box never folds over.
const MIN_SIDE: f64 = 2.0;
/// The engine keeps a crop at most this much of the image on one side (`picture.crop`).
const MAX_CROP: f64 = 0.95;
/// How far outside the image a side can be dragged (negative crop pads), as in `picture.crop`.
const MIN_CROP: f64 = -10.0;

/// The whole image in the box's own frame for a box `x` showing crop `c`: (left, top, right,
/// bottom). `None` when the crop leaves no image to measure from.
pub fn image_rect(x: &Xfrm, c: [f64; 4]) -> Option<[f64; 4]> {
    let [l, t, r, b] = c.map(|v| if v.is_finite() { v } else { 0.0 });
    let (fw, fh) = (1.0 - l - r, 1.0 - t - b);
    if fw <= 1e-6 || fh <= 1e-6 || !x.w.is_finite() || !x.h.is_finite() {
        return None;
    }
    let (iw, ih) = (x.w / fw, x.h / fh);
    Some([-l * iw, -t * ih, -l * iw + iw, -t * ih + ih])
}

/// The crop that shows the part `edges` (left, top, right, bottom, in the frame of box `x`) of the
/// image the box `x` shows with crop `c`.
fn crop_for(x: &Xfrm, c: [f64; 4], edges: [f64; 4]) -> Option<[f64; 4]> {
    let [il, it, ir, ib] = image_rect(x, c)?;
    let (iw, ih) = (ir - il, ib - it);
    let [el, et, er, eb] = edges;
    Some([(el - il) / iw, (et - it) / ih, (ir - er) / iw, (ib - eb) / ih])
}

/// The box that shows the part `edges` (in the frame of `x`) of `x`'s picture: same rotation
/// and flips, placed so the picture stays where it is on the slide.
fn box_for(x: &Xfrm, edges: [f64; 4]) -> Xfrm {
    let [el, et, er, eb] = edges;
    let (w, h) = ((er - el).max(MIN_SIDE), (eb - et).max(MIN_SIDE));
    let c = x.affine() * Point::new((el + er) / 2.0, (et + eb) / 2.0);
    Xfrm { x: c.x - w / 2.0, y: c.y - h / 2.0, w, h, ..*x }
}

/// Keep each side's crop within what the engine stores, and the part shown at least
/// [`MIN_SIDE`] wide, by moving the side being dragged (`moving`: left, top, right, bottom).
fn clamp_edges(x: &Xfrm, c: [f64; 4], mut e: [f64; 4], moving: [bool; 4]) -> [f64; 4] {
    let Some([il, it, ir, ib]) = image_rect(x, c) else { return [0.0, 0.0, x.w, x.h] };
    let (iw, ih) = (ir - il, ib - it);
    // The furthest out (padding) and in (crop) each side may go.
    let out = [il + MIN_CROP * iw, it + MIN_CROP * ih, ir - MIN_CROP * iw, ib - MIN_CROP * ih];
    let inn = [il + MAX_CROP * iw, it + MAX_CROP * ih, ir - MAX_CROP * iw, ib - MAX_CROP * ih];
    e[0] = e[0].clamp(out[0], inn[0]);
    e[1] = e[1].clamp(out[1], inn[1]);
    e[2] = e[2].clamp(inn[2], out[2]);
    e[3] = e[3].clamp(inn[3], out[3]);
    for (lo, hi) in [(0, 2), (1, 3)] {
        if e[hi] - e[lo] < MIN_SIDE {
            if moving[lo] && !moving[hi] {
                e[lo] = e[hi] - MIN_SIDE;
            } else {
                e[hi] = e[lo] + MIN_SIDE;
            }
        }
    }
    e
}

/// Box and crop after cropping to `new` a picture whose box is `x` with crop `old`, keeping the
/// picture where it is and its size: only the box changes (Format Picture ▸ Crop's fields).
pub fn recrop(x: &Xfrm, old: [f64; 4], new: [f64; 4]) -> Option<(Xfrm, [f64; 4])> {
    let [il, it, ir, ib] = image_rect(x, old)?;
    let (iw, ih) = (ir - il, ib - it);
    let n = new.map(|v| if v.is_finite() { v.clamp(MIN_CROP, MAX_CROP) } else { 0.0 });
    let edges = [il + n[0] * iw, it + n[1] * ih, ir - n[2] * iw, ib - n[3] * ih];
    let edges = clamp_edges(x, old, edges, [true; 4]);
    Some((box_for(x, edges), crop_for(x, old, edges)?))
}

/// Box and crop while crop handle `handle` (0..8: NW, N, NE, E, SE, S, SW, W) of box `x` with
/// crop `c` is dragged by `d` (in the box's own frame).
pub fn crop_handle(x: &Xfrm, c: [f64; 4], handle: u8, d: Point) -> Option<(Xfrm, [f64; 4])> {
    let moving = [matches!(handle, 0 | 6 | 7), matches!(handle, 0..=2), matches!(handle, 2..=4), matches!(handle, 4..=6)];
    let mut e = [0.0, 0.0, x.w, x.h];
    for (i, m) in moving.iter().enumerate() {
        if *m {
            e[i] += if i % 2 == 0 { d.x } else { d.y };
        }
    }
    let e = clamp_edges(x, c, e, moving);
    Some((box_for(x, e), crop_for(x, c, e)?))
}

/// The crop after moving the picture by `d` (box frame) under box `x` with crop `c`. The box
/// stays; the picture may not leave it uncovered, as in PowerPoint (a padded side stays padded).
pub fn crop_pan(x: &Xfrm, c: [f64; 4], d: Point) -> Option<[f64; 4]> {
    let [il, it, ir, ib] = image_rect(x, c)?;
    let (iw, ih) = (ir - il, ib - it);
    // The picture's left edge can go from `w - iw` (its right edge at the box's) to 0, unless it
    // is narrower than the box; the same downwards.
    let span = |lo: f64, size: f64, box_side: f64, delta: f64| {
        let (a, b) = if size >= box_side { (box_side - size, 0.0) } else { (0.0, box_side - size) };
        let start = lo.clamp(a.min(lo), b.max(lo));
        (start + delta).clamp(a.min(lo), b.max(lo))
    };
    let nl = span(il, iw, x.w, d.x);
    let nt = span(it, ih, x.h, d.y);
    Some([-nl / iw, -nt / ih, (nl + iw - x.w) / iw, (nt + ih - x.h) / ih])
}

impl Session {
    /// Enter or leave crop mode for picture `id` (`None` leaves it).
    pub fn set_crop_mode(&mut self, id: Option<ShapeId>) {
        self.tool.crop = id;
    }

    /// The picture in crop mode under the pointer at press, if the press starts a crop drag:
    /// a crop handle (`Some(handle)`) or the picture itself (`None`, moves it under the box).
    pub(super) fn begin_crop(&mut self, id: ShapeId, handle: Option<u8>, p: Point) -> Result<Value> {
        let st = self.doc()?;
        let Some(sh) = st.shape(id) else { return Ok(Value::Null) };
        let ShapeKind::Picture { fill } = &sh.kind else { return Ok(Value::Null) };
        let orig = xfrm_of(&st.doc, &st.selection, sh);
        let crop = fill.crop;
        self.begin("Crop");
        self.tool.drag = Some(Drag::Crop { id, handle, orig, crop, start: p });
        Ok(serde_json::json!({"crop": id.0}))
    }

    /// One step of a crop drag to slide point `p`.
    pub(super) fn drag_crop(&mut self, id: ShapeId, handle: Option<u8>, orig: Xfrm, crop: [f64; 4], start: Point, p: Point) -> Result<Value> {
        let inv = orig.affine().inverse();
        let d = inv * p - inv * start;
        let d = Point::new(d.x, d.y);
        let (nx, nc) = match handle {
            Some(h) => match crop_handle(&orig, crop, h, d) {
                Some(v) => v,
                None => return Ok(Value::Null),
            },
            None => match crop_pan(&orig, crop, d) {
                Some(c) => (orig, c),
                None => return Ok(Value::Null),
            },
        };
        self.edit(|doc, sel| {
            let list = crate::shapes_mut(doc, sel).ok_or_else(|| cmd::bad("picture.crop", "no slide"))?;
            if let Some(sh) = deckcraft_model::find_shape_mut(list, id) {
                sh.xfrm = Some(nx);
                if let ShapeKind::Picture { fill } = &mut sh.kind {
                    fill.crop = nc;
                }
            }
            Ok(())
        })?;
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn dragging_the_right_handle_crops_the_right_side_only() {
        // A 200 × 100 picture, uncropped. Drag the right handle 100 pt in: half is cropped off.
        let x = Xfrm::new(50.0, 50.0, 200.0, 100.0);
        let (nx, c) = crop_handle(&x, [0.0; 4], 3, Point::new(-100.0, 0.0)).unwrap();
        assert!(close(nx.x, 50.0) && close(nx.y, 50.0) && close(nx.w, 100.0) && close(nx.h, 100.0), "{nx:?}");
        assert!(close(c[0], 0.0) && close(c[1], 0.0) && close(c[2], 0.5) && close(c[3], 0.0), "{c:?}");
    }

    #[test]
    fn dragging_the_left_handle_keeps_the_picture_in_place() {
        let x = Xfrm::new(0.0, 0.0, 200.0, 100.0);
        let (nx, c) = crop_handle(&x, [0.0; 4], 7, Point::new(50.0, 0.0)).unwrap();
        assert!(close(nx.x, 50.0) && close(nx.w, 150.0), "{nx:?}");
        assert!(close(c[0], 0.25) && close(c[2], 0.0), "{c:?}");
        // Back out again from there: the crop comes back to nothing.
        let (nx2, c2) = crop_handle(&nx, c, 7, Point::new(-50.0, 0.0)).unwrap();
        assert!(close(nx2.x, 0.0) && close(nx2.w, 200.0) && close(c2[0], 0.0), "{nx2:?} {c2:?}");
    }

    #[test]
    fn a_corner_crops_two_sides() {
        let x = Xfrm::new(0.0, 0.0, 100.0, 100.0);
        let (nx, c) = crop_handle(&x, [0.0; 4], 4, Point::new(-20.0, -40.0)).unwrap();
        assert!(close(nx.w, 80.0) && close(nx.h, 60.0) && close(nx.x, 0.0) && close(nx.y, 0.0), "{nx:?}");
        assert!(close(c[2], 0.2) && close(c[3], 0.4), "{c:?}");
    }

    #[test]
    fn a_crop_cannot_fold_the_box_over() {
        let x = Xfrm::new(0.0, 0.0, 100.0, 100.0);
        let (nx, c) = crop_handle(&x, [0.0; 4], 3, Point::new(-500.0, 0.0)).unwrap();
        assert!(nx.w >= MIN_SIDE - 1e-9 && c[2] <= MAX_CROP + 1e-9 && close(nx.x, 0.0), "{nx:?} {c:?}");
    }

    #[test]
    fn a_rotated_picture_crops_along_its_own_side() {
        // Turned 90°: its right side (box frame) faces down on the slide. Cropping it keeps the
        // left side where it was on the slide.
        let x = Xfrm { x: 0.0, y: 0.0, w: 200.0, h: 100.0, rot: 90.0, ..Default::default() };
        let left_mid = x.affine() * Point::new(0.0, 50.0);
        let (nx, c) = crop_handle(&x, [0.0; 4], 3, Point::new(-100.0, 0.0)).unwrap();
        let left_mid2 = nx.affine() * Point::new(0.0, 50.0);
        assert!((left_mid - left_mid2).hypot() < 1e-6, "{left_mid:?} {left_mid2:?}");
        assert!(close(c[2], 0.5) && close(nx.w, 100.0), "{c:?}");
    }

    #[test]
    fn a_flipped_picture_crops_the_side_that_was_dragged() {
        // Flipped: the image's left side is on the slide's right. Its handle 7 (local left) is on
        // the right of the screen; cropping it keeps the other side put.
        let x = Xfrm { x: 0.0, y: 0.0, w: 200.0, h: 100.0, flip_h: true, ..Default::default() };
        let far = x.affine() * Point::new(200.0, 50.0);
        let (nx, c) = crop_handle(&x, [0.0; 4], 7, Point::new(100.0, 0.0)).unwrap();
        assert!((far - nx.affine() * Point::new(nx.w, 50.0)).hypot() < 1e-6);
        assert!(close(c[0], 0.5) && nx.flip_h, "{c:?}");
    }

    #[test]
    fn recrop_keeps_the_picture_size() {
        // Crop the left half off by number: the box halves, the picture doesn't stretch.
        let x = Xfrm::new(0.0, 0.0, 200.0, 100.0);
        let (nx, c) = recrop(&x, [0.0; 4], [0.5, 0.0, 0.0, 0.0]).unwrap();
        assert!(close(nx.x, 100.0) && close(nx.w, 100.0) && close(nx.h, 100.0), "{nx:?}");
        assert!(close(c[0], 0.5), "{c:?}");
        // And back: the whole picture again.
        let (nx, c) = recrop(&nx, c, [0.0; 4]).unwrap();
        assert!(close(nx.x, 0.0) && close(nx.w, 200.0) && close(c[0], 0.0), "{nx:?} {c:?}");
    }

    #[test]
    fn panning_moves_the_picture_under_the_box() {
        // The right half shows; move the picture right by 50: the crop shifts a quarter left.
        let x = Xfrm::new(0.0, 0.0, 100.0, 100.0);
        let c = crop_pan(&x, [0.5, 0.0, 0.0, 0.0], Point::new(50.0, 0.0)).unwrap();
        assert!(close(c[0], 0.25) && close(c[2], 0.25), "{c:?}");
        // It stops where the picture's edge meets the box's.
        let c = crop_pan(&x, [0.5, 0.0, 0.0, 0.0], Point::new(500.0, 0.0)).unwrap();
        assert!(close(c[0], 0.0) && close(c[2], 0.5), "{c:?}");
    }
}
