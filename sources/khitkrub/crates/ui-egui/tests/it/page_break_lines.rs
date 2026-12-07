//! Normal view's page breaks (owner, 2026-12-06): after page setup, Print Preview or printing,
//! the grid shows where each printed page ends.

use serde_json::json;

use crate::support::{blank_session, harness};

#[test]
fn page_setup_turns_on_the_page_breaks_and_options_turns_them_off() {
    let mut s = blank_session();
    s.execute("range.setValues", json!({"range": "A1", "values": [["x"]]})).unwrap();
    s.execute("range.setValues", json!({"range": "K80", "values": [["y"]]})).unwrap();
    let mut h = harness(s, 3);
    assert!(!gridcraft_ui_egui::grid::page_breaks_shown(h.state()), "a new workbook shows none, as Excel");
    h.state_mut().run("pageLayout.size", json!({"paper": "A4"})).unwrap();
    h.run_steps(3);
    assert!(gridcraft_ui_egui::grid::page_breaks_shown(h.state()), "page setup shows them");
    let pages = h.state().grid.break_pages.as_ref().map_or(0, |(_, p)| p.len());
    assert!(pages >= 2, "pages tile the view, as Excel: {pages}");
    if let Ok(path) = std::env::var("PAGE_BREAK_SHOT") {
        h.render().unwrap().save(path).unwrap();
    }
    h.state_mut().ui.show_page_breaks = false;
    h.run_steps(2);
    assert!(!gridcraft_ui_egui::grid::page_breaks_shown(h.state()), "Options › Show page breaks turns them off");
}
