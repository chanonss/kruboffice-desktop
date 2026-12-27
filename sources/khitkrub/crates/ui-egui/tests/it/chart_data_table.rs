use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_engine::model::{ObjKind, ObjRef};
use serde_json::json;

#[test]
fn the_chart_pane_controls_the_engine_data_table() {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Quarter", "North", "South"], ["Q1", 10, 30], ["Q2", 30, 10]]})).unwrap();
    let id = session.execute("insert.chart", json!({"range": "A1:C3", "type": "column", "at": "E3"})).unwrap()["chart"].as_u64().unwrap() as u32;
    let mut h = crate::support::harness(session, 4);
    h.state_mut().selected_object = Some(ObjRef::new(ObjKind::Chart, id));
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, "Data table").click();
    h.run_steps(2);
    let table = |h: &crate::common::Harness| h.state().session.active().unwrap().wb.active().unwrap().charts[0].data_table.clone();
    assert_eq!(table(&h), None);
    h.get_by_label("Show data table").click();
    h.run_steps(2);
    assert!(table(&h).unwrap().show_keys);
    h.get_by_label("Legend keys").click();
    h.run_steps(2);
    assert!(!table(&h).unwrap().show_keys);
    h.get_by_label("Horizontal borders").click();
    h.run_steps(2);
    assert!(!table(&h).unwrap().horizontal_border);
    h.get_by_label("Show data table").click();
    h.run_steps(2);
    assert_eq!(table(&h), None);
}
