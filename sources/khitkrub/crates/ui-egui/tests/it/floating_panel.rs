//! The side panel floats over the cells, and the cells run on under it and under the see-through
//! ribbon and formula bar; everything on the sheet can still be reached.

use egui::{Color32, Pos2, Rect, Shape, pos2, vec2};
use gridcraft_engine::Session;
use gridcraft_ui_egui::{SheetApp, theme::RibbonStyle};
use krub_glass::{GAP, pane_rect};
use serde_json::json;

use crate::common::{Harness, app, builder, harness_with};

const PANEL: &str = "task_pane";
const RED: Color32 = Color32::from_rgb(200, 30, 40);

fn harness(session: Session) -> Harness {
    let mut app = app(session);
    app.open_default_pane();
    harness_with(builder().with_size(vec2(1440.0, 900.0)), app, 6)
}

fn book() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    s
}

fn run(h: &mut Harness, id: &str, params: serde_json::Value) {
    h.state_mut().run(id, params).unwrap();
    h.run_steps(4);
}

fn panel(h: &Harness) -> Rect {
    pane_rect(&h.ctx, PANEL).expect("the side panel shows")
}

fn grid(h: &Harness) -> Rect {
    h.state().grid.rect.unwrap()
}

/// Where the active cell is on the screen.
fn active(h: &Harness) -> Rect {
    let app = h.state();
    let d = app.session.active().unwrap();
    app.grid.geo.as_ref().unwrap().screen_cell_rect(d.wb.active().unwrap(), d.selection.active)
}

fn go(h: &mut Harness, cell: &str) {
    run(h, "selection.set", json!({"range": cell}));
    h.state_mut().grid.ensure_visible = true;
    h.run_steps(4);
}

fn click(h: &mut Harness, at: Pos2) {
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
}

fn wheel(h: &mut Harness, at: Pos2, delta: egui::Vec2) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase: egui::TouchPhase::Move,
        modifiers: Default::default(),
        source: egui::MouseWheelSource::Trackpad,
    });
    h.run_steps(20);
}

/// The parts of the screen filled with `colour`, cut to what their clip lets show.
fn filled(h: &Harness, colour: Color32) -> Vec<Rect> {
    h.output()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r) if r.fill == colour => Some(r.rect.intersect(s.clip_rect)),
            _ => None,
        })
        .filter(|r| r.is_positive())
        .collect()
}

#[test]
fn the_panel_floats_with_one_gap_all_round_and_the_grid_runs_under_it() {
    let h = harness(book());
    let (p, g) = (panel(&h), grid(&h));
    assert_eq!((p.width(), p.right()), (280.0, g.right() - GAP));
    assert!((p.top() - g.top() - GAP).abs() < 0.6, "below the formula bar: {p:?} {g:?}");
    assert!((g.bottom() - p.bottom() - GAP).abs() < 0.6, "above the sheet tabs: {p:?} {g:?}");
    assert!(g.width() > 1400.0, "{g:?}");
    // What the zoom and new objects are fitted in is beside it.
    assert_eq!(h.state().grid.cells_rect.unwrap().right(), p.left());
}

#[test]
fn hiding_the_panel_gives_the_cells_their_room_back() {
    let mut h = harness(book());
    let ctx = h.ctx.clone();
    gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
    h.run_steps(4);
    assert_eq!(pane_rect(&h.ctx, PANEL), None);
    assert_eq!(h.state().grid.cells_rect.unwrap().right(), grid(&h).right());
}

#[test]
fn the_active_cell_is_brought_beside_the_panel() {
    let mut h = harness(book());
    for (cell, zoom) in [("L5", 100), ("P40", 100), ("ZZ3", 100), ("XFD9", 100), ("M7", 200), ("XFD1048576", 100), ("XFD1", 60)] {
        run(&mut h, "view.zoom", json!({"percent": zoom}));
        go(&mut h, "A1");
        go(&mut h, cell);
        let (a, p, g) = (active(&h), panel(&h), grid(&h));
        assert!(a.right() <= p.left() && a.top() > g.top() && a.bottom() <= g.bottom(), "{cell} at {zoom}%: {a:?} beside {p:?}");
    }
}

