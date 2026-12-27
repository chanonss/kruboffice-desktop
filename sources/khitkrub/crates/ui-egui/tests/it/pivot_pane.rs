//! The PivotTable pane: in the side panel while the active cell is in a report, with its fields
//! ticked, dragged between and within the areas, and drawn on the shared surfaces.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_ui_egui::{SheetApp, panes};
use serde_json::{Value, json};

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// A report at F3 on Region with the sum of Sales, and the active cell in it.
fn harness(dark: bool) -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    let rows = json!([["Region", "Product", "Sales", "Units"], ["East", "Tea", 100, 5], ["West", "Rice", 80, 4]]);
    session.execute("range.setValues", json!({"range": "A1", "values": rows})).unwrap();
    session
        .execute("insert.pivotTable", json!({"source": "Sheet1!A1:D3", "destination": "Sheet1!F3", "rows": ["Region"], "values": ["Sales"]}))
        .unwrap();
    session.execute("selection.set", json!({"cell": "F3"})).unwrap();
    let mut app = crate::common::app(session);
    app.ui.dark = dark;
    let mut h = crate::common::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1300.0, 1000.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(6);
    h
}

fn select(h: &mut Harness, cell: &str) {
    h.state_mut().run("selection.set", json!({"cell": cell})).unwrap();
    h.run_steps(4);
}

fn press(h: &mut Harness, label: &str) {
    h.get_all_by_label(label).max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(4);
}

fn names(h: &mut Harness, area: &str) -> Vec<String> {
    let info: Value = h.state_mut().session.run("pivot.fields", json!({})).unwrap();
    info[area].as_array().unwrap().iter().map(|f| f["field"].as_str().unwrap().to_string()).collect()
}

fn drag(h: &mut Harness, from: Pos2, to: Pos2) {
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    h.input_mut().events.extend([Event::PointerMoved(from), press(from, true)]);
    h.step();
    for i in 1..=6 {
        h.input_mut().events.push(Event::PointerMoved(from + (to - from) * (i as f32 / 6.0)));
        h.step();
    }
    h.input_mut().events.push(press(to, false));
    h.run_steps(4);
}

fn pill(h: &Harness, field: &str) -> Rect {
    h.get_by_label(&format!("{field} ▾")).rect()
}

#[test]
fn pivot_field_button_surfaces_follow_the_active_theme() {
    for dark in [false, true] {
        let h = harness(dark);
        let r = pill(&h, "Region");
        let fill = h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(s) if s.rect.contains(r.center()) => Some(s),
                _ => None,
            })
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .expect("the field button has a painted background")
            .fill;
        let ctx = h.ctx.clone();
        let mut surface = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| surface = Some(krub_icons::kit::Colors::of(ui).surface));
        assert_eq!(Some(fill), surface, "dark mode: {dark}");
    }
}

/// The pane is one of the side panel's: it opens on entering the report, gives way to a pane picked
/// by hand and to its ×, and comes back only after the selection has left the report, or from the
/// title's menu.
#[test]
fn the_pane_docks_and_stays_closed_until_the_selection_leaves() {
    let mut h = harness(false);
    assert_eq!(panes::active_pane(&h.ctx), Some("obj:pivot"));
    // One panel only: the cells it leaves clear end where it begins.
    let left = h.state().grid.cells_rect.unwrap().right();
    assert!((1300.0 - left - panes::PANE_W).abs() < 40.0, "one panel beside the grid, which ends at {left}");
    // Another pane picked by hand stays while the selection moves inside the report.
    let ctx = h.ctx.clone();
    panes::open_side_pane(h.state_mut(), &ctx, "fmtCells");
    h.run_steps(4);
    assert_eq!(panes::active_pane(&h.ctx), Some("fmtCells"));
    select(&mut h, "F4");
    assert_eq!(panes::active_pane(&h.ctx), Some("fmtCells"));
    select(&mut h, "A1");
    select(&mut h, "F4");
    assert_eq!(panes::active_pane(&h.ctx), Some("obj:pivot"), "back after the selection left the report");
    // Its × closes it the same way.
    press(&mut h, "Close");
    assert_ne!(panes::active_pane(&h.ctx), Some("obj:pivot"));
    select(&mut h, "F3");
    assert_ne!(panes::active_pane(&h.ctx), Some("obj:pivot"));
    // The title's menu brings it back.
    h.get_by_label_contains("panel menu").click();
    h.run_steps(4);
    press(&mut h, "PivotTable");
    assert_eq!(panes::active_pane(&h.ctx), Some("obj:pivot"));
}

#[test]
fn fields_are_searched_ticked_and_dragged() {
    let mut h = harness(false);
    h.get_by_label("Search fields").click();
    h.run_steps(2);
    h.input_mut().events.push(Event::Text("prod".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Units").is_none(), "the search hides the other fields");
    press(&mut h, "Product");
    assert_eq!(names(&mut h, "rows"), ["Region", "Product"]);
    // Within Rows: Product above Region.
    let (from, to) = (pill(&h, "Product").center(), pill(&h, "Region"));
    drag(&mut h, from, Pos2::new(to.center().x, to.top() - 1.0));
    assert_eq!(names(&mut h, "rows"), ["Product", "Region"]);
    // Between areas: Region to Columns, whose box is above Values.
    let from = pill(&h, "Region").center();
    let to = h.get_all_by_label("Columns").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().rect();
    drag(&mut h, from, to.center_bottom() + vec2(0.0, 30.0));
    assert_eq!((names(&mut h, "rows"), names(&mut h, "columns")), (vec!["Product".to_string()], vec!["Region".to_string()]));
    // Dropped outside the areas: nothing changes.
    let from = pill(&h, "Region").center();
    drag(&mut h, from, Pos2::new(300.0, 500.0));
    assert_eq!(names(&mut h, "columns"), ["Region"]);
    // The menu still works, and the layout shows the one in use.
    h.get_by_label("Region ▾").click();
    h.run_steps(3);
    press(&mut h, "Remove Field");
    assert!(names(&mut h, "columns").is_empty());
    h.get_by_label("Layout").click();
    h.run_steps(3);
    press(&mut h, "Tabular");
    let info: Value = h.state_mut().session.run("pivot.fields", json!({})).unwrap();
    assert_eq!(info["layout"], "tabular");
}
