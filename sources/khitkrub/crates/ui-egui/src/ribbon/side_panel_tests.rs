//! The side panes driven like a person: Watch Window, sizes, hiding, and the style galleries.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui_kittest::kittest::{NodeT, Queryable};
use gridcraft_engine::Session;
use serde_json::json;

use crate::{Services, SheetApp};

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness(pane: &str) -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("cell.set", json!({"cell": "C5", "input": "=1+2"})).unwrap();
    s.execute("selection.set", json!({"range": "C5"})).unwrap();
    let mut app = SheetApp::new(s, Services::default());
    app.use_prepared_fonts();
    app.grid.pane = Some(pane.to_string());
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1300.0, 2200.0))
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

fn click(h: &mut Harness, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn active(h: &Harness) -> String {
    h.state().session.active().unwrap().selection.active.a1()
}

/// Watch Window: the pill adds the active cell, a click on a row goes to its cell, × removes it.
#[test]
fn a_watched_cell_is_added_gone_to_and_removed() {
    let mut h = harness("watch");
    click(&mut h, "Watch the Active Cell");
    let row = "Sheet1!C5 3 =1+2";
    assert!(h.query_by_label(row).is_some(), "the cell, its value and its formula");
    h.state_mut().session.execute("selection.set", json!({"range": "A1"})).unwrap();
    h.run_steps(2);
    click(&mut h, row);
    assert_eq!(active(&h), "C5", "a click goes to the cell");
    let r = h.get_by_label(row).rect();
    let close = h.get_all_by_label("Delete").find(|n| r.contains(n.rect().center())).unwrap();
    close.click();
    h.run_steps(4);
    assert!(h.query_by_label(row).is_none(), "its × removes it");
}

/// Rows, Columns & Sheets: Fit, hide and unhide act on the active cell's row.
#[test]
fn the_rows_pane_hides_and_shows_the_row() {
    let mut h = harness("rowsCols");
    let hidden = |h: &Harness| h.state().session.active().unwrap().wb.active().unwrap().row_height(4) == 0.0;
    click(&mut h, "Hide Rows");
    assert!(hidden(&h));
    click(&mut h, "Unhide Rows");
    assert!(!hidden(&h));
}

/// The Styles pane applies a cell style, and marks it as the cell's.
#[test]
fn the_styles_pane_marks_the_cells_style() {
    let mut h = harness("cellStyles");
    let on = |h: &Harness, name: &str| h.get_by_label(name).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    assert!(!on(&h, "Good"));
    click(&mut h, "Good");
    assert!(on(&h, "Good"));
}
