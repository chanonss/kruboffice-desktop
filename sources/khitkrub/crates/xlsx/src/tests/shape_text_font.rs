//! A text box's and a shape's typeface and size survive a save (owner, 2026-11-28: changing the
//! font of a text box did nothing). The typeface is written for Thai too (`a:cs`), and a shape's
//! text keeps the centring and white colour it is shown with.

use std::io::Read;
use std::sync::Arc;

use gridcraft_model::{Anchor, Color, Shape, ShapeFormat, ShapeKind, ShapeTextAlign, ShapeTextAnchor, Sheet, Workbook};

use crate::{read_xlsx, write_xlsx};

fn book(kind: ShapeKind, text: &str, format: ShapeFormat) -> Workbook {
    let mut sheet = Sheet::new("Sheet1");
    sheet.shapes.push(Shape {
        id: 1,
        kind,
        anchor: Anchor { width: 160.0, height: 80.0, ..Default::default() },
        fill: Color::Rgb(0x44_72_C4),
        line: Color::Auto,
        text: text.into(),
        format,
        math: Default::default(),
    });
    Workbook { sheets: vec![Arc::new(sheet)], ..Default::default() }
}

fn drawing(bytes: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let mut s = String::new();
    archive.by_name("xl/drawings/drawing1.xml").unwrap().read_to_string(&mut s).unwrap();
    s
}

fn thai_font() -> ShapeFormat {
    ShapeFormat { font: Some("TH Sarabun New".into()), font_size: Some(20.0), bold: true, ..Default::default() }
}

#[test]
fn text_box_font_and_size_round_trip_with_the_thai_face() {
    let bytes = write_xlsx(&book(ShapeKind::TextBox, "สวัสดีครับ", thai_font())).unwrap();
    let xml = drawing(&bytes);
    assert!(xml.contains(r#"sz="2000""#), "{xml}");
    assert!(xml.contains(r#"<a:latin typeface="TH Sarabun New"/><a:cs typeface="TH Sarabun New"/>"#), "{xml}");
    let back = read_xlsx(&bytes).unwrap().0;
    let f = &back.sheet(0).unwrap().shapes[0].format;
    assert_eq!((f.font.as_deref(), f.font_size, f.bold), (Some("TH Sarabun New"), Some(20.0), true));
}

#[test]
fn shape_text_keeps_its_font_centring_and_white_colour() {
    let bytes = write_xlsx(&book(ShapeKind::Rectangle, "ข้อความ", thai_font())).unwrap();
    let xml = drawing(&bytes);
    assert!(xml.contains(r#"anchor="ctr""#) && xml.contains(r#"algn="ctr""#), "{xml}");
    assert!(xml.contains(r#"<a:srgbClr val="FFFFFF"/>"#), "{xml}");
    let sp = read_xlsx(&bytes).unwrap().0.sheet(0).unwrap().shapes[0].clone();
    assert_eq!(sp.kind, ShapeKind::Rectangle);
    assert_eq!(sp.text, "ข้อความ");
    assert_eq!((sp.format.font.as_deref(), sp.format.font_size), (Some("TH Sarabun New"), Some(20.0)));
    assert_eq!((sp.format.align, sp.format.anchor), (Some(ShapeTextAlign::Center), Some(ShapeTextAnchor::Middle)));
    assert_eq!(sp.format.text_color, Some(Color::Rgb(0xFF_FF_FF)));
}

#[test]
fn a_text_box_with_its_own_colour_and_alignment_keeps_them() {
    let f = ShapeFormat { text_color: Some(Color::Rgb(0xC0_00_00)), align: Some(ShapeTextAlign::Right), ..Default::default() };
    let xml = drawing(&write_xlsx(&book(ShapeKind::TextBox, "a", f)).unwrap());
    assert!(xml.contains(r#"algn="r""#) && xml.contains("C00000") && !xml.contains("FFFFFF"), "{xml}");
}