#[test]
fn the_scroll_bars_end_at_the_panel() {
    let h = harness(book());
    assert!(h.state().grid.hscroll.unwrap().right() <= panel(&h).left());
}

#[test]
fn the_panel_takes_clicks_and_the_wheel_and_the_gap_is_the_sheets() {
    let mut h = harness(book());
    go(&mut h, "B2");
    let p = panel(&h);
    let before = active(&h);
    click(&mut h, pos2(p.center().x, p.bottom() - 40.0));
    assert_eq!(active(&h), before, "a click on the panel selects no cell under it");
    wheel(&mut h, pos2(p.center().x, p.bottom() - 40.0), vec2(0.0, -300.0));
    assert_eq!(h.state().view().scroll.y, 0.0, "nor does the wheel scroll the sheet");
    click(&mut h, pos2(p.right() + GAP / 2.0, p.center().y));
    assert!(active(&h).contains(pos2(p.right() + GAP / 2.0, p.center().y)) || active(&h).right() <= p.left(), "the gap is the sheet's");
    assert_ne!(active(&h), before);
}

#[test]
fn scrolled_cells_go_on_under_the_ribbon_but_not_the_frozen_ones() {
    let mut s = book();
    s.execute("selection.set", json!({"range": "C1:C200"})).unwrap();
    s.execute("home.fillColor", json!({"color": "#C81E28"})).unwrap();
    let mut h = harness(s);
    go(&mut h, "A1");
    let top = grid(&h).top();
    let under = |h: &Harness| filled(h, RED).iter().any(|r| r.top() < top - 1.0);
    assert!(!filled(&h, RED).is_empty(), "the colour is on the sheet");
    assert!(!under(&h), "nothing is scrolled there yet");
    wheel(&mut h, pos2(500.0, 500.0), vec2(0.0, -400.0));
    assert!(h.state().view().scroll.y > 100.0);
    assert!(under(&h), "the scrolled cells show under the ribbon: {:?} {:?} {top}", filled(&h, RED), h.state().grid.under_top);
    // Never over the headings: the strip ends where the grid begins.
    let heads = h.state().grid.geo.as_ref().unwrap().cells.top();
    assert!(filled(&h, RED).iter().all(|r| r.bottom() <= top + 0.5 || r.top() >= heads - 0.5));
    // The docked styles keep the cells below the formula bar.
    h.state_mut().ui.ribbon_style = RibbonStyle::NavyBubbles;
    h.run_steps(4);
    assert!(!under(&h));
}

#[test]
fn frozen_rows_stay_out_from_under_the_ribbon() {
    let mut s = book();
    s.execute("selection.set", json!({"range": "C1:C2"})).unwrap();
    s.execute("home.fillColor", json!({"color": "#C81E28"})).unwrap();
    s.execute("view.freezePanes", json!({"cell": "B3"})).unwrap();
    let mut h = harness(s);
    wheel(&mut h, pos2(500.0, 500.0), vec2(0.0, -400.0));
    let top = grid(&h).top();
    let red = filled(&h, RED);
    assert!(!red.is_empty() && red.iter().all(|r| r.top() >= top), "{red:?}");
}

#[test]
fn a_right_to_left_sheets_row_numbers_stand_beside_the_panel() {
    let mut s = book();
    s.execute("view.rightToLeft", json!({"on": true})).unwrap();
    s.execute("selection.set", json!({"range": "B4:B4"})).unwrap();
    s.execute("home.fillColor", json!({"color": "#C81E28"})).unwrap();
    let mut h = harness(s);
    let (p, g) = (panel(&h), grid(&h));
    assert_eq!(g.right(), p.left(), "the grid, its row numbers at the right end, stops at the panel");
    go(&mut h, "A1");
    let a = active(&h);
    assert!(a.right() < p.left() && a.right() > p.left() - 80.0, "{a:?}");
    go(&mut h, "AA3");
    assert!(active(&h).left() >= 0.0 && active(&h).right() <= p.left());
    // A column scrolled past goes on under the panel.
    go(&mut h, "A1");
    wheel(&mut h, pos2(500.0, 500.0), vec2(160.0, 0.0));
    let red = filled(&h, RED);
    assert!(red.iter().any(|r| r.right() > p.left() + 1.0), "{red:?}");
    assert!(red.iter().all(|r| r.left() >= p.left() - 0.5 || r.right() <= p.left()), "never over the row numbers: {red:?}");
}

