//! A Thai CSV in Windows-874 (as Thai accounting programs such as Express save it) opens as Thai,
//! and the info bar's Change Encoding… opens it again in another encoding (KhitKrub ENC.1).

use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::{Inbox, Services, SheetApp};
use serde_json::json;

fn cp874(s: &str) -> Vec<u8> {
    s.chars().map(|c| if c.is_ascii() { c as u8 } else { u8::try_from(u32::from(c) - 0x0E01 + 0xA1).unwrap() }).collect()
}

/// The test harness has no Thai font, so the Thai rows sit far below the visible cells.
fn csv(rows: &[&str]) -> String {
    let mut s = String::from("code,qty\r\n");
    for _ in 0..300 {
        s.push_str("0,0\r\n");
    }
    for r in rows {
        s.push_str(r);
        s.push_str("\r\n");
    }
    s
}

fn far(h: &egui_kittest::Harness<'static, SheetApp>) -> String {
    h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::parse("B302").unwrap()).display()
}

#[test]
fn a_thai_csv_opens_as_thai_and_can_be_reopened_in_another_encoding() {
    let inbox: Inbox = Default::default();
    let mut h = crate::support::services_harness(Services { inbox: Some(inbox.clone()), ..Default::default() }, 4);
    inbox.lock().unwrap().push(("stock.CSV".into(), cp874(&csv(&["001,น้ำยาถูพื้น"]))));
    h.run_steps(3);
    assert_eq!(far(&h), "น้ำยาถูพื้น");
    let notice = h.state().notice.clone().expect("the info bar says how the file was read");
    assert!(notice.text.contains("Windows-874"), "{}", notice.text);
    let docs = h.state().session.documents().len();

    h.get_by_label("Change Encoding…").click();
    h.run_steps(3);
    let d = h.state().dialog.as_ref().expect("the encoding dialog");
    assert_eq!(d.name(), "textEncoding");
    assert_eq!(d.values.get("encoding"), Some(&json!("windows-874")));
    assert!(d.values.contains_key("base64"));
    h.state_mut().dialog.as_mut().unwrap().values.insert("encoding".into(), json!("windows-1252"));
    h.get_by_label("   OK   ").click();
    h.run_steps(3);
    assert!(h.state().dialog.is_none());
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
    // The copy in the old encoding is replaced, not kept beside the new one.
    assert_eq!(h.state().session.documents().len(), docs);
    assert_eq!(far(&h), "¹éÓÂÒ¶Ù¾×é¹");
    assert!(h.state().notice.as_ref().is_some_and(|n| n.text.contains("Windows-1252")));
}

#[test]
fn a_utf8_csv_shows_no_encoding_notice() {
    let inbox: Inbox = Default::default();
    let mut h = crate::support::services_harness(Services { inbox: Some(inbox.clone()), ..Default::default() }, 4);
    inbox.lock().unwrap().push(("u.csv".into(), csv(&["น้ำยาถูพื้น,45"]).into_bytes()));
    h.run_steps(3);
    assert_eq!(far(&h), "45");
    assert!(h.state().notice.is_none());
}
