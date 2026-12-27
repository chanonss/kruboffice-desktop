use super::*;
use egui::pos2;

/// The text colours the panels and the ribbon use, light and dark.
const INK: [(bool, Color32); 4] = [
    (false, Color32::from_rgb(0x1F, 0x23, 0x28)),
    (false, Color32::from_rgb(0x24, 0x24, 0x24)),
    (true, Color32::from_rgb(0xEE, 0xEE, 0xEE)),
    (true, Color32::from_rgb(0xEE, 0xEE, 0xEE)),
];

#[test]
fn body_text_reads_over_any_content_at_every_setting() {
    for (dark, ink) in INK {
        for step in 0..=20 {
            let v = step as f32 / 20.0;
            for under in [Color32::BLACK, Color32::WHITE, Color32::GRAY, Color32::RED, Color32::BLUE, Color32::YELLOW] {
                let back = over(tint(dark), tint_alpha(dark, v), under);
                assert!(contrast(ink, back) >= 4.5, "dark {dark}, setting {v}, over {under:?}: {}", contrast(ink, back));
                let back = over(tint(dark), fallback_alpha(v), under);
                assert!(contrast(ink, back) >= 7.0, "without the blur, dark {dark}, setting {v}, over {under:?}");
            }
        }
    }
}

#[test]
fn the_setting_goes_from_clear_to_solid() {
    for dark in [false, true] {
        assert_eq!(tint_alpha(dark, 1.0), 1.0);
        assert_eq!(fallback_alpha(1.0), 1.0);
        let mut last = 0.0;
        for step in 0..=100 {
            let a = tint_alpha(dark, step as f32 / 100.0);
            assert!(a > last, "a higher setting lets less through");
            last = a;
        }
        assert!(tint_alpha(dark, 0.0) < 0.7, "the clearest is clearly glass");
        // Junk in a settings file is the default.
        assert_eq!(tint_alpha(dark, f32::NAN), tint_alpha(dark, 0.5));
        assert_eq!(tint_alpha(dark, 7.0), 1.0);
        assert_eq!(tint_alpha(dark, -7.0), tint_alpha(dark, 0.0));
    }
}

#[test]
fn without_a_graphics_card_it_is_a_tint_and_solid_at_the_top() {
    let g = Glass::new(None);
    assert_eq!(g.mode(0.0), Mode::Tint);
    assert_eq!(g.mode(0.5), Mode::Tint);
    assert_eq!(g.mode(1.0), Mode::Solid);
}

#[test]
fn a_panel_keeps_one_gap_on_three_sides() {
    let room = Rect::from_min_max(pos2(0.0, 90.0), pos2(1440.0, 874.0));
    let left = panel_rect(room, false, 280.0, 0.0, 1.0);
    assert_eq!(left, Rect::from_min_max(pos2(GAP, 90.0 + GAP), pos2(GAP + 280.0, 874.0 - GAP)));
    let right = panel_rect(room, true, 280.0, 0.0, 1.0);
    assert_eq!((right.max.x, right.width()), (1440.0 - GAP, 280.0));
    // A second one on the same side lies beside the first.
    assert_eq!(panel_rect(room, false, 280.0, 1.0, 1.0).min.x, left.max.x + GAP);
    assert_eq!(panel_rect(room, true, 280.0, 1.0, 1.0).max.x, right.min.x - GAP);
    // Out of sight, just past its edge.
    assert_eq!(panel_rect(room, false, 280.0, 0.0, 0.0).max.x, 0.0);
    assert_eq!(panel_rect(room, true, 280.0, 0.0, 0.0).min.x, 1440.0);
    // A window with no height leaves no panel, never a negative one.
    let flat = Rect::from_min_max(pos2(0.0, 90.0), pos2(1440.0, 95.0));
    assert_eq!(panel_rect(flat, false, 280.0, 0.0, 1.0).height(), 0.0);
}

#[test]
fn a_panel_slides_fast_first_and_lands_exactly() {
    let mut s = Slide::at_rest(false);
    s.show(true, 10.0, true);
    assert_eq!(s.at(10.0), 0.0);
    let middle = s.at(10.0 + SLIDE_SECS / 2.0);
    assert!(middle > 0.8 && middle < 1.0, "most of the way at half time: {middle}");
    assert!(s.moving(10.1));
    assert_eq!(s.at(10.0 + SLIDE_SECS), 1.0);
    assert!(!s.moving(10.0 + SLIDE_SECS));
    // Turned back half way, it goes from where it is.
    let mut back = s;
    back.show(false, 10.0 + SLIDE_SECS / 2.0, true);
    assert!((back.at(10.0 + SLIDE_SECS / 2.0) - middle).abs() < 1e-6);
    assert_eq!(back.at(20.0), 0.0);
    // Asking for the same again changes nothing.
    let before = s;
    s.show(true, 10.2, true);
    assert_eq!(s, before);
}

#[test]
fn without_animation_a_panel_is_there_at_once() {
    let mut s = Slide::at_rest(false);
    s.show(true, 5.0, false);
    assert_eq!(s.at(5.0), 1.0);
    assert!(!s.moving(5.0));
    s.show(false, 5.0, true);
    s.show(false, 5.1, false);
    assert_eq!(s.at(5.1), 0.0, "turning the effects off ends a slide");
}

#[test]
fn the_blur_goes_only_when_it_is_what_is_slow() {
    let feed = |p: &mut Pace, dt: f32, n: usize| (0..n).for_each(|_| p.frame(dt));
    let mut fast = Pace::default();
    feed(&mut fast, 1.0 / 60.0, 500);
    assert!(fast.blur());
    // Slow with it, fast without: it goes, for good.
    let mut p = Pace::default();
    feed(&mut p, 0.08, 40);
    assert!(!p.blur(), "tries without");
    feed(&mut p, 0.016, 40);
    assert!(!p.blur());
    feed(&mut p, 0.08, 500);
    assert!(!p.blur());
    // Slow either way: it stays.
    let mut q = Pace::default();
    feed(&mut q, 0.08, 40);
    feed(&mut q, 0.075, 40);
    assert!(q.blur());
    feed(&mut q, 0.08, 500);
    assert!(q.blur(), "and isn't tried again soon");
    // A few long frames (a page being drawn) are not a slow computer.
    let mut r = Pace::default();
    for i in 0..400 {
        r.frame(if i % 5 == 0 { 0.2 } else { 0.016 });
    }
    r.frame(f32::NAN);
    r.frame(-1.0);
    assert!(r.blur());
}
