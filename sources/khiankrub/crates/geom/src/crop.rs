//! How much of a picture a crop may take away. A crop is left, top, right and bottom fractions of
//! the source; the commands, crop mode, the renderer and the PDF writer share these limits.

/// The least of the source's width (and height) a crop leaves visible.
pub const MIN_CROP_VISIBLE: f32 = 0.01;

/// `crop` within what can be shown: no side is negative or not a number, and opposite sides
/// together leave at least [`MIN_CROP_VISIBLE`]. The right (bottom) side gives way to the left (top).
pub fn crop_limited(crop: [f32; 4]) -> [f32; 4] {
    let most = 1.0 - MIN_CROP_VISIBLE;
    let [l, t, r, b] = crop.map(|v| if v.is_finite() { v.clamp(0.0, most) } else { 0.0 });
    [l, t, r.min((most - l).max(0.0)), b.min((most - t).max(0.0))]
}

/// The part of the source still visible between opposite sides cropped `lo` and `hi`.
pub fn crop_visible(lo: f32, hi: f32) -> f32 {
    (1.0 - lo - hi).max(MIN_CROP_VISIBLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crop_may_take_all_but_a_sliver() {
        assert_eq!(crop_limited([0.8, 0.0, 0.1, 0.95]), [0.8, 0.0, 0.1, 0.95]);
        let c = crop_limited([9.0, 0.6, 0.5, 0.6]);
        assert_eq!([c[0], c[1], c[2]], [0.99, 0.6, 0.0]);
        assert!((c[3] - 0.39).abs() < 1e-6, "{c:?}");
        assert_eq!(crop_limited([f32::NAN, -1.0, f32::INFINITY, 0.0]), [0.0; 4]);
    }

    #[test]
    fn the_visible_part_is_never_empty() {
        assert!((crop_visible(0.5, 0.25) - 0.25).abs() < 1e-6);
        assert_eq!(crop_visible(0.9, 0.9), MIN_CROP_VISIBLE);
    }
}
