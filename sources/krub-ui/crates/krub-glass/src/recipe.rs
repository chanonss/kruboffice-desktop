//! The tint over the blurred content, and how much of it the transparency setting gives.

use egui::Color32;

/// The setting as a number from 0 to 1 (junk is the default, a half).
pub(crate) fn sane(opacity: f32) -> f32 {
    if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 0.5 }
}

/// The glass's own colour.
pub fn tint(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(32, 35, 42) } else { Color32::from_rgb(246, 248, 251) }
}

/// How opaque the tint is at the setting `opacity`: solid at 1. The lowest values are the least
/// that keep body text at 4.5:1 over any content, a black or a white picture included (the tests
/// check it); the middle is close to the approved draft's.
pub fn tint_alpha(dark: bool, opacity: f32) -> f32 {
    let (least, half) = if dark { (0.69, 0.76) } else { (0.57, 0.66) };
    let v = sane(opacity);
    if v <= 0.5 { least + (half - least) * v * 2.0 } else { half + (1.0 - half) * (v - 0.5) * 2.0 }
}

/// How opaque the tint is without the blur: what is under it hardly shows, since it is sharp.
pub fn fallback_alpha(opacity: f32) -> f32 {
    0.92 + 0.08 * sane(opacity)
}

/// `top` at `alpha` over `under`.
pub fn over(top: Color32, alpha: f32, under: Color32) -> Color32 {
    let mix = |a: u8, b: u8| (f32::from(a) * alpha + f32::from(b) * (1.0 - alpha)).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(top.r(), under.r()), mix(top.g(), under.g()), mix(top.b(), under.b()))
}

/// The contrast of two colours, 1 to 21 (WCAG).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn lum(c: Color32) -> f32 {
        let ch = |x: u8| {
            let x = f32::from(x) / 255.0;
            if x <= 0.039_28 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
