//! The side panels floating over the slide, and the slide keeping clear of them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_engine::Session;
use egui::{Rect, pos2, vec2};
use krub_glass::{Animations, GAP};
use serde_json::json;

use crate::floating::{LEFT, RIGHT};
use crate::{Services, SlideApp, ViewMode};

type H = egui_kittest::Harness<'static, SlideApp>;

fn window(size: egui::Vec2, animate: bool, set: impl FnOnce(&mut SlideApp)) -> H {
    let mut s = Session::with_new();
    for _ in 0..3 {
        s.execute("slide.new", &json!({})).unwrap();
    }
    s.execute("slide.go", &json!({"index": 0})).unwrap();
    let mut a = SlideApp::new(s, Services::default());
    a.ui.animations = if animate { Animations::On } else { Animations::Off };
    a.open_default_pane();
    set(&mut a);
    let mut h = egui_kittest::Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            // To the window's edges, as in the app.
            let mut whole = ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()));
            whole.set_clip_rect(ctx.content_rect());
            app.ui(&mut whole);
        },
        a,
    );
    h.run_steps(30);
    h
}

fn usual() -> H {
    window(vec2(1440.0, 900.0), true, |_| {})
}

fn pane(h: &H, name: &'static str) -> Rect {
    krub_glass::pane_rect(&h.ctx, name).unwrap_or_else(|| panic!("{name} is shown"))
}

fn hidden(h: &H, name: &'static str) -> bool {
    krub_glass::pane_rect(&h.ctx, name).is_none()
}

fn clear(h: &H) -> Rect {
    h.state().canvas_rect.unwrap()
}

fn slide(h: &H) -> Rect {
    h.state().slide_rect.unwrap()
}

fn wheel(h: &mut H, at: egui::Pos2, delta: egui::Vec2) {
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.step();
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Trackpad,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(30);
}

fn button(h: &mut H, at: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
}

fn click(h: &mut H, at: egui::Pos2) {
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.step();
    button(h, at, true);
    button(h, at, false);
    h.run_steps(3);
}

fn resize(h: &mut H, width: f32) {
    h.set_size(vec2(width, 900.0));
    h.run_steps(30);
}

#[test]
fn the_panels_float_with_one_gap_all_round() {
    let h = usual();
    let ribbon = crate::ribbon::floating_top_inset(h.state());
    let (l, r) = (pane(&h, LEFT), pane(&h, RIGHT));
    assert_eq!((l.min.x, l.min.y, l.width()), (GAP, ribbon + GAP, 236.0));
    assert_eq!((r.max.x, r.min.y, r.width()), (1440.0 - GAP, ribbon + GAP, crate::panels::PANE_W));
    // The status bar, 28 points high, runs across the whole window under them.
    assert_eq!((l.max.y, r.max.y), (900.0 - 28.0 - GAP, 900.0 - 28.0 - GAP));
    let view = h.state().canvas_view.unwrap();
    assert_eq!((view.min.x, view.max.x), (0.0, 1440.0), "so does the canvas");
}

#[test]
fn the_slide_is_fitted_in_the_middle_of_what_the_panels_leave() {
    for (left, right) in [(true, true), (true, false), (false, true), (false, false)] {
        let h = window(vec2(1440.0, 900.0), true, |a| a.ui.show_thumbs = left);
        crate::panels::set_panel_hidden(&h.ctx, !right);
        let mut h = h;
        h.run_steps(30);
        let c = clear(&h);
        assert_eq!((c.min.x, 1440.0 - c.max.x), (if left { 244.0 } else { 0.0 }, if right { 288.0 } else { 0.0 }));
        let s = slide(&h);
        assert!((s.center().x - c.center().x).abs() <= 1.0 && (s.center().y - c.center().y).abs() <= 1.0, "{s:?} in {c:?}");
        assert!(c.contains_rect(s), "no panel covers the slide");
        assert!((s.width() - (c.width() - 56.0)).abs() <= 1.0 || (s.height() - (c.height() - 56.0)).abs() <= 1.0, "it fills the room");
    }
}

