//! Several sheets deleted or renamed together (`home.deleteSheet` with `sheets`, `sheet.renameMany`):
//! one step to undo, references followed, at least one visible sheet kept (owner, 2026-11-30).

use gridcraft_core::CellRef;
use gridcraft_engine::Session;
use gridcraft_model::Visibility;
use serde_json::{Value as Json, json};

fn run(s: &mut Session, command: &str, params: Json) -> Json {
    s.execute(command, params).unwrap()
}

/// Sheets Jan, Feb, Mar, Sum; Sum!A1 adds up A1 of the three months.
fn workbook() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    run(&mut s, "sheet.rename", json!({"sheet": 0, "name": "Jan"}));
    for n in ["Feb", "Mar", "Sum"] {
        run(&mut s, "home.insertSheet", json!({"name": n, "before": 99}));
    }
    run(&mut s, "sheet.activate", json!({"sheet": "Sum"}));
    run(&mut s, "cell.set", json!({"cell": "A1", "input": "=Jan!A1+Feb!A1+Mar!A1"}));
    run(&mut s, "cell.set", json!({"cell": "A2", "input": "=Mar!B2"}));
    s
}

fn names(s: &Session) -> Vec<String> {
    s.doc().unwrap().wb.sheets.iter().map(|s| s.name.clone()).collect()
}

fn formula(s: &Session, sheet: &str, cell: &str) -> String {
    let wb = &s.doc().unwrap().wb;
    wb.sheet(wb.sheet_index(sheet).unwrap()).unwrap().cell(CellRef::parse(cell).unwrap()).unwrap().formula.clone().unwrap().text.clone()
}

#[test]
fn deleting_several_sheets_is_one_step_to_undo() {
    let mut s = workbook();
    run(&mut s, "home.deleteSheet", json!({"sheets": ["Jan", 1]}));
    assert_eq!(names(&s), ["Mar", "Sum"]);
    assert_eq!(formula(&s, "Sum", "A1"), "#REF!+#REF!+Mar!A1");
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(names(&s), ["Jan", "Feb", "Mar", "Sum"]);
    assert_eq!(formula(&s, "Sum", "A1"), "Jan!A1+Feb!A1+Mar!A1");
}

#[test]
fn the_last_visible_sheet_stays() {
    let mut s = workbook();
    let err = s.execute("home.deleteSheet", json!({"sheets": [0, 1, 2, 3]})).unwrap_err();
    assert!(err.to_string().contains("at least one visible worksheet"), "{err}");
    assert_eq!(names(&s).len(), 4);
    // A hidden sheet does not count as the one left.
    run(&mut s, "sheet.hide", json!({"sheet": "Jan"}));
    assert!(s.execute("home.deleteSheet", json!({"sheets": ["Feb", "Mar", "Sum"]})).is_err());
    run(&mut s, "home.deleteSheet", json!({"sheets": ["Feb", "Mar"]}));
    assert_eq!(names(&s), ["Jan", "Sum"]);
    let wb = &s.doc().unwrap().wb;
    assert_eq!(wb.sheet(wb.active_sheet()).unwrap().visibility, Visibility::Visible);
}

#[test]
fn an_unknown_sheet_deletes_nothing() {
    let mut s = workbook();
    assert!(s.execute("home.deleteSheet", json!({"sheets": ["Jan", "Nope"]})).is_err());
    assert!(s.execute("home.deleteSheet", json!({"sheets": []})).is_err());
    assert!(s.execute("home.deleteSheet", json!({"sheets": [true]})).is_err());
    assert_eq!(names(&s).len(), 4);
}

#[test]
fn references_count_the_formulas_that_would_break() {
    let mut s = workbook();
    let r = run(&mut s, "sheet.references", json!({"sheets": ["Jan", "Mar"]}));
    assert_eq!(r["count"], 2);
    assert_eq!(r["first"], "Sum!A1");
    let r = run(&mut s, "sheet.references", json!({"sheets": ["Sum"]}));
    assert_eq!(r["count"], 0);
    // Formulas on the deleted sheets themselves don't count.
    let r = run(&mut s, "sheet.references", json!({"sheets": ["Mar", "Sum"]}));
    assert_eq!(r["count"], 0);
}

#[test]
fn renaming_several_sheets_follows_references_and_undoes_together() {
    let mut s = workbook();
    run(&mut s, "sheet.renameMany", json!({"renames": [{"sheet": "Jan", "name": "2569 Jan"}, {"sheet": 2, "name": "2569 Mar"}]}));
    assert_eq!(names(&s), ["2569 Jan", "Feb", "2569 Mar", "Sum"]);
    assert_eq!(formula(&s, "Sum", "A1"), "'2569 Jan'!A1+Feb!A1+'2569 Mar'!A1");
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(names(&s), ["Jan", "Feb", "Mar", "Sum"]);
    assert_eq!(formula(&s, "Sum", "A1"), "Jan!A1+Feb!A1+Mar!A1");
}

#[test]
fn two_sheets_may_swap_names() {
    let mut s = workbook();
    run(&mut s, "sheet.renameMany", json!({"renames": [{"sheet": "Jan", "name": "Feb"}, {"sheet": "Feb", "name": "Jan"}]}));
    assert_eq!(names(&s), ["Feb", "Jan", "Mar", "Sum"]);
    assert_eq!(formula(&s, "Sum", "A1"), "Feb!A1+Jan!A1+Mar!A1");
}

#[test]
fn a_clash_or_bad_name_renames_nothing() {
    let mut s = workbook();
    for renames in [
        json!([{"sheet": "Jan", "name": "Sum"}]),
        json!([{"sheet": "Jan", "name": "X"}, {"sheet": "Feb", "name": "x"}]),
        json!([{"sheet": "Jan", "name": "a/b"}]),
        json!([{"sheet": "Jan", "name": ""}]),
        json!([{"sheet": "Jan", "name": "A"}, {"sheet": "Jan", "name": "B"}]),
        json!([{"name": "A"}]),
        json!([]),
    ] {
        assert!(s.execute("sheet.renameMany", json!({ "renames": renames })).is_err(), "{renames}");
    }
    assert_eq!(names(&s), ["Jan", "Feb", "Mar", "Sum"]);
}
