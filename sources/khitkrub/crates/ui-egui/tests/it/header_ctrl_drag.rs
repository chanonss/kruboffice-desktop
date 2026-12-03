//! Ctrl (Cmd on macOS) + drag over the row or column headers adds the swept lines to the areas
//! already selected, as in Excel, driven through real egui pointer events.

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use gridcraft_engine::Session;
use gridcraft_ui_egui::{SheetApp, grid::Geo};
use serde_json::json;

const CMD: Modifiers = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };

fn harness() -> egui_kittest::Harness<'static, SheetApp> {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("selection.set", json!({"range": "B2"})).unwrap();
    let mut h = crate::common::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    h
}

fn header_center(h: &egui_kittest::Harness<'_, SheetApp>, rows: bool, index: u32) -> Pos2 {
    let app = h.state();
    let sheet = app.session.active().unwrap().wb.active().unwrap();
    let geo = Geo::new(sheet, app.grid.rect.unwrap(), app.view().scroll);
    if rows {
        pos2(geo.rect.left() + geo.header_w * 0.5, geo.y(sheet, index) + sheet.row_height(index) * geo.z * 0.5)
    } else {
        pos2(geo.x(sheet, index) + sheet.col_width(index) * geo.z * 0.5, geo.rect.top() + geo.header_h * 0.5)
    }
}

/// Presses at `from`, moves through `path` one frame at a time and releases at the last point.
fn drag(h: &mut egui_kittest::Harness<'_, SheetApp>, from: Pos2, path: &[Pos2], modifiers: Modifiers) {
    h.input_mut().events.push(Event::ModifiersChanged(modifiers));
    h.input_mut()
        .events
        .extend([Event::PointerMoved(from), Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers }]);
    h.step();
    for &p in path {
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    let end = path.last().copied().unwrap_or(from);
    h.input_mut().events.push(Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers });
    h.run_steps(2);
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

fn click(h: &mut egui_kittest::Harness<'_, SheetApp>, at: Pos2, modifiers: Modifiers) {
    drag(h, at, &[], modifiers);
}

fn selection(h: &egui_kittest::Harness<'_, SheetApp>) -> String {
    h.state().session.active().unwrap().selection.a1()
}

fn cols(h: &egui_kittest::Harness<'_, SheetApp>, from: u32, to: u32) -> Vec<Pos2> {
    (from..=to).map(|c| header_center(h, false, c)).collect()
}

#[test]
fn command_drag_over_column_headers_adds_a_range() {
    let mut h = harness();
    // A, then Cmd+C and Cmd+E, as in the report.
    let p = header_center(&h, false, 0);
    click(&mut h, p, Modifiers::NONE);
    let p = header_center(&h, false, 2);
    click(&mut h, p, CMD);
    let p = header_center(&h, false, 4);
    click(&mut h, p, CMD);
    assert_eq!(selection(&h), "A:A,C:C,E:E");
    // Cmd+drag G → L keeps A, C and E and adds G:L.
    let path = cols(&h, 7, 11);
    let p = header_center(&h, false, 6);
    drag(&mut h, p, &path, CMD);
    assert_eq!(selection(&h), "A:A,C:C,E:E,G:L");
    let active = h.state().session.active().unwrap().selection.active;
    assert_eq!(active.col, 6, "the active cell is in the swept columns");
}

#[test]
fn command_drag_follows_the_pointer_back_past_the_press() {
    let mut h = harness();
    let p = header_center(&h, false, 0);
    click(&mut h, p, Modifiers::NONE);
    let mut path = cols(&h, 5, 8);
    path.extend([header_center(&h, false, 4), header_center(&h, false, 3)]);
    let p = header_center(&h, false, 4);
    drag(&mut h, p, &path, CMD);
    assert_eq!(selection(&h), "A:A,D:E");
}

#[test]
fn command_drag_over_row_headers_adds_a_range() {
    let mut h = harness();
    let p = header_center(&h, true, 1);
    click(&mut h, p, Modifiers::NONE);
    let p = header_center(&h, true, 3);
    click(&mut h, p, CMD);
    let path: Vec<Pos2> = (6..=9).map(|r| header_center(&h, true, r)).collect();
    let p = header_center(&h, true, 5);
    drag(&mut h, p, &path, CMD);
    assert_eq!(selection(&h), "2:2,4:4,6:10");
}

#[test]
fn plain_drag_over_column_headers_still_replaces_the_selection() {
    let mut h = harness();
    let p = header_center(&h, false, 0);
    click(&mut h, p, Modifiers::NONE);
    let p = header_center(&h, false, 2);
    click(&mut h, p, CMD);
    let path = cols(&h, 7, 9);
    let p = header_center(&h, false, 6);
    drag(&mut h, p, &path, Modifiers::NONE);
    assert_eq!(selection(&h), "G:J");
}

#[test]
fn command_click_still_toggles_a_column_off() {
    let mut h = harness();
    let p = header_center(&h, false, 0);
    click(&mut h, p, Modifiers::NONE);
    let p = header_center(&h, false, 2);
    click(&mut h, p, CMD);
    let p = header_center(&h, false, 4);
    click(&mut h, p, CMD);
    let p = header_center(&h, false, 2);
    click(&mut h, p, CMD);
    assert_eq!(selection(&h), "A:A,E:E");
}