#[test]
fn zoomed_in_every_edge_of_the_slide_comes_out_from_under_the_panels() {
    let mut h = usual();
    h.state_mut().ui.zoom = Some(4.0);
    h.run_steps(10);
    let c = clear(&h);
    for (far, edge) in [(vec2(20_000.0, 20_000.0), true), (vec2(-20_000.0, -20_000.0), false)] {
        wheel(&mut h, c.center(), far);
        let s = slide(&h);
        if edge {
            assert!(s.min.x >= c.min.x && s.min.y >= c.min.y, "{s:?} in {c:?}");
        } else {
            assert!(s.max.x <= c.max.x && s.max.y <= c.max.y, "{s:?} in {c:?}");
            assert!(s.min.x < 0.0, "it runs under the left panel to the window's edge");
        }
    }
}

#[test]
fn a_panel_takes_what_lands_on_it_and_the_gap_is_the_slides() {
    let mut h = usual();
    h.state_mut().ui.zoom = Some(4.0);
    h.run_steps(10);
    let at = clear(&h).center();
    wheel(&mut h, at, vec2(-900.0, -400.0));
    let before = slide(&h);
    let r = pane(&h, RIGHT);
    wheel(&mut h, pos2(r.center().x, r.max.y - 12.0), vec2(0.0, -100.0));
    assert_eq!(slide(&h), before, "the wheel over a panel is the panel's");
    let shapes = |h: &H| h.state().session.active().unwrap().selection.shapes.clone();
    h.state_mut().session.execute("edit.selectAll", &json!({})).unwrap();
    h.run_steps(30);
    let chosen = shapes(&h);
    assert!(!chosen.is_empty());
    let r = pane(&h, RIGHT);
    click(&mut h, pos2(r.center().x, r.max.y - 5.0));
    assert_eq!(shapes(&h), chosen, "nor does a click go through");
    wheel(&mut h, pos2(GAP / 2.0, 500.0), vec2(0.0, -100.0));
    assert!(slide(&h).min.y < before.min.y, "the gap scrolls the slide");
}

#[test]
fn a_panel_slides_out_while_the_slide_grows_drawn_once() {
    let mut h = usual();
    let (rest, from) = (pane(&h, LEFT), slide(&h));
    let drawn = h.state().textures.canvas_renders;
    h.state_mut().toggle_left();
    let (mut x, mut w, mut steps) = (rest.min.x, from.width(), 0);
    for _ in 0..40 {
        h.step();
        let Some(r) = krub_glass::pane_rect(&h.ctx, LEFT) else { break };
        assert!(r.min.x <= x && slide(&h).width() >= w - 1.0, "one way only");
        assert_eq!(r.size(), rest.size(), "nothing in it is laid out again");
        (x, w) = (r.min.x, slide(&h).width());
        steps += 1;
    }
    assert!((14..=20).contains(&steps), "about 0.28 s: {steps} frames");
    h.run_steps(3);
    assert!(slide(&h).width() > from.width());
    assert!(h.state().textures.canvas_renders <= drawn + 2, "{} drawings", h.state().textures.canvas_renders - drawn);
    h.state_mut().toggle_left();
    h.run_steps(30);
    assert_eq!((pane(&h, LEFT), slide(&h)), (rest, from));
}

#[test]
fn a_slide_scrolled_sideways_stays_where_it_is() {
    let mut h = usual();
    h.state_mut().ui.zoom = Some(4.0);
    h.run_steps(10);
    let at = clear(&h).center();
    wheel(&mut h, at, vec2(-900.0, 0.0));
    let x = slide(&h).min.x;
    h.state_mut().toggle_left();
    for _ in 0..30 {
        h.step();
        assert!((slide(&h).min.x - x).abs() < 1.0, "{} from {x}", slide(&h).min.x);
    }
}

