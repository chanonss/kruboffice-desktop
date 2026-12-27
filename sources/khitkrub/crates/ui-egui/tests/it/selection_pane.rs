//! The Selection pane: opened from the panel's title menu, it selects, locks, orders and deletes.

use egui::vec2;
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    for (cell, shape) in [("B2", "rectangle"), ("D2", "ellipse")] {
        session.execute("insert.shape", json!({"kind": shape, "cell": cell})).unwrap();
    }
    let mut h = crate::common::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1300.0, 1000.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    h
}

fn press(h: &mut Harness, label: &str) {
    h.get_all_by_label(label).max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(4);
}

/// The sheet's shapes from the back to the front.
fn order(h: &Harness) -> Vec<u32> {
    h.state().session.active().unwrap().wb.active().unwrap().shapes.iter().map(|s| s.id).collect()
}

#[test]
fn the_pane_selects_locks_orders_and_deletes() {
    let mut h = harness();
    let ids = order(&h);
    let (rect, oval) = (format!("Rectangle {}", ids[0]), format!("Ellipse {}", ids[1]));
    if !gridcraft_ui_egui::panes::panel_shown(&h.ctx) {
        let ctx = h.ctx.clone();
        gridcraft_ui_egui::panes::toggle_panel(h.state_mut(), &ctx);
        h.run_steps(4);
    }
    h.get_by_label_contains("panel menu").click();
    h.run_steps(4);
    press(&mut h, "Selection");
    assert_eq!(gridcraft_ui_egui::panes::active_pane(&h.ctx), Some("selection"));
    // Front-most first.
    assert!(h.get_by_label(&oval).rect().top() < h.get_by_label(&rect).rect().top());
    press(&mut h, &rect);
    assert_eq!(h.state().selected_object.map(|o| o.id), Some(ids[0]));
    assert_eq!(gridcraft_ui_egui::panes::active_pane(&h.ctx), Some("selection"), "the Shape pane doesn't take its place");
    press(&mut h, "Bring to Front");
    assert!(h.get_by_label(&rect).rect().top() < h.get_by_label(&oval).rect().top());
    // Nothing the engine can't do is offered.
    assert!(h.query_by_label("Hide All").is_none() && h.query_by_label("Group").is_none());
    press(&mut h, &format!("Lock {rect}"));
    press(&mut h, "Delete");
    assert_eq!(order(&h).len(), 2, "a locked object stays");
    press(&mut h, &format!("Unlock {rect}"));
    press(&mut h, "Delete");
    assert_eq!(order(&h), [ids[1]]);
}
