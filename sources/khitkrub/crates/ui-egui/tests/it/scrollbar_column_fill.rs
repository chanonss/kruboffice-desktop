//! The grid reaches under the vertical scrollbar, which floats over its edge: in dark mode the end of
//! the column headings above it is as dark as the rest, not a light square (#2086).

use egui::{Shape, pos2};
use gridcraft_engine::Session;
use gridcraft_ui_egui::{SheetApp, theme::Tokens};
use serde_json::json;

#[test]
/// Dark mode paints the headings' fill to the window's edge, over anything lighter.
fn dark_theme_fills_the_headings_to_the_right_edge() {
    let mut session = Session::new();
    session.new_workbook();
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.state_mut().run("view.theme", json!({"mode": "dark"})).unwrap();
    h.run_steps(6);
    let grid = h.state().grid.rect.expect("grid rect");
    // Above the scrollbar, at the height of the column headings.
    let probe = pos2(grid.right() - 7.0, grid.top() + 5.0);
    let last = h.output().shapes.iter().rev().find_map(|s| match &s.shape {
        Shape::Rect(r) if r.fill.a() == 255 && r.rect.contains(probe) => Some(r.fill),
        _ => None,
    });
    assert_eq!(last, Some(Tokens::dark().header_bg), "the fill at {probe:?}");
}