#[test]
fn without_animation_a_panel_goes_at_once() {
    let mut h = window(vec2(1440.0, 900.0), false, |_| {});
    h.state_mut().toggle_left();
    h.step();
    assert!(hidden(&h, LEFT));
    crate::panels::set_panel_hidden(&h.ctx, true);
    h.step();
    assert!(hidden(&h, RIGHT));
    assert_eq!(clear(&h).width(), 1440.0);
}

#[test]
fn the_thumbnails_edge_can_be_dragged() {
    let mut h = usual();
    let l = pane(&h, LEFT);
    let from = pos2(l.max.x - 3.0, l.center().y);
    for (to, width) in [(l.max.x + 60.0 - 3.0, 296.0), (900.0, 420.0), (20.0, 150.0)] {
        let from = pos2(pane(&h, LEFT).max.x - 3.0, from.y);
        h.input_mut().events.push(egui::Event::PointerMoved(from));
        h.step();
        button(&mut h, from, true);
        for k in 1..=4 {
            h.input_mut().events.push(egui::Event::PointerMoved(pos2(from.x + (to - from.x) * k as f32 / 4.0, from.y)));
            h.step();
        }
        button(&mut h, pos2(to, from.y), false);
        h.run_steps(3);
        assert_eq!(pane(&h, LEFT).width(), width);
        assert_eq!(h.state().ui.thumbs_width, width);
        assert_eq!(clear(&h).min.x, width + GAP);
    }
}

#[test]
fn the_outline_and_the_master_list_float_too() {
    let mut h = usual();
    h.state_mut().ui.view = ViewMode::Outline;
    h.run_steps(30);
    assert_eq!(pane(&h, LEFT).width(), 360.0);
    assert_eq!(clear(&h).min.x, 368.0);
    h.state_mut().ui.view = ViewMode::Normal;
    h.state_mut().run("view.slideMaster", json!({})).unwrap();
    h.run_steps(30);
    assert_eq!(pane(&h, LEFT).width(), 236.0);
    assert!(clear(&h).contains_rect(slide(&h)));
}

/// The glass needs the same picture in two frames running, and a window at rest draws nothing.
#[test]
fn a_master_is_drawn_once() {
    let mut h = usual();
    h.state_mut().run("view.slideMaster", json!({})).unwrap();
    h.run_steps(30);
    let n = h.state().textures.canvas_renders;
    h.run_steps(5);
    assert_eq!(h.state().textures.canvas_renders, n);
}

fn notes(h: &H) -> Rect {
    crate::floating::notes_rect(h.state(), &h.ctx).unwrap()
}

/// One gap to what stands on either side, and the text inside.
fn notes_stand_clear(h: &H, width: f32) {
    let n = notes(h);
    let left = krub_glass::pane_rect(&h.ctx, LEFT).map_or(0.0, |r| r.max.x);
    let right = krub_glass::pane_rect(&h.ctx, RIGHT).map_or(width, |r| r.min.x);
    assert!((n.min.x - left - GAP).abs() <= 1.0 && (right - n.max.x - GAP).abs() <= 1.0, "{n:?} between {left} and {right}");
    assert_eq!(n.max.y, 900.0 - 28.0 - GAP, "one gap above the status bar");
    let field = h.ctx.read_response(egui::Id::unique("notes_edit")).unwrap().rect;
    assert!(n.contains_rect(field), "{field:?} in {n:?}");
    let s = slide(h);
    assert!(s.max.y < n.min.y, "the slide is fitted above the notes");
}

#[test]
fn the_notes_stand_between_the_panels() {
    for (left, right) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut h = window(vec2(1440.0, 900.0), true, |a| {
            a.ui.show_thumbs = left;
            a.ui.thumbs_width = 420.0;
        });
        crate::panels::set_panel_hidden(&h.ctx, !right);
        h.run_steps(30);
        notes_stand_clear(&h, 1440.0);
    }
    // The left panel closes by itself in a narrow window.
    let mut h = usual();
    resize(&mut h, 900.0);
    assert!(hidden(&h, LEFT));
    notes_stand_clear(&h, 900.0);
}

