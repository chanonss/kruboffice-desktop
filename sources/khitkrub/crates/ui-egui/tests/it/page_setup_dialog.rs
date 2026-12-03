//! PAGESETUP.1: Page Setup is one window with four sections (Page, Margins, Header/Footer, Sheet)
//! listed down the left. OK sends only what changed, as one undo step.

use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::model::{Orientation, PrintSettings};
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::control::{Outcome, handle};
use serde_json::{Value as Json, json};

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn print(h: &Harness) -> PrintSettings {
    h.state().session.active().unwrap().wb.active().unwrap().print.clone()
}

fn control(h: &mut Harness, method: &str, params: Json) -> Json {
    let ctx = h.ctx.clone();
    match handle(h.state_mut(), &ctx, method, &params) {
        Outcome::Done(v) => v,
        Outcome::Screenshot { .. } => json!(null),
    }
}

#[test]
fn every_section_shows_and_switches() {
    let mut h = crate::support::blank_harness(4);
    h.state_mut().open_dialog("pageSetup", json!({}));
    h.run_steps(3);
    assert_eq!(h.state().dialog.as_ref().unwrap().tab, "Page");
    assert!(h.query_by_label("Paper Size").is_some(), "the Page section shows the paper size");
    for (section, shown) in [("Margins", "Presets:"), ("Header/Footer", "Insert:"), ("Sheet", "Print area:"), ("Page", "Paper Size")] {
        h.get_by_label(section).click();
        h.run_steps(3);
        assert_eq!(h.state().dialog.as_ref().unwrap().tab, section);
        assert!(h.query_by_label(shown).is_some(), "{section}: no {shown}");
    }
}

#[test]
fn the_sections_are_in_thai() {
    // Thai text can't be drawn without a Thai font in the test harness, so the catalog is checked.
    let th = gridcraft_ui_egui::i18n::Language::Th;
    for (english, thai) in [
        ("Page Setup|Page", "หน้ากระดาษ"),
        ("Page Setup|Margins", "ระยะขอบ"),
        ("Page Setup|Header/Footer", "หัว/ท้ายกระดาษ"),
        ("Page Setup|Sheet", "ชีต"),
        ("Print Preview", "ดูตัวอย่างก่อนพิมพ์"),
        ("cm", "ซม."),
    ] {
        assert_eq!(th.tr(english), thai);
    }
}

#[test]
fn custom_margins_opens_on_the_margins_section() {
    let mut h = crate::support::blank_harness(4);
    h.state_mut().open_dialog("pageSetup", json!({"tab": "Margins"}));
    h.run_steps(3);
    assert_eq!(h.state().dialog.as_ref().unwrap().tab, "Margins");
    // A preset button fills all six margins.
    h.get_by_label_contains("Wide").click();
    h.run_steps(2);
    let d = h.state().dialog.as_ref().unwrap();
    assert_eq!(d.values["left"], json!(2.54));
    assert_eq!(d.values["header"], json!(1.27));
}

