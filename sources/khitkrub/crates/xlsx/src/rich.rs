//! Rich text runs of string items (`<si>`, `<is>`): `<r><rPr>…</rPr><t>…</t></r>`, read into a
//! cell's [`RichText`] and written back from it. Behaviour reference: ISO/IEC 29500-1 §18.4.4 `r`,
//! §18.4.7 `rPr` (`CT_RPrElt`) and §18.4.8 `si`.
//!
//! A string item is shared by cells of different styles, so its runs are kept as read, with the
//! full font each `<rPr>` gives, and turned into the differences from a cell's own font only when
//! that cell is read. A run without `<rPr>` has the cell's font.

use std::fmt::Write as _;

use gridcraft_model::{Color, Font, RichText, RunFont, Underline, VertAlign};

use crate::styles::{color_attrs, read_font};
use crate::xml::{El, decode_xstring, esc_attr, num, t_el};

/// One run as the file has it.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadRun {
    pub text: String,
    /// The `<rPr>` font and which of its optional parts it states.
    pub font: Option<(Font, Stated)>,
}

/// The parts of an `<rPr>` that, when absent, leave the cell's own value: the face, the size and
/// the colour. Bold, italic, underline and strikethrough are on or off in every `<rPr>`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stated {
    pub name: bool,
    pub size: bool,
    pub color: bool,
}

/// Runs of a string item, or `None` when it has no run with properties (plain text).
pub fn read_runs(e: &El, palette: &[u32]) -> Option<Vec<ReadRun>> {
    if !e.kids("r").any(|r| r.child("rPr").is_some()) {
        return None;
    }
    let mut out = Vec::new();
    for c in &e.children {
        match c.name.as_str() {
            "t" => out.push(ReadRun { text: decode_xstring(&c.text), font: None }),
            "r" => {
                let text: String = c.kids("t").map(|t| t.text.as_str()).collect();
                let font = c.child("rPr").map(|p| {
                    let stated = Stated {
                        name: p.child("rFont").or_else(|| p.child("name")).is_some(),
                        size: p.child("sz").is_some(),
                        color: p.child("color").is_some(),
                    };
                    (read_font(p, palette), stated)
                });
                out.push(ReadRun { text: decode_xstring(&text), font });
            }
            _ => {}
        }
    }
    Some(out)
}

/// The runs of a cell whose own font is `base`; `None` when they all look like it.
pub fn cell_runs(runs: &[ReadRun], base: &Font) -> Option<RichText> {
    RichText::from_pieces(runs.iter().map(|r| {
        let font = match &r.font {
            None => RunFont::default(),
            Some((f, stated)) => {
                let mut d = RunFont::diff(f, base);
                if !stated.name {
                    d.name = None;
                }
                if !stated.size {
                    d.size = None;
                }
                if !stated.color {
                    d.color = None;
                }
                d
            }
        };
        (r.text.as_str(), font)
    }))
}

/// The `<r>` runs of `text` in a cell whose own font is `base` (the body of an `<si>`), or `None`
/// when the runs don't fit the text.
pub fn runs_xml(text: &str, rich: &RichText, base: &Font) -> Option<String> {
    let segments = rich.segments(text)?;
    let mut s = String::new();
    for (piece, font) in segments {
        let f = font.apply(base);
        // The face follows the theme's body font only while the run keeps the cell's face.
        let minor = base.minor && font.name.is_none();
        let _ = write!(s, "<r>{}{}</r>", rpr_xml(&f, minor), t_el(piece));
    }
    Some(s)
}