#[test]
fn the_notes_widen_as_a_panel_slides_out() {
    let mut h = usual();
    let from = notes(&h);
    h.state_mut().toggle_left();
    h.run_steps(3);
    let mid = notes(&h);
    assert!(mid.min.x < from.min.x && mid.min.x > GAP, "{mid:?}");
    assert!((mid.min.x - pane(&h, LEFT).max.x - GAP).abs() <= 1.0, "with the panel's edge");
    h.run_steps(60);
    assert_eq!(notes(&h).min.x, GAP);
}

#[test]
fn the_notes_upper_edge_drags_and_the_notes_take_what_lands_on_them() {
    let mut h = usual();
    let (n, s) = (notes(&h), slide(&h));
    let edge = pos2(n.center().x, n.min.y + 3.0);
    h.input_mut().events.push(egui::Event::PointerMoved(edge));
    h.step();
    button(&mut h, edge, true);
    for up in [30.0, 60.0] {
        h.input_mut().events.push(egui::Event::PointerMoved(edge - vec2(0.0, up)));
        h.step();
    }
    button(&mut h, edge - vec2(0.0, 60.0), false);
    h.run_steps(10);
    assert_eq!(notes(&h).height(), n.height() + 60.0);
    assert!(slide(&h).max.y < s.max.y, "the slide makes room");
    // Zoomed in, the slide goes on under the notes; the wheel over them doesn't move it.
    h.state_mut().ui.zoom = Some(4.0);
    h.run_steps(20);
    let at = slide(&h);
    assert!(at.max.y > 900.0);
    let middle = notes(&h).center();
    wheel(&mut h, middle, vec2(0.0, -80.0));
    assert_eq!(slide(&h), at);
    click(&mut h, middle);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::unique("notes_edit"))));
}

#[test]
fn the_rulers_and_scroll_bars_stay_between_the_panels() {
    let mut h = usual();
    h.state_mut().ui.ruler = true;
    h.state_mut().ui.zoom = Some(4.0);
    h.run_steps(10);
    let (c, before) = (clear(&h), slide(&h));
    // The vertical bar's track is at the clear room's right edge.
    click(&mut h, pos2(c.max.x - 5.0, c.max.y - 30.0));
    assert!(slide(&h).min.y < before.min.y, "a click on the track scrolls");
}

#[test]
fn the_thumbnails_give_way_in_a_narrow_window_and_come_back() {
    let mut h = usual();
    resize(&mut h, 1100.0);
    assert!(hidden(&h, LEFT));
    pane(&h, RIGHT);
    assert!(h.state().ui.show_thumbs, "the setting stays");
    resize(&mut h, 1440.0);
    pane(&h, LEFT);
    // Opened by hand in a narrow window it stays, until wide and narrow again.
    resize(&mut h, 1100.0);
    h.state_mut().toggle_left();
    h.run_steps(30);
    pane(&h, LEFT);
    resize(&mut h, 1050.0);
    pane(&h, LEFT);
    resize(&mut h, 1440.0);
    resize(&mut h, 1100.0);
    assert!(hidden(&h, LEFT));
    // Hidden by the person, it doesn't come back by itself.
    h.state_mut().toggle_left();
    h.state_mut().toggle_left();
    resize(&mut h, 1440.0);
    assert!(hidden(&h, LEFT) && !h.state().ui.show_thumbs);
}

#[test]
fn a_very_small_window_still_draws() {
    for w in [300.0, 520.0, 700.0] {
        let mut h = window(vec2(w, 420.0), true, |_| {});
        if hidden(&h, LEFT) {
            h.state_mut().toggle_left();
        }
        h.run_steps(30);
        assert!(clear(&h).width() >= 0.0 && slide(&h).width() > 0.0, "{w}");
    }
}

#[test]
fn a_file_with_a_broken_width_still_opens() {
    for w in [f32::NAN, -5.0, 1e9] {
        let h = window(vec2(1440.0, 900.0), true, |a| a.ui.thumbs_width = w);
        assert!((150.0..=420.0).contains(&pane(&h, LEFT).width()));
    }
}