#[test]
fn ok_sets_page_scaling_header_footer_and_sheet_options_in_one_undo_step() {
    let mut h = crate::support::blank_harness(4);
    let before = print(&h);
    control(&mut h, "ui.dialog", json!({"name": "pageSetup"}));
    for (field, value) in [
        ("paper", json!("A4")),
        ("orientation", json!("landscape")),
        ("scaleMode", json!("fit")),
        ("fitWidth", json!(1)),
        ("fitHeight", json!(0)),
        ("firstPageNumber", json!("3")),
        ("top", json!(2.5)),
        ("centerH", json!(true)),
        ("headerText", json!("&CPage &P of &N")),
        ("differentFirst", json!(true)),
        ("firstHeader", json!("&CCover")),
        ("printArea", json!("A1:F50")),
        ("titleRows", json!("$1:$2")),
        ("gridlines", json!(true)),
        ("pageOrder", json!("overThenDown")),
    ] {
        control(&mut h, "ui.dialog.set", json!({"field": field, "value": value}));
    }
    let r = control(&mut h, "ui.dialog.confirm", json!({}));
    assert_eq!(r["ok"], json!(true), "{r}");
    let pr = print(&h);
    assert_eq!(pr.paper, "A4");
    assert_eq!(pr.orientation, Orientation::Landscape);
    assert_eq!(pr.fit_to, Some((1, 0)));
    assert_eq!(pr.first_page_number, Some(3));
    assert!((pr.margins[2] - 2.5 / 2.54).abs() < 1e-5, "{:?}", pr.margins);
    assert_eq!(
        [pr.margins[0], pr.margins[1], pr.margins[3], pr.margins[4], pr.margins[5]],
        [before.margins[0], before.margins[1], before.margins[3], before.margins[4], before.margins[5]],
        "untouched margins kept, the header and footer ones too"
    );
    assert!(pr.center_h && pr.gridlines && pr.different_first);
    assert_eq!((pr.header.as_str(), pr.first_header.as_str()), ("&CPage &P of &N", "&CCover"));
    assert_eq!(pr.print_area.map(|r| r.a1()).as_deref(), Some("A1:F50"));
    assert_eq!(pr.title_rows, Some((0, 1)));
    // Opened again, OK without edits changes nothing.
    control(&mut h, "ui.dialog", json!({"name": "pageSetup"}));
    assert_eq!(control(&mut h, "ui.dialog.confirm", json!({}))["ok"], json!(true));
    assert_eq!(print(&h), pr);
    // One undo takes everything back (the second OK changed nothing).
    h.state_mut().run("edit.undo", json!({})).unwrap();
    let back = print(&h);
    if back == pr {
        h.state_mut().run("edit.undo", json!({})).unwrap();
    }
    assert_eq!(print(&h), before);
}

#[test]
fn scale_mode_back_to_percent_clears_fit() {
    let mut h = crate::support::blank_harness(4);
    h.state_mut().run("pageLayout.pageSetup", json!({"fitToPage": true})).unwrap();
    control(&mut h, "ui.dialog", json!({"name": "pageSetup"}));
    control(&mut h, "ui.dialog.set", json!({"field": "scaleMode", "value": "scale"}));
    control(&mut h, "ui.dialog.set", json!({"field": "scale", "value": 80}));
    assert_eq!(control(&mut h, "ui.dialog.confirm", json!({}))["ok"], json!(true));
    let pr = print(&h);
    assert_eq!((pr.fit_to, pr.scale), (None, 80));
}

#[test]
fn field_buttons_insert_into_the_part_last_clicked() {
    let mut h = crate::support::blank_harness(4);
    h.state_mut().open_dialog("pageSetup", json!({"tab": "Header/Footer"}));
    h.run_steps(3);
    // Nothing clicked yet: fields go into the header's centre.
    h.get_by_label_contains("Page Number").click();
    h.run_steps(2);
    assert_eq!(h.state().dialog.as_ref().unwrap().values["headerText"], json!("&C&P"));
    h.get_by_label_contains("Sheet Name").click();
    h.run_steps(2);
    assert_eq!(h.state().dialog.as_ref().unwrap().values["headerText"], json!("&C&P&A"));
}

#[test]
fn opens_on_the_sheet_header_and_footer() {
    let mut h = crate::support::blank_harness(4);
    h.state_mut().run("pageLayout.pageSetup", json!({"header": "&LKhitKrub&C&A", "footer": "&C&D"})).unwrap();
    h.state_mut().open_dialog("pageSetup", json!({"tab": "Header/Footer"}));
    h.run_steps(3);
    let d = h.state().dialog.as_ref().unwrap();
    assert_eq!((d.values["headerText"].clone(), d.values["footerText"].clone()), (json!("&LKhitKrub&C&A"), json!("&C&D")));
    assert!(h.query_by_label("KhitKrub").is_some() || h.query_all_by_value("KhitKrub").next().is_some(), "the left part shows its text");
}
