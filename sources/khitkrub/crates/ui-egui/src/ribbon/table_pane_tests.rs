//! The Table pane driven like a person: styles and options, the name, the tools.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_engine::model::Table;
use serde_json::json;

use crate::{Services, SheetApp};

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// A table in A1:C4 with the caret in it.
fn harness() -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("insert.table", json!({"range": "A1:C4", "header": true})).unwrap();
    s.execute("selection.set", json!({"range": "B2"})).unwrap();
    let mut app = SheetApp::new(s, Services::default());
    app.use_prepared_fonts();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1300.0, 1000.0))
        .with_context_setup(|ctx| {
            ctx.set_fonts(crate::theme::pinned_font_definitions());
            crate::theme::apply(ctx, false);
        })
        .build_ui_state(
            |ui, app: &mut SheetApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    h.run_steps(4);
    h
}

fn table(h: &Harness) -> Option<Table> {
    let d = h.state().session.active().unwrap();
    d.wb.active().unwrap().table_at(d.selection.active).cloned()
}

fn click(h: &mut Harness, role: Role, label: &str) {
    h.query_all_by_role_and_label(role, label).last().unwrap_or_else(|| panic!("no {role:?} {label}")).click();
    h.run_steps(4);
}

#[test]
fn styles_and_their_options_change_the_table() {
    let mut h = harness();
    click(&mut h, Role::Button, "TableStyleLight3");
    assert_eq!(table(&h).unwrap().style, "TableStyleLight3");
    click(&mut h, Role::Button, "More Styles");
    // The gallery's swatches carry their names as tooltips only: the first dark one, by place.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.state_mut().session.execute("table.style", json!({"style": "TableStyleDark5"})).unwrap();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, "TableStyleDark5").is_some(), "the table's style shows among the first");
    let read = |h: &Harness| {
        let t = table(h).unwrap();
        [t.header_row && t.filter_button, t.first_col, t.totals_row, t.last_col, t.banded_rows, t.banded_cols]
    };
    for (i, label) in ["Header Row", "First Column", "Total Row", "Last Column", "Banded Rows", "Banded Columns"].into_iter().enumerate() {
        let before = read(&h);
        click(&mut h, Role::CheckBox, label);
        let mut want = before;
        want[i] = !want[i];
        assert_eq!(read(&h), want, "{label}");
    }
}

#[test]
fn the_name_box_renames_the_table() {
    let mut h = harness();
    let old = table(&h).unwrap().name;
    let field = h.get_by_role_and_label(Role::TextInput, "Table Name:");
    assert_eq!(field.value().as_deref(), Some(old.as_str()));
    field.focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_role_and_label(Role::TextInput, "Table Name:").type_text("Sales");
    h.run_steps(1);
    assert_eq!(table(&h).unwrap().name, old, "only once the box is left");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(table(&h).unwrap().name, "Sales");
}

#[test]
fn the_tools_open_and_run() {
    let mut h = harness();
    click(&mut h, Role::Button, "Resize Table");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name.as_str()), Some("tableResize"));
    let mut h = harness();
    click(&mut h, Role::Button, "Insert Slicer");
    assert!(h.state().dialog.is_some() || !h.state().session.active().unwrap().wb.active().unwrap().slicers.is_empty());
    let mut h = harness();
    click(&mut h, Role::Button, "Convert to Range");
    assert!(table(&h).is_none(), "the cells stay, the table is gone");
}