#[test]
fn page_layout_fits_beside_the_panel_and_runs_under_the_glass() {
    let mut h = harness(book());
    run(&mut h, "view.pageLayout", json!({}));
    let g = h.state().grid.geo.clone().unwrap();
    assert!(g.paper.is_some());
    assert_eq!(g.clear().right(), panel(&h).left());
    assert!(g.painted().top() < g.rect.top() - 50.0);
    go(&mut h, "Z50");
    assert!(active(&h).right() <= panel(&h).left());
}

#[test]
fn a_drag_to_the_panel_scrolls_the_sheet() {
    let mut h = harness(book());
    let p = panel(&h);
    let from = pos2(400.0, 500.0);
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(2);
    for x in [600.0, p.left() - 4.0, p.left() - 5.0, p.left() - 4.0] {
        h.event(egui::Event::PointerMoved(pos2(x, 500.0)));
        h.run_steps(3);
    }
    assert!(h.state().view().scroll.x > 0.0);
}

#[test]
fn the_panel_slides_in_and_out_with_view_animations() {
    let mut app = app(book());
    app.open_default_pane();
    let mut h = harness_with(builder().with_size(vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0), app, 6);
    h.ctx.all_styles_mut(|s| s.animation_time = 0.1);
    let ctx = h.ctx.clone();
    let home = panel(&h);
    gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
    h.run_steps(3);
    assert!(panel(&h).left() > home.left(), "on its way out");
    h.run_steps(60);
    assert_eq!(pane_rect(&h.ctx, PANEL), None);
    run(&mut h, "view.animations", json!({"on": false}));
    gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
    h.run_steps(2);
    assert_eq!(panel(&h), home, "at once with animations off");
}

#[test]
fn the_panel_moves_at_once_while_the_system_asks_for_less_motion() {
    let effects = std::rc::Rc::new(std::cell::Cell::new(Some(false)));
    let mut app = app(book());
    app.open_default_pane();
    let told = effects.clone();
    app.services.animations_enabled = Some(Box::new(move || told.get()));
    let mut h = harness_with(builder().with_size(vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0), app, 6);
    h.ctx.all_styles_mut(|s| s.animation_time = 0.1);
    let ctx = h.ctx.clone();
    let home = panel(&h);
    gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
    h.run_steps(2);
    assert_eq!(pane_rect(&h.ctx, PANEL), None, "gone at once");
    gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
    h.run_steps(2);
    assert_eq!(panel(&h), home, "back at once");
    assert!(h.state().ui.animations, "the person's own switch is as it was");
    // The system's setting changes while the app runs.
    effects.set(Some(true));
    gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
    h.run_steps(3);
    assert!(panel(&h).left() > home.left(), "sliding again");
}

#[test]
fn the_transparency_is_a_command_kept_in_range() {
    let mut a: SheetApp = app(book());
    assert_eq!(a.run("view.glassOpacity", json!({"value": 0.25})), Ok(json!({"value": 0.25})));
    assert_eq!(a.run("view.glassOpacity", json!({"value": 7})), Ok(json!({"value": 1.0})));
    assert!(a.run("view.glassOpacity", json!({"value": "x"})).is_err());
    assert_eq!(a.ui.glass_opacity, 1.0, "a refused value changes nothing");
}