/// A run's full font, as Excel writes every `<rPr>`.
fn rpr_xml(f: &Font, minor: bool) -> String {
    let mut s = String::from("<rPr>");
    if f.bold {
        s.push_str("<b/>");
    }
    if f.italic {
        s.push_str("<i/>");
    }
    if f.strike {
        s.push_str("<strike/>");
    }
    match f.underline {
        Underline::None => {}
        Underline::Single => s.push_str("<u/>"),
        Underline::Double => s.push_str("<u val=\"double\"/>"),
        Underline::SingleAccounting => s.push_str("<u val=\"singleAccounting\"/>"),
        Underline::DoubleAccounting => s.push_str("<u val=\"doubleAccounting\"/>"),
    }
    match f.vert {
        VertAlign::Baseline => {}
        VertAlign::Superscript => s.push_str("<vertAlign val=\"superscript\"/>"),
        VertAlign::Subscript => s.push_str("<vertAlign val=\"subscript\"/>"),
    }
    let _ = write!(s, "<sz val=\"{}\"/>", num(f.size as f64));
    if f.color == Color::Auto {
        s.push_str("<color theme=\"1\"/>");
    } else {
        let _ = write!(s, "<color {}/>", color_attrs(&f.color));
    }
    let family = f.family.unwrap_or(2);
    let _ = write!(s, "<rFont val=\"{}\"/><family val=\"{family}\"/>", esc_attr(&f.name));
    if let Some(charset) = f.charset {
        let _ = write!(s, "<charset val=\"{charset}\"/>");
    }
    if minor {
        s.push_str("<scheme val=\"minor\"/>");
    }
    s.push_str("</rPr>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn si(xml: &str) -> El {
        crate::xml::parse(xml.as_bytes()).unwrap_or_else(|_| El::default())
    }

    #[test]
    fn runs_read_as_differences_from_the_cell_font_and_write_back() {
        let e = si("<si><r><t>ab</t></r><r><rPr><b/><sz val=\"11\"/><rFont val=\"Arial\"/></rPr><t>c</t></r><r><rPr><i/></rPr><t>d</t></r></si>");
        let runs = read_runs(&e, &[]).unwrap_or_default();
        assert_eq!(runs.len(), 3);
        let base = Font { name: "Arial".into(), size: 11.0, ..Font::default() };
        let rich = cell_runs(&runs, &base).unwrap_or_default();
        let segs = rich.segments("abcd").unwrap_or_default();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[1].1, &RunFont { bold: Some(true), ..RunFont::default() });
        assert_eq!(segs[2].1, &RunFont { italic: Some(true), ..RunFont::default() });
        let xml = runs_xml("abcd", &rich, &base).unwrap_or_default();
        let back = read_runs(&si(&format!("<si>{xml}</si>")), &[]).unwrap_or_default();
        assert_eq!(cell_runs(&back, &base), Some(rich));
    }

    #[test]
    fn a_workbook_keeps_its_rich_text_through_a_save() -> Result<(), Box<dyn std::error::Error>> {
        use gridcraft_core::{CellRef, Value};
        use gridcraft_model::{Cell, Workbook};
        use std::sync::Arc;
        let mut wb = Workbook::new();
        let bold = RunFont { bold: Some(true), ..RunFont::default() };
        let italic = RunFont { italic: Some(true), ..RunFont::default() };
        let rich = RichText::from_pieces([("ก", bold), ("ขค", RunFont::default()), ("d", italic)]).ok_or("runs")?;
        let sheet = wb.sheet_mut(0).ok_or("no sheet")?;
        let mut cell = Cell::value(Value::text("กขคd"));
        cell.rich = Some(Arc::new(rich.clone()));
        sheet.set_cell(CellRef::new(0, 0), cell);
        // The same text without runs stays a plain item of its own.
        sheet.set_cell(CellRef::new(1, 0), Cell::value(Value::text("กขคd")));
        let bytes = crate::write_xlsx(&wb)?;
        let (back, _) = crate::read_xlsx(&bytes)?;
        let sh = back.sheet(0).ok_or("no sheet")?;
        assert_eq!(sh.cell(CellRef::new(0, 0)).and_then(|c| c.rich.as_deref()), Some(&rich));
        assert_eq!(sh.cell(CellRef::new(1, 0)).and_then(|c| c.rich.as_deref()), None);
        assert_eq!(sh.value(CellRef::new(1, 0)), Value::text("กขคd"));
        Ok(())
    }

    #[test]
    fn coloured_and_italic_runs_write_back() {
        let base = Font::default();
        let red = RunFont { color: Some(Color::Rgb(0xC0_0000)), ..RunFont::default() };
        let italic = RunFont { italic: Some(true), ..RunFont::default() };
        let rich = RichText::from_pieces([("a", RunFont::default()), ("b", red), ("c", italic)]).unwrap_or_default();
        let xml = runs_xml("abc", &rich, &base).unwrap_or_default();
        assert!(xml.contains("<color rgb=\"FFC00000\"/>") && xml.contains("<i/>"), "{xml}");
        let back = read_runs(&si(&format!("<si>{xml}</si>")), &[]).unwrap_or_default();
        assert_eq!(cell_runs(&back, &base), Some(rich));
    }

    #[test]
    fn plain_items_have_no_runs() {
        assert!(read_runs(&si("<si><t>plain</t></si>"), &[]).is_none());
        assert!(read_runs(&si("<si><r><t>a</t></r><r><t>b</t></r></si>"), &[]).is_none());
    }
}
