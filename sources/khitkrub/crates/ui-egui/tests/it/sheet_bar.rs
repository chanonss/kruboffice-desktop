//! The sheet tab bar and the horizontal scroll bar: the scroll bar floats on the grid's bottom edge
//! (owner, 2026-12-20), so the tabs have their whole bar and nothing divides it.
use egui::{Rect, Shape, vec2};
use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// The whole app with `sheets` sheets, in a window `width` wide.
fn harness(width: f32, sheets: usize) -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("sheet.rename", json!({"sheet": 0, "name": "Tab00"})).unwrap();
    for i in 1..sheets {
        s.execute("home.insertSheet", json!({"name": format!("Tab{i:02}")})).unwrap();
    }
    s.execute("sheet.activate", json!({"sheet": 0})).unwrap();
    let mut h = crate::common::builder().with_size(vec2(width, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(s),
    );
    h.run_steps(6);
    h
}

fn grid(h: &Harness) -> Rect {
    h.state().grid.rect.expect("the grid is shown")
}

/// The clip rectangle of the tab strip, when the first tab's name is painted.
fn strip(h: &Harness) -> Option<Rect> {
    h.output().shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.job.text == "Tab00" => Some(s.clip_rect),
        _ => None,
    })
}

fn set(h: &mut Harness, command: &str, on: bool) {
    h.state_mut().run(command, json!({"on": on})).unwrap();
    h.run_steps(5);
}

#[test]
fn the_scroll_bar_lies_on_the_grids_bottom_edge_at_every_width() {
    for (width, sheets) in [(700.0, 1), (700.0, 30), (1200.0, 1), (1200.0, 30)] {
        let h = harness(width, sheets);
        let (grid, track) = (grid(&h), h.state().grid.hscroll.expect("the scroll bar is shown"));
        assert!(grid.expand(0.1).contains_rect(track), "{width}: {track:?} is outside the grid {grid:?}");
        assert!((grid.bottom() - track.bottom()).abs() < 1.0, "{width}: {track:?} is off the bottom edge of {grid:?}");
        assert!(track.width() >= 100.0, "{width}: the scroll bar keeps a usable width however many tabs there are: {track:?}");
    }
}

#[test]
fn many_tabs_use_the_whole_bar() {
    let h = harness(1200.0, 30);
    let strip = strip(&h).expect("the tabs are shown");
    // The arrows, All sheets and New sheet share the bar with them.
    assert!(strip.width() > 1200.0 * 0.8, "the tabs stop short of the bar's end: {strip:?}");
}

/// #3101: File › Options › Advanced, Display options for this workbook, on a live window.
#[test]
fn display_options_hide_the_sheet_tabs_and_the_horizontal_scroll_bar() {
    let mut h = harness(900.0, 1);
    let with_tabs = grid(&h);
    assert!(strip(&h).is_some() && h.state().grid.hscroll.is_some(), "both are shown first");

    set(&mut h, "view.showSheetTabs", false);
    assert!(strip(&h).is_none(), "no sheet tabs");
    assert!((grid(&h).bottom() - with_tabs.bottom() - 32.0).abs() < 1.0, "the grid takes the tab bar's room: {:?}", grid(&h));
    let track = h.state().grid.hscroll.expect("the scroll bar stays");
    assert!((grid(&h).bottom() - track.bottom()).abs() < 1.0, "and stays on the grid's bottom edge: {track:?}");

    set(&mut h, "view.showSheetTabs", true);
    set(&mut h, "view.showHorizontalScrollBar", false);
    assert!(strip(&h).is_some(), "the tabs stay");
    assert!(h.state().grid.hscroll.is_none(), "no scroll bar, and no stale rectangle of it");

    set(&mut h, "view.showSheetTabs", false);
    assert!(strip(&h).is_none() && h.state().grid.hscroll.is_none(), "neither");
}
