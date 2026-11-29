//! Rich text runs in a cell: entered with `cell.set`, cleared by whole-cell font formats, undone
//! and saved with the workbook.

use gridcraft_core::CellRef;
use gridcraft_model::{RichText, RunFont};
use serde_json::json;

use super::s;
use crate::Session;

fn runs(s: &Session, a1: &str) -> Option<RichText> {
    let c = CellRef::parse(a1)?;
    s.doc().ok()?.wb.active()?.cell(c)?.rich.as_deref().cloned()
}

fn bold() -> RunFont {
    RunFont { bold: Some(true), ..RunFont::default() }
}

#[test]
fn cell_set_keeps_runs_on_text_only() {
    let mut s = s();
    s.execute("cell.set", json!({"cell": "A1", "input": "สวัสดี", "runs": [{"len": 2, "bold": true}, {"len": 4}]})).unwrap();
    let want = RichText::from_pieces([("สว", bold()), ("ัสดี", RunFont::default())]);
    assert_eq!(runs(&s, "A1"), want);
    // A number has one look: its runs are dropped.
    s.execute("cell.set", json!({"cell": "A2", "input": "123", "runs": [{"len": 1, "bold": true}, {"len": 2}]})).unwrap();
    assert_eq!(runs(&s, "A2"), None);
    // Runs that don't fit the text are dropped too.
    s.execute("cell.set", json!({"cell": "A3", "input": "abc", "runs": [{"len": 9, "italic": true}]})).unwrap();
    assert_eq!(runs(&s, "A3"), None);
    // Plain runs are no runs; `text` measures a run.
    s.execute("cell.set", json!({"cell": "A4", "input": "ab", "runs": [{"text": "a"}, {"text": "b", "italic": true}]})).unwrap();
    assert!(runs(&s, "A4").is_some());
    s.execute("cell.set", json!({"cell": "A4", "input": "ab", "runs": [{"text": "ab"}]})).unwrap();
    assert_eq!(runs(&s, "A4"), None);
    // A new value without runs is plain again, and undo brings the runs back.
    s.execute("cell.set", json!({"cell": "A1", "input": "อื่น"})).unwrap();
    assert_eq!(runs(&s, "A1"), None);
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(runs(&s, "A1"), want);
}

#[test]
fn a_whole_cell_format_replaces_that_part_of_the_runs() {
    let mut s = s();
    let input = json!({"cell": "A1", "input": "abc", "runs": [{"len": 1, "bold": true, "italic": true}, {"len": 2}]});
    s.execute("cell.set", input).unwrap();
    // A fill leaves the runs alone.
    s.execute("home.fillColor", json!({"range": "A1", "color": "#FFFF00"})).unwrap();
    assert!(runs(&s, "A1").is_some());
    // Bold for the whole cell clears the runs' bold, keeping their italic.
    s.execute("home.bold", json!({"range": "A1", "on": true})).unwrap();
    let want = RichText::from_pieces([("a", RunFont { italic: Some(true), ..RunFont::default() }), ("bc", RunFont::default())]);
    assert_eq!(runs(&s, "A1"), want);
    s.execute("home.italic", json!({"range": "A:A", "on": false})).unwrap();
    assert_eq!(runs(&s, "A1"), None);
}

#[test]
fn bad_runs_are_refused() {
    let mut s = s();
    assert!(s.execute("cell.set", json!({"cell": "A1", "input": "a", "runs": "bold"})).is_err());
    assert!(s.execute("cell.set", json!({"cell": "A1", "input": "a", "runs": [{"bold": true}]})).is_err());
    assert!(s.execute("cell.set", json!({"cell": "A1", "input": "a", "runs": [{"len": 1, "color": "nope"}]})).is_err());
}