/// Every capsule of a ribbon tab: as high as in the other apps, and with the same room above and
/// below (owner, 2026-12-23: "It seems not equal").
#[test]
fn the_capsules_have_the_same_room_round_them_in_every_app() {
    use krub_icons::chrome::{CAPSULE_H, CAPSULE_RIBBON_H, CAPSULE_ROOM, CAPSULE_ROOM_BELOW};
    // The test window leaves 8 points above the tab strip.
    const ONE_BAR_H: f32 = 8.0 + krub_icons::chrome::ONE_BAR_H;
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
    let check = |h: &Harness, tab: &str| {
        let mut found = Vec::new();
        h.output().shapes.iter().for_each(|s| heights(&s.shape, &mut found));
        assert!(!found.is_empty(), "{tab}: no capsules");
        for (top, bottom) in found {
            assert!((top - (ONE_BAR_H + CAPSULE_ROOM)).abs() < 0.6, "{tab}: {top}");
            assert!((bottom - top - CAPSULE_H).abs() < 0.6, "{tab}: {top} to {bottom}");
            assert!((ONE_BAR_H + CAPSULE_RIBBON_H - bottom - CAPSULE_ROOM_BELOW).abs() < 0.6, "{tab}: {bottom}");
        }
    };
    let mut h = harness(book());
    let mut arrows = 0;
    for tab in gridcraft_ui_egui::ribbon::TABS {
        h.state_mut().ui.ribbon_tab = tab.to_string();
        h.run_steps(4);
        check(&h, tab);
        // What stands beside the line is level with it.
        let level = ONE_BAR_H + CAPSULE_ROOM + CAPSULE_H / 2.0;
        for name in ["Scroll ribbon right", "Customize Toolbar…"] {
            for n in egui_kittest::kittest::Queryable::query_all_by_label(&h, name) {
                arrows += usize::from(name.starts_with("Scroll"));
                assert!((n.rect().center().y - level).abs() < 0.6, "{tab}: {name} at {:?}, not {level}", n.rect());
            }
        }
    }
    assert!(arrows > 0, "no tab was wider than the window");
    // The tab that comes with editing a header.
    gridcraft_ui_egui::paper_view::start_editing(h.state_mut());
    h.run_steps(6);
    assert_eq!(h.state().ui.ribbon_tab, gridcraft_ui_egui::paper_view::TAB);
    check(&h, gridcraft_ui_egui::paper_view::TAB);
}

/// The transparency setting in a narrow window: nothing runs past the edge, and a click by the
/// line at 50% is exactly 50% (owner, 2026-12-23).
#[test]
fn the_transparency_setting_fits_a_narrow_window_and_settles_on_its_line() {
    use egui_kittest::kittest::Queryable;
    let name = "Toolbar and side panel transparency";
    let words = "How much of the cells shows through the ribbon, the formula bar and the side panel.";
    let mut h = harness_with(builder().with_size(vec2(640.0, 1400.0)), app(book()), 6);
    run(&mut h, "view.glassOpacity", json!({"value": 0.2}));
    run(&mut h, "ui.backstage", json!({"page": "options"}));
    h.query_all_by_label("Display").next().expect("the page").click();
    h.run_steps(8);
    let words = h.query_all_by_label(words).next().expect("the explanation").rect();
    assert!(words.right() <= 640.0, "the explanation ends at {}", words.right());
    let slider = h.get_by_role_and_label(egui::accesskit::Role::Slider, name).rect();
    assert!(slider.right() <= 640.0, "the slider ends at {}", slider.right());
    // Every list and switch stays in its card (14 points of padding), clear of the window's edge.
    for role in [egui::accesskit::Role::ComboBox, egui::accesskit::Role::CheckBox] {
        for n in h.query_all_by_role(role).filter(|n| n.rect().top() > 60.0) {
            let r = n.rect();
            assert!(r.left() >= words.left() - 10.0 && r.right() <= 640.0, "{r:?} runs out of its row ({words:?})");
        }
    }
    let at = egui::pos2(slider.left() + slider.width() * 0.48, slider.center().y);
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
    assert_eq!(h.state().ui.glass_opacity, 0.5);
}
