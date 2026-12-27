//! The side panels floating over the canvas, and the page keeping clear of them
//! (`handoff/FLOATING-PANELS-PLAN.md`).

use egui::{Rect, pos2, vec2};
use krub_glass::GAP;
use serde_json::json;

use crate::{Services, StartupPanels, WordApp};

type H = egui_kittest::Harness<'static, WordApp>;

const DT: f32 = 1.0 / 60.0;

fn window(size: egui::Vec2, panels: StartupPanels, animate: bool) -> H {
    let text = (0..300).map(|i| format!("Paragraph {i} with enough words in it to fill the line of an ordinary page")).collect::<Vec<_>>().join("\n");
    let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text(&text)), Services::default());
    a.ui.animations = if animate { crate::theme::Animations::On } else { crate::theme::Animations::Off };
    a.ui.startup_panels = panels;
    a.show_startup_panels();
    let mut h = egui_kittest::Harness::builder().with_size(size).with_step_dt(DT).build_ui_state(
        |ui, app: &mut WordApp| {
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

fn usual(panels: StartupPanels) -> H {
    window(vec2(1440.0, 900.0), panels, true)
}

fn pane(h: &H, id: &'static str) -> Rect {
    crate::panes::pane_rect(&h.ctx, id).unwrap_or_else(|| panic!("{id} is shown"))
}

fn clear(h: &H) -> Rect {
    h.state().canvas.canvas_rect.unwrap()
}

fn page(h: &H) -> Rect {
    h.state().canvas.page_rects[0]
}

fn run(h: &mut H, id: &str, params: serde_json::Value) {
    h.state_mut().run(id, params).unwrap();
}

fn zoom(h: &mut H, percent: u32) {
    run(h, "view.zoom", json!({"value": percent}));
    h.run_steps(30);
}

fn wheel(h: &mut H, at: egui::Pos2, delta: egui::Vec2) {
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.step();
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(3);
}

fn click(h: &mut H, at: egui::Pos2) {
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(3);
}

#[test]
fn the_panels_float_with_one_gap_all_round() {
    let h = usual(StartupPanels::Both);
    let ribbon = crate::ribbon::overlay_height(h.state());
    let (nav, dock) = (pane(&h, "left_nav"), pane(&h, "right_dock"));
    assert_eq!((nav.min.x, nav.min.y, nav.width()), (GAP, ribbon + GAP, crate::panes::PANE_W));
    assert_eq!((dock.max.x, dock.min.y, dock.width()), (1440.0 - GAP, ribbon + GAP, crate::panes::PANE_W));
    // The status bar runs across the whole window under them.
    let status = egui::PanelState::load(&h.ctx, egui::Id::new("status")).unwrap().outer_rect;
    assert_eq!((status.min.x, status.max.x), (0.0, 1440.0));
    assert!((status.min.y - nav.max.y - GAP).abs() <= 1.0 && nav.max.y == dock.max.y, "{status:?} {nav:?}");
}

#[test]
fn the_page_is_in_the_middle_of_what_the_panels_leave() {
    for (which, sides) in [
        (StartupPanels::Both, (288.0, 288.0)),
        (StartupPanels::NavigationOnly, (288.0, 0.0)),
        (StartupPanels::SidePanelOnly, (0.0, 288.0)),
        (StartupPanels::None, (0.0, 0.0)),
    ] {
        let h = usual(which);
        let c = clear(&h);
        assert_eq!((c.min.x, 1440.0 - c.max.x), sides, "{which:?}");
        let p = page(&h);
        assert!((p.center().x - c.center().x).abs() <= 0.5, "{which:?}: {p:?} in {c:?}");
        assert!(c.min.x <= p.min.x && p.max.x <= c.max.x, "{which:?}: no panel covers the page");
        assert!(h.state().canvas.viewport.unwrap().width() >= 1439.0, "the canvas runs under the panels");
    }
}

#[test]
fn page_width_fits_the_room_between_the_panels() {
    let mut h = usual(StartupPanels::Both);
    run(&mut h, "view.pageWidth", json!({}));
    h.run_steps(10);
    let (p, c) = (page(&h), clear(&h));
    assert!(c.min.x < p.min.x && p.max.x < c.max.x && p.width() > c.width() - 80.0, "{p:?} in {c:?}");
}

#[test]
fn zoomed_in_every_page_edge_comes_out_from_under_a_panel() {
    let mut h = usual(StartupPanels::Both);
    zoom(&mut h, 400);
    let c = clear(&h);
    assert!(page(&h).width() > 1440.0);
    wheel(&mut h, c.center(), vec2(20_000.0, 0.0));
    assert!(page(&h).min.x >= c.min.x, "the left edge: {:?} in {c:?}", page(&h));
    wheel(&mut h, c.center(), vec2(-20_000.0, 0.0));
    assert!(page(&h).max.x <= c.max.x, "the right edge: {:?} in {c:?}", page(&h));
    assert!(page(&h).min.x < 0.0, "the page runs under the left panel to the window's edge");
}

#[test]
fn the_caret_is_brought_clear_of_the_panels() {
    let mut h = usual(StartupPanels::Both);
    zoom(&mut h, 400);
    for off in [0, 30, 60, 5, 69, 0] {
        run(&mut h, "caret.set", json!({"pos": wordcraft_doc::Pos::body(40, off)}));
        h.state_mut().canvas.scroll_to_caret = true;
        h.run_steps(60);
        let (at, height) = crate::canvas::caret_screen(h.state_mut()).unwrap();
        let c = clear(&h);
        assert!(c.min.x <= at.x && at.x <= c.max.x, "offset {off}: the caret at {at:?} in {c:?}");
        assert!(at.y >= crate::ribbon::overlay_height(h.state()) && at.y + height <= c.max.y, "offset {off}: {at:?}");
    }
}

#[test]
fn a_panel_takes_what_lands_on_it_and_the_gap_is_the_pages() {
    let mut h = usual(StartupPanels::Both);
    zoom(&mut h, 400);
    let middle = clear(&h).center();
    wheel(&mut h, middle, vec2(-900.0, -600.0));
    let scrolled = h.state().canvas.scroll_offset;
    assert!(scrolled.x > 600.0 && scrolled.y > 300.0, "{scrolled:?}");
    let caret = h.state().session.sel.clone();
    let nav = pane(&h, "left_nav");
    // An empty spot low on Navigation: neither a click nor the wheel reaches the page.
    let on = pos2(nav.center().x, nav.max.y - 14.0);
    click(&mut h, on);
    wheel(&mut h, on, vec2(0.0, -200.0));
    assert_eq!(h.state().session.sel, caret);
    assert_eq!(h.state().canvas.scroll_offset, scrolled);
    // The gap beside it.
    let gap = pos2(GAP / 2.0, nav.center().y);
    wheel(&mut h, gap, vec2(0.0, -200.0));
    assert!(h.state().canvas.scroll_offset.y > scrolled.y, "the wheel in the gap scrolls the page");
    click(&mut h, gap);
    assert_ne!(h.state().session.sel, caret, "a click in the gap puts the caret there");
}

#[test]
fn a_click_on_a_panel_leaves_the_keyboard_with_the_page() {
    let mut h = usual(StartupPanels::Both);
    let nav = pane(&h, "left_nav");
    click(&mut h, pos2(nav.center().x, nav.max.y - 14.0));
    assert!(h.state().canvas.focused);
}

#[test]
fn a_panel_slides_out_while_the_page_moves_to_its_new_middle() {
    let mut h = usual(StartupPanels::Both);
    let (rest, from) = (pane(&h, "left_nav"), page(&h));
    let drawn = h.state().canvas.pages_drawn;
    run(&mut h, "view.navigationPane", json!({"value": false}));
    let (mut panel, mut at) = (rest.min.x, from.min.x);
    let mut steps = 0;
    for _ in 0..40 {
        h.step();
        let Some(r) = crate::panes::pane_rect(&h.ctx, "left_nav") else { break };
        assert!(r.min.x <= panel && page(&h).min.x <= at, "one way only");
        assert_eq!(r.size(), rest.size(), "it moves, nothing in it is laid out again");
        (panel, at) = (r.min.x, page(&h).min.x);
        steps += 1;
    }
    assert!((14..=20).contains(&steps), "about 0.28 s: {steps} frames");
    h.run_steps(2);
    assert!((page(&h).min.x - (from.min.x - 144.0)).abs() < 1.0, "in the middle of the wider room");
    assert_eq!(h.state().canvas.pages_drawn, drawn, "no page is drawn again on the way");
    // And back in.
    run(&mut h, "view.navigationPane", json!({"value": true}));
    h.run_steps(5);
    let r = pane(&h, "left_nav");
    assert!(r.min.x < rest.min.x && r.max.x > 0.0, "on its way in: {r:?}");
    h.run_steps(20);
    assert_eq!(pane(&h, "left_nav"), rest);
    assert_eq!(page(&h), from);
}

#[test]
fn a_fit_zoom_follows_a_sliding_panel_drawing_the_pages_once() {
    let mut h = usual(StartupPanels::Both);
    run(&mut h, "view.pageWidth", json!({}));
    h.run_steps(20);
    let c = clear(&h).center();
    wheel(&mut h, c, vec2(0.0, -2500.0));
    h.run_steps(20);
    let (drawn, before) = (h.state().canvas.pages_drawn, page(&h).width());
    let line = |h: &mut H| {
        let top = crate::ribbon::overlay_height(h.state()) + 2.0;
        let x = clear(h).center().x;
        crate::canvas::pos_from_screen(h.state_mut(), pos2(x, top)).unwrap()
    };
    let first = line(&mut h);
    run(&mut h, "view.navigationPane", json!({"value": false}));
    let mut last = before;
    for _ in 0..30 {
        h.step();
        let w = page(&h).width();
        assert!(w >= last - 0.01, "it grows");
        last = w;
    }
    assert!(last > before + 200.0, "the page has the panel's room: {before} to {last}");
    assert!(h.state().canvas.pages_drawn <= drawn + 4, "drawn once, not in every step: {}", h.state().canvas.pages_drawn - drawn);
    let now = line(&mut h);
    let block = |p: &wordcraft_doc::Pos| serde_json::to_value(p).unwrap()["path"].to_string();
    assert_eq!(block(&first), block(&now), "the same text stays at the top");
}

#[test]
fn a_page_scrolled_sideways_stays_where_it_is() {
    let mut h = usual(StartupPanels::Both);
    zoom(&mut h, 400);
    let c = clear(&h).center();
    wheel(&mut h, c, vec2(-900.0, 0.0));
    let at = page(&h).min.x;
    run(&mut h, "view.navigationPane", json!({"value": false}));
    for _ in 0..30 {
        h.step();
        assert!((page(&h).min.x - at).abs() < 1.0, "{} from {at}", page(&h).min.x);
    }
}

#[test]
fn without_animation_a_panel_goes_at_once() {
    let mut h = window(vec2(1440.0, 900.0), StartupPanels::Both, false);
    run(&mut h, "view.navigationPane", json!({"value": false}));
    h.step();
    assert!(crate::panes::pane_rect(&h.ctx, "left_nav").is_none());
    assert_eq!(clear(&h).min.x, 0.0);
    run(&mut h, "view.navigationPane", json!({"value": true}));
    h.step();
    assert_eq!(pane(&h, "left_nav").min.x, GAP);
}

#[test]
fn clipboard_floats_beside_navigation() {
    let mut h = usual(StartupPanels::Both);
    run(&mut h, "edit.clipboardPane", json!({"value": true}));
    h.run_steps(30);
    assert_eq!(pane(&h, "clipboard_pane").min.x, pane(&h, "left_nav").max.x + GAP);
    assert_eq!(clear(&h).min.x, 2.0 * 288.0);
}

#[test]
fn the_rulers_stay_between_the_panels() {
    let mut h = usual(StartupPanels::Both);
    h.state_mut().session.view.ruler = true;
    h.state_mut().session.view.ruler_vertical = true;
    h.run_steps(10);
    let c = clear(&h);
    assert_eq!((c.min.x, c.max.x), (288.0 + 22.0, 1440.0 - 288.0));
    let p = page(&h);
    assert!(c.min.x <= p.min.x && p.max.x <= c.max.x);
    let caret = h.state().session.sel.clone();
    click(&mut h, pos2(288.0 + 11.0, 700.0));
    assert_eq!(h.state().session.sel, caret, "a click on the vertical ruler isn't the page's");
}

#[test]
fn a_very_small_window_with_both_panels_still_draws() {
    for w in [300.0, 520.0, 700.0] {
        let mut h = window(vec2(w, 420.0), StartupPanels::None, true);
        run(&mut h, "view.navigationPane", json!({"value": true}));
        crate::panes::set_right_collapsed(&h.ctx, false);
        h.run_steps(40);
        let c = clear(&h);
        assert!(c.width() >= 0.0 && page(&h).width() > 0.0, "{w}: {c:?}");
    }
}

#[test]
fn the_glass_follows_the_setting() {
    let mut h = usual(StartupPanels::Both);
    for (v, mode) in [(0.0, krub_glass::Mode::Tint), (0.5, krub_glass::Mode::Tint), (1.0, krub_glass::Mode::Solid)] {
        h.state_mut().ui.glass_opacity = v;
        h.run_steps(2);
        // No graphics card in this test: a plain tint, and solid at 100%.
        assert_eq!(h.state().glass.mode(v), mode, "{v}");
    }
}

/// egui fades a scroll area's edges into its background: the page must stay clear in the gaps.
#[test]
fn nothing_fades_the_page_at_the_windows_edges() {
    let mut h = usual(StartupPanels::Both);
    zoom(&mut h, 400);
    let middle = clear(&h).center();
    wheel(&mut h, middle, vec2(-900.0, -600.0));
    let size = h.ctx.global_style().spacing.scroll.fade.size;
    let view = h.state().canvas.viewport.unwrap();
    let edge = |r: Rect| {
        ((r.width() - size).abs() < 0.5 && r.height() >= view.height() - 1.0) || ((r.height() - size).abs() < 0.5 && r.width() >= view.width() - 1.0)
    };
    let fades = h
        .output()
        .shapes
        .iter()
        .filter(|s| matches!(&s.shape, egui::Shape::Mesh(m) if m.texture_id == egui::TextureId::default() && edge(m.calc_bounds())))
        .count();
    assert_eq!(fades, 0);
}

fn resize(h: &mut H, width: f32) {
    h.set_size(vec2(width, 900.0));
    h.run_steps(30);
}

#[test]
fn navigation_gives_way_in_a_narrow_window_and_comes_back() {
    for swapped in [false, true] {
        let mut h = usual(StartupPanels::Both);
        h.state_mut().ui.panels_swapped = swapped;
        h.run_steps(30);
        resize(&mut h, 1200.0);
        assert!(crate::panes::pane_rect(&h.ctx, "left_nav").is_none(), "swapped {swapped}");
        let (p, c) = (page(&h), clear(&h));
        assert!(c.min.x <= p.min.x && p.max.x <= c.max.x, "the page is clear of the side panel: {p:?} in {c:?}");
        pane(&h, "right_dock");
        assert_eq!(h.state().ui.startup_panels, StartupPanels::Both, "the setting stays");
        resize(&mut h, 1440.0);
        pane(&h, "left_nav");
    }
}

#[test]
fn navigation_opened_by_hand_in_a_narrow_window_stays() {
    let mut h = window(vec2(1200.0, 900.0), StartupPanels::Both, true);
    assert!(crate::panes::pane_rect(&h.ctx, "left_nav").is_none(), "a narrow window starts without it");
    run(&mut h, "view.navigationPane", json!({"value": true}));
    h.run_steps(30);
    pane(&h, "left_nav");
    resize(&mut h, 1100.0);
    pane(&h, "left_nav");
    resize(&mut h, 1440.0);
    resize(&mut h, 1200.0);
    assert!(crate::panes::pane_rect(&h.ctx, "left_nav").is_none(), "wide and narrow again");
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
    let mut h = usual(StartupPanels::None);
    for tab in ["Home", "Insert", "Draw", "Design", "Layout", "References", "Mailings", "Review", "View", "Developer"] {
        h.state_mut().ui.tab = tab.into();
        h.run_steps(4);
        check(&h, tab);
    }
    // The tabs that come with what is being edited.
    for (cmd, params, tab) in [("insert.equation", json!({}), "Equation"), ("view.outline", json!({}), "Outlining")] {
        let mut h = usual(StartupPanels::None);
        run(&mut h, cmd, params);
        h.state_mut().ui.tab = tab.into();
        h.run_steps(6);
        assert_eq!(h.state().ui.tab, tab);
        check(&h, tab);
    }
}

/// The transparency setting in a narrow window: nothing runs past the edge, and a click by the
/// line at 50% is exactly 50% (owner, 2026-12-23).
#[test]
fn the_transparency_setting_fits_a_narrow_window_and_settles_on_its_line() {
    use egui_kittest::kittest::Queryable;
    for (lang, name, words) in [
        ("en", "Toolbar and side panel transparency", "How much of the document shows through the ribbon and the side panels."),
        ("th", "ความโปร่งแสงของแถบเครื่องมือและแผงข้าง", "ปรับว่าจะให้เห็นเนื้อหาเอกสารผ่านริบบิ้นและแผงข้างมากน้อยแค่ไหน"),
    ] {
        let mut h = window(vec2(760.0, 1400.0), StartupPanels::None, false);
        h.state_mut().ui.language = lang.into();
        run(&mut h, "file.options", json!({"pane": "display"}));
        h.state_mut().ui.glass_opacity = 0.2;
        h.run_steps(8);
        let words = h.query_all_by_label(words).next().expect("the explanation").rect();
        assert!(words.right() <= 760.0, "{lang}: the explanation ends at {}", words.right());
        let slider = h.get_by_role_and_label(egui::accesskit::Role::Slider, name).rect();
        assert!(slider.right() <= 760.0, "{lang}: the slider ends at {}", slider.right());
        // Every list and switch stays in its card, clear of the window's edge.
        for role in [egui::accesskit::Role::ComboBox, egui::accesskit::Role::CheckBox] {
            for n in h.query_all_by_role(role).filter(|n| n.rect().top() > 60.0) {
                let r = n.rect();
                assert!(r.left() >= words.left() - 2.0 && r.right() <= 760.0, "{lang}: {r:?} runs out of its row");
            }
        }
        let at = egui::pos2(slider.left() + slider.width() * 0.48, slider.center().y);
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            h.run_steps(2);
        }
        assert_eq!(h.state().ui.glass_opacity, 0.5, "{lang}");
    }
}