#[test]
fn the_animation_setting_is_a_command_and_follows_the_system() {
    let mut a = SlideApp::new(Session::with_new(), Services { animations_enabled: Some(Box::new(|| Some(false))), ..Default::default() });
    assert_eq!(a.run("ui.animations", json!({})).unwrap(), json!({"animations": "system", "enabled": false, "system": false}));
    assert_eq!(a.run("ui.animations", json!({"value": "on"})).unwrap()["enabled"], true);
    assert_eq!(a.run("ui.animations", json!({"value": "off"})).unwrap()["enabled"], false);
    assert!(a.run("ui.animations", json!({"value": "sideways"})).is_err());
}

#[test]
fn a_zoom_gesture_stretches_the_slide_and_draws_it_sharp_when_it_rests() {
    let mut h = usual();
    let at = clear(&h).center();
    let (drawn, width) = (h.state().textures.canvas_renders, slide(&h).width());
    for _ in 0..10 {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.input_mut().events.push(egui::Event::Zoom(1.05));
        h.step();
        let (s, r) = (slide(&h), h.state().canvas_region.unwrap());
        assert!((s.min - r.min).length() < 1.5 && (s.max - r.max).length() < 1.5, "the picture covers the slide: {r:?} {s:?}");
    }
    assert!(slide(&h).width() > width * 1.5);
    assert_eq!(h.state().textures.canvas_renders, drawn, "nothing is drawn again on the way");
    h.run_steps(12);
    assert_eq!(h.state().textures.canvas_renders, drawn + 1, "sharp once it rests");
}

/// Every capsule of a ribbon tab: as high as in the other apps, and with the same room above and
/// below (owner, 2026-12-23: "It seems not equal").
#[test]
fn the_capsules_have_the_same_room_round_them_in_every_app() {
    use krub_icons::chrome::{CAPSULE_H, CAPSULE_RIBBON_H, CAPSULE_ROOM, CAPSULE_ROOM_BELOW, ONE_BAR_H};
    fn heights(shape: &egui::Shape, out: &mut Vec<(f32, f32)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| heights(s, out)),
            // The rim of a capsule: a rounded box with no fill that starts in the ribbon.
            egui::Shape::Rect(r)
                if r.fill == egui::Color32::TRANSPARENT
                    && r.corner_radius.nw >= 18
                    && r.rect.top() > ONE_BAR_H
                    && r.rect.top() < ONE_BAR_H + CAPSULE_RIBBON_H =>
            {
                out.push((r.rect.top(), r.rect.bottom()));
            }
            _ => {}
        }
    }
    // One tab: every capsule in its place.
    let check = |h: &H, tab: &str| {
        let mut found = Vec::new();
        h.output().shapes.iter().for_each(|s| heights(&s.shape, &mut found));
        assert!(!found.is_empty(), "{tab}: no capsules");
        for (top, bottom) in found {
            assert!((top - (ONE_BAR_H + CAPSULE_ROOM)).abs() < 0.6, "{tab}: {top}");
            assert!((bottom - top - CAPSULE_H).abs() < 0.6, "{tab}: {top} to {bottom}");
            assert!((ONE_BAR_H + CAPSULE_RIBBON_H - bottom - CAPSULE_ROOM_BELOW).abs() < 0.6, "{tab}: {bottom}");
        }
    };
    let mut h = usual();
    for tab in crate::ribbon::TABS {
        h.state_mut().ui.tab = tab.into();
        h.run_steps(4);
        check(&h, tab);
    }
    // The tabs that come with what is being edited.
    for (cmd, tab) in [("view.slideMaster", "Slide Master"), ("view.handoutMaster", "Handout Master"), ("view.notesMaster", "Notes Master")] {
        let mut h = usual();
        h.state_mut().run(cmd, json!({})).unwrap();
        h.state_mut().ui.tab = tab.into();
        h.run_steps(6);
        assert_eq!(h.state().ui.tab, tab);
        check(&h, tab);
    }
}
