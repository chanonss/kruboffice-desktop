//! A right-click on a column header (A, B, C…) or a row header (1, 2, 3…) opens the header menu
//! (Insert, Delete, Hide, Unhide…) and selects that whole column or row.

use egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::{SheetApp, grid};

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    let mut h = crate::common::builder().with_step_dt(1.0 / 60.0).with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    h
}

/// The centre of `cell`'s column header (`col`) or row header (`!col`).
fn header(h: &Harness, cell: &str, col: bool) -> Pos2 {
    let app = h.state();
    let sh = app.session.active().unwrap().wb.active().unwrap();
    let geo = grid::Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll);
    let r = geo.cell_rect(sh, CellRef::parse(cell).unwrap());
    if col { pos2(r.center().x, (geo.head_top() + geo.cells.top()) / 2.0) } else { pos2((geo.head_left() + geo.cells.left()) / 2.0, r.center().y) }
}

fn button(h: &mut Harness, pos: Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
}

fn right_click(h: &mut Harness, pos: Pos2, quick: bool) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    if !quick {
        h.run_steps(1);
    }
    button(h, pos, true);
    if !quick {
        h.run_steps(1);
    }
    button(h, pos, false);
    h.run_steps(4);
}

fn selection(h: &Harness) -> String {
    h.state().session.active().unwrap().selection.current().a1()
}

#[test]
fn right_clicking_a_column_header_opens_the_header_menu() {
    for quick in [true, false] {
        let mut h = harness();
        let p = header(&h, "C5", true);
        right_click(&mut h, p, quick);
        assert_eq!(h.state().grid.header_menu.map(|m| m.1), Some(false), "column menu open (quick: {quick})");
        assert_eq!(selection(&h), "C:C");
        h.run_steps(4);
        assert!(h.query_by_label("Unhide").is_some(), "the menu is drawn and stays (quick: {quick})");
        assert!(h.state().grid.header_menu.is_some(), "still open after more frames");
    }
}

#[test]
fn right_clicking_a_row_header_opens_the_header_menu() {
    for quick in [true, false] {
        let mut h = harness();
        let p = header(&h, "C5", false);
        right_click(&mut h, p, quick);
        assert_eq!(h.state().grid.header_menu.map(|m| m.1), Some(true), "row menu open (quick: {quick})");
        assert_eq!(selection(&h), "5:5");
        h.run_steps(4);
        assert!(h.query_by_label("Unhide").is_some(), "the menu is drawn and stays (quick: {quick})");
    }
}

/// A right press held `hold` frames (1/60 s each) that wanders `wobble` points before release.
fn long_right_click(h: &mut Harness, p: Pos2, hold: usize, wobble: f32) {
    h.input_mut().events.push(Event::PointerMoved(p));
    h.run_steps(1);
    button(h, p, true);
    h.run_steps(1);
    for _ in 0..hold {
        h.run_steps(1);
    }
    let q = p + egui::vec2(wobble, wobble / 2.0);
    if wobble > 0.0 {
        h.input_mut().events.push(Event::PointerMoved(q));
        h.run_steps(1);
    }
    button(h, q, false);
    h.run_steps(4);
}

/// A right press egui no longer counts as a click (held about a second, or moved more than a few
/// points, as touchpads do) still opens the menu for what was under the press.
#[test]
fn a_held_or_wobbly_right_click_still_opens_the_menu() {
    for (hold, wobble) in [(60, 0.0), (0, 12.0), (30, 25.0)] {
        // Column header, with the column already selected: no column move either.
        let mut h = harness();
        h.state_mut().session.run("selection.set", serde_json::json!({"range": "C:C"})).unwrap();
        h.run_steps(2);
        let p = header(&h, "C5", true);
        long_right_click(&mut h, p, hold, wobble);
        assert_eq!(h.state().grid.header_menu.map(|m| m.1), Some(false), "column menu (hold {hold}, wobble {wobble})");
        assert_eq!(selection(&h), "C:C");
        assert!(h.query_by_label("Unhide").is_some());

        let mut h = harness();
        let p = header(&h, "C5", false);
        long_right_click(&mut h, p, hold, wobble);
        assert_eq!(h.state().grid.header_menu.map(|m| m.1), Some(true), "row menu (hold {hold}, wobble {wobble})");
        assert_eq!(selection(&h), "5:5");

        let mut h = harness();
        let p = center_cell(&h, "C5");
        long_right_click(&mut h, p, hold, wobble);
        assert!(h.state().grid.context_menu.is_some(), "cell menu (hold {hold}, wobble {wobble})");
        assert_eq!(selection(&h), "C5");
    }
}

fn center_cell(h: &Harness, cell: &str) -> Pos2 {
    let app = h.state();
    let sh = app.session.active().unwrap().wb.active().unwrap();
    grid::Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll).cell_rect(sh, CellRef::parse(cell).unwrap()).center()
}
