//! Page Setup opens on the active sheet's saved margins, so OK without edits keeps them (issue #524).
//! The fields show centimetres (UNITS.1); the sheet keeps inches.

use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::dialogs::build_params;
use serde_json::json;

fn margins(app: &SheetApp) -> [f32; 6] {
    app.session.active().and_then(|d| d.wb.active()).map(|s| s.print.margins).unwrap_or_default()
}

/// Applies six custom page margins and asserts the engine stored them.
fn app_with_custom_margins() -> SheetApp {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = crate::common::app(session);
    app.run("pageLayout.margins", json!({"left": 2.0, "right": 2.5, "top": 3.0, "bottom": 0.25, "header": 0.1, "footer": 0.2})).unwrap();
    assert_eq!(margins(&app), [2.0, 2.5, 3.0, 0.25, 0.1, 0.2]);
    app
}

#[test]
fn page_setup_ok_without_edits_keeps_custom_margins() {
    // Custom Margins / File > Page Setup open it bare; Print Titles opens it on the Sheet tab.
    for params in [json!({}), json!({"tab": "Sheet"})] {
        let mut app = app_with_custom_margins();
        app.open_dialog("pageSetup", params);
        let d = app.dialog.take().unwrap();
        let shown = ["left", "right", "top", "bottom", "header", "footer"].map(|k| d.values[k].as_f64().unwrap());
        assert_eq!(shown, [5.08, 6.35, 7.62, 0.635, 0.254, 0.508], "in centimetres");
        assert_eq!(d.values["pageOrder"], "downThenOver");
        let params = build_params(&d);
        assert!(params.get("_inches").is_none(), "the hidden value stays in the dialog");
        app.run(d.command.unwrap(), params).unwrap();
        assert_eq!(margins(&app), [2.0, 2.5, 3.0, 0.25, 0.1, 0.2]);
    }
}

#[test]
fn page_setup_one_edited_field_keeps_the_other_margins() {
    let mut app = app_with_custom_margins();
    app.open_dialog("pageSetup", json!({}));
    let mut d = app.dialog.take().unwrap();
    d.values.insert("left".into(), json!(3.81));
    app.run(d.command.unwrap(), build_params(&d)).unwrap();
    assert_eq!(margins(&app), [1.5, 2.5, 3.0, 0.25, 0.1, 0.2], "3.81 cm is 1.5 in");
}

/// Margins that don't come out round in centimetres (Excel's Normal: 0.7" = 1.778 cm, 0.75",
/// 0.3") survive OK without edits, and a value typed in centimetres is converted.
#[test]
fn page_setup_margins_round_trip_through_centimetres() {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = crate::common::app(session);
    app.run("pageLayout.margins", json!({"preset": "normal"})).unwrap();
    let before = margins(&app);
    app.open_dialog("pageSetup", json!({}));
    let d = app.dialog.take().unwrap();
    assert_eq!(d.values["left"], json!(1.778));
    app.run(d.command.unwrap(), build_params(&d)).unwrap();
    assert_eq!(margins(&app), before);
    app.open_dialog("pageSetup", json!({}));
    let mut d = app.dialog.take().unwrap();
    d.values.insert("top".into(), json!(2.0));
    app.run(d.command.unwrap(), build_params(&d)).unwrap();
    let after = margins(&app);
    assert!((after[2] - 2.0 / 2.54).abs() < 1e-6, "{after:?}");
    assert_eq!([after[0], after[1], after[3], after[4], after[5]], [before[0], before[1], before[3], before[4], before[5]]);
}
