//! Page Break Preview: dragging the blue outline of the printed pages sets the print area
//! (user request via the owner, 2026-12-08), through real pointer input.

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use gridcraft_engine::core::RangeRef;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, gridcraft_ui_egui::SheetApp>;

fn fixture() -> Harness {
    let mut s = crate::support::blank_session();
    s.execute("range.setValues", json!({"range": "A1", "values": [[1, 2], [3, 4], [5, 6]]})).unwrap();
    s.execute("pageLayout.printArea", json!({"range": "A1:B3"})).unwrap();
    s.execute("view.pageBreakPreview", json!({})).unwrap();
    let mut h = crate::support::stepped_harness(s);
    h.run_steps(3);
    h
}

fn rect(h: &Harness, range: &str) -> egui::Rect {
    let app = h.state();
    let sh = app.session.doc().unwrap().wb.active().unwrap();
    app.grid.geo.as_ref().unwrap().range_rect(sh, RangeRef::parse(range).unwrap())
}

fn print_area(h: &Harness) -> Option<String> {
    h.state().session.doc().unwrap().wb.active().unwrap().print.print_area.map(|r| r.a1())
}

fn drag(h: &mut Harness, from: Pos2, to: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(from));
    h.run_steps(2);
    h.input_mut().events.push(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(2);
    for i in 1..=8 {
        h.input_mut().events.push(Event::PointerMoved(from + (to - from) * (i as f32 / 8.0)));
        h.run_steps(1);
    }
    h.input_mut().events.push(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn dragging_the_outline_grows_and_shrinks_the_print_area() {
    let mut h = fixture();
    assert_eq!(print_area(&h).as_deref(), Some("A1:B3"));
    // The right side, from B's right edge to D's.
    let (from, to) = (rect(&h, "B2").right_center(), rect(&h, "D2").right_center() - vec2(2.0, 0.0));
    drag(&mut h, from, to);
    assert_eq!(print_area(&h).as_deref(), Some("A1:D3"));
    // The bottom side down to row 6.
    let (from, to) = (rect(&h, "B3").center_bottom(), rect(&h, "B6").center_bottom() - vec2(0.0, 2.0));
    drag(&mut h, from, to);
    assert_eq!(print_area(&h).as_deref(), Some("A1:D6"));
    // And back in: the right side to C, one undo step each.
    let (from, to) = (rect(&h, "D2").right_center(), rect(&h, "C2").right_center());
    drag(&mut h, from, to);
    assert_eq!(print_area(&h).as_deref(), Some("A1:C6"));
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(print_area(&h).as_deref(), Some("A1:D6"));
    // A drag inside the cells still selects, and changes no print area.
    let (from, to) = (rect(&h, "B2").center(), rect(&h, "C3").center());
    drag(&mut h, from, to);
    assert_eq!(print_area(&h).as_deref(), Some("A1:D6"));
}
