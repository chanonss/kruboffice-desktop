//! The Table pane driven like a person: styles, the pen, the cell size, alignment, Lock.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::{ShapeKind, Table};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use krub_icons::table_pane::{Tab, set_tab};
use serde_json::json;

use super::pane_tools::{boxes, choose, chosen, click, type_in};
use crate::{Services, SlideApp};

/// A 3 × 3 table, selected, with the pane at `tab`.
fn harness(tab: Tab) -> (Harness<'static, SlideApp>, u64) {
    let mut s = Session::with_new();
    s.execute("slide.layout", &json!({"layout": "blank"})).unwrap();
    let id = s.execute("insert.table", &json!({"rows": 3, "cols": 3, "rect": [100, 100, 450, 180]})).unwrap()["id"].as_u64().unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1300.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        SlideApp::new(s, Services::default()),
    );
    set_tab(&h.ctx, tab);
    h.run_steps(4);
    (h, id)
}

fn table(h: &Harness<'_, SlideApp>, id: u64) -> Table {
    match &h.state().session.active().unwrap().shape(deckcraft_model::ShapeId(id as u32)).unwrap().kind {
        ShapeKind::Table(t) => t.clone(),
        k => panic!("not a table: {k:?}"),
    }
}

#[test]
fn styles_and_their_options_change_the_table() {
    let (mut h, id) = harness(Tab::Styles);
    click(&mut h, Role::Button, "No Style, Table Grid");
    assert_eq!(table(&h, id).style, "grid");
    click(&mut h, Role::Button, "More Styles");
    click(&mut h, Role::Button, "Dark Style 1 - Accent 3");
    assert_eq!(table(&h, id).style, "dark1-accent3");
    assert!(h.query_by_role_and_label(Role::Button, "Dark Style 1 - Accent 3").is_some(), "the table's style shows among the first");
    let before = table(&h, id);
    for (label, read) in [
        ("Header Row", (|t| t.first_row) as fn(&Table) -> bool),
        ("Total Row", |t| t.last_row),
        ("Banded Rows", |t| t.band_row),
        ("First Column", |t| t.first_col),
        ("Last Column", |t| t.last_col),
        ("Banded Columns", |t| t.band_col),
    ] {
        click(&mut h, Role::CheckBox, label);
        assert_eq!(read(&table(&h, id)), !read(&before), "{label}");
    }
}

#[test]
fn the_pen_draws_on_the_chosen_cells_or_the_whole_table() {
    let (mut h, id) = harness(Tab::Borders);
    choose(&mut h, "Line style", "Dashed");
    assert_eq!(chosen(&h, "Line style").as_deref(), Some("Dashed"));
    type_in(&mut h, "Line weight", 0, "2.25");
    h.state_mut().session.execute("table.selectCells", &json!({"id": id, "from": [1, 1], "to": [1, 1]})).unwrap();
    h.run_steps(3);
    click(&mut h, Role::Button, "Top Border");
    let t = table(&h, id);
    let line = t.cell(1, 1).unwrap().borders[2].clone().expect("the cell's top border");
    assert_eq!(line.width, Some(2.25));
    assert!(matches!(&line.dash, Some(deckcraft_model::style::Dash::Preset { name }) if name == "dash"), "{line:?}");
    assert!(t.cell(0, 0).unwrap().borders[2].is_none(), "only the chosen cell");
    // The whole table's top edge, with the same cell still chosen.
    click(&mut h, Role::Button, "Whole table");
    click(&mut h, Role::Button, "Top Border");
    let t = table(&h, id);
    assert!((0..3).all(|c| t.cell(0, c).unwrap().borders[2].is_some()), "the table's top edge");
    assert!(t.cell(2, 0).unwrap().borders[2].is_none());
}

#[test]
fn rows_columns_sizes_and_alignment() {
    let (mut h, id) = harness(Tab::RowsColumns);
    assert!(boxes(&h, "Height").is_empty(), "no size while no cell is chosen");
    h.state_mut().session.execute("table.selectCells", &json!({"id": id, "from": [1, 2], "to": [1, 2]})).unwrap();
    h.run_steps(3);
    let ppu = h.state().session.prefs.units.points_per_unit();
    type_in(&mut h, "Height", 0, "3");
    type_in(&mut h, "Width", 0, "4");
    let t = table(&h, id);
    assert!((t.rows[1].height - 3.0 * ppu).abs() < 1e-6, "{}", t.rows[1].height);
    assert!((t.cols[2] - 4.0 * ppu).abs() < 1e-6, "{}", t.cols[2]);
    click(&mut h, Role::Button, "Align text to the Middle of the cell");
    click(&mut h, Role::Button, "Cell Margins");
    click(&mut h, Role::Button, "Wide");
    let cell = table(&h, id).cell(1, 2).unwrap().clone();
    assert_ne!(cell, table(&h, id).cell(0, 0).unwrap().clone(), "only the chosen cell");
    for (label, rows, cols) in [("Insert Below", 4, 3), ("Insert Right", 4, 4), ("Delete Rows", 3, 4), ("Delete Columns", 3, 3)] {
        click(&mut h, Role::Button, label);
        let t = table(&h, id);
        assert_eq!((t.n_rows(), t.n_cols()), (rows, cols), "{label}");
    }
}

/// Locking, describing and arranging the table stay in its pane; a locked table's own controls are
/// greyed and Unlock brings them back.
#[test]
fn a_table_can_be_locked_arranged_and_described() {
    let (mut h, id) = harness(Tab::RowsColumns);
    for name in ["Bring to Front", "Send Backward", "Group", "Rotate", "Alt Text", "Selection Pane", "Align to Slide"] {
        assert!(h.query_all_by_role_and_label(Role::Button, name).next().is_some(), "{name}");
    }
    let locked = |h: &Harness<'_, SlideApp>| h.state().session.active().unwrap().shape(deckcraft_model::ShapeId(id as u32)).unwrap().locked;
    click(&mut h, Role::Button, "Lock");
    assert!(locked(&h));
    let greyed =
        |h: &Harness<'_, SlideApp>| h.query_all_by_role_and_label(Role::Button, "Insert Below").next().unwrap().accesskit_node().is_disabled();
    assert!(greyed(&h));
    click(&mut h, Role::Button, "Unlock");
    assert!(!locked(&h) && !greyed(&h));
}
