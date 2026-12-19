//! The font of a text box's, WordArt's or shape's text: typeface, size, bold, italic and colour
//! (Home › Font while the object is selected), and its alignment in the box (Home › Alignment),
//! in one undo step.

use super::{EngineError, Json, Result, Session, bad, edit, json};

const C: &str = "shape.textFormat";

/// Home › Font for the selected text box, WordArt or shape. Every parameter is checked before
/// anything changes; a shape that holds no text (a line, an icon, ink, an equation) is refused.
pub(super) fn shape_text_format(s: &mut Session, p: &Json) -> Result<Json> {
    let (sheet, id) = super::objects::editable_shape(s, C, p)?;
    let kind = s.doc()?.wb.sheet(sheet).and_then(|sh| sh.shapes.iter().find(|x| x.id == id)).map(|x| x.kind);
    if !kind.is_some_and(|k| k.holds_text()) {
        return Err(bad(C, "the shape cannot hold text"));
    }
    let font = match p.get("font") {
        None => None,
        Some(Json::Null) => Some(None),
        Some(Json::String(name)) => {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 255 {
                return Err(bad(C, "`font` must be a font name of 1 to 255 characters, or null"));
            }
            Some(Some(name.to_string()))
        }
        Some(_) => return Err(bad(C, "`font` must be a font name or null")),
    };
    let size = match p.get("fontSize") {
        None => None,
        Some(Json::Null) => Some(None),
        Some(v) => match v.as_f64() {
            Some(x) if x.is_finite() && (1.0..=409.0).contains(&x) => Some(Some(((x * 2.0).round() / 2.0) as f32)),
            Some(x) if x.is_finite() => return Err(EngineError::Other("The number must be between 1 and 409.".into())),
            _ => return Err(bad(C, "`fontSize` must be a number from 1 to 409, or null")),
        },
    };
    let step = match p.get("step").map(Json::as_str) {
        None => None,
        Some(Some("up")) => Some(true),
        Some(Some("down")) => Some(false),
        Some(_) => return Err(bad(C, "`step` must be up or down")),
    };
    let flag = |key: &str| -> Result<Option<bool>> {
        match p.get(key) {
            None => Ok(None),
            Some(v) => v.as_bool().map(Some).ok_or_else(|| bad(C, format!("`{key}` must be true or false"))),
        }
    };
    let (bold, italic) = (flag("bold")?, flag("italic")?);
    use gridcraft_model::{ShapeTextAlign, ShapeTextAnchor};
    let align = match p.get("align").map(Json::as_str) {
        None => None,
        Some(Some("left")) => Some(ShapeTextAlign::Left),
        Some(Some("center")) => Some(ShapeTextAlign::Center),
        Some(Some("right")) => Some(ShapeTextAlign::Right),
        Some(_) => return Err(bad(C, "`align` must be left, center or right")),
    };
    let anchor = match p.get("anchor").map(Json::as_str) {
        None => None,
        Some(Some("top")) => Some(ShapeTextAnchor::Top),
        Some(Some("middle")) => Some(ShapeTextAnchor::Middle),
        Some(Some("bottom")) => Some(ShapeTextAnchor::Bottom),
        Some(_) => return Err(bad(C, "`anchor` must be top, middle or bottom")),
    };
    let color = match p.get("color") {
        None => None,
        Some(v) => match crate::cmd::format::color_param(Some(v)).ok_or_else(|| bad(C, "`color` must be a colour or auto"))? {
            gridcraft_model::Color::Auto => Some(None),
            c => Some(Some(c)),
        },
    };
    edit(s, |cx| {
        let shape = cx.sheet_mut(sheet)?.shapes.iter_mut().find(|x| x.id == id).ok_or_else(|| bad(C, "no such shape"))?;
        let f = &mut shape.format;
        if let Some(name) = font {
            f.font = name;
        }
        if let Some(sz) = size {
            f.font_size = sz;
        }
        if let Some(up) = step {
            use crate::cmd::format::SIZES;
            let cur = f.font_size.unwrap_or(gridcraft_model::ShapeKind::DEFAULT_TEXT_SIZE);
            let next = if up {
                SIZES.iter().copied().find(|x| *x > cur).unwrap_or(409.0)
            } else {
                SIZES.iter().rev().copied().find(|x| *x < cur).unwrap_or(1.0)
            };
            f.font_size = Some(next);
        }
        if let Some(b) = bold {
            f.bold = b;
        }
        if let Some(i) = italic {
            f.italic = i;
        }
        if let Some(c) = color {
            f.text_color = c;
        }
        if let Some(a) = align {
            f.align = Some(a);
        }
        if let Some(a) = anchor {
            f.anchor = Some(a);
        }
        Ok(json!({
            "font": f.font,
            "fontSize": f.font_size.unwrap_or(gridcraft_model::ShapeKind::DEFAULT_TEXT_SIZE),
            "bold": f.bold,
            "italic": f.italic,
        }))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn shape(s: &Session, id: u64) -> gridcraft_model::Shape {
        s.active().unwrap().wb.active().unwrap().shapes.iter().find(|x| u64::from(x.id) == id).unwrap().clone()
    }

    fn id_of(r: &serde_json::Value) -> u64 {
        r.get("shape").and_then(serde_json::Value::as_u64).unwrap()
    }

    #[test]
    fn text_box_font_and_size_change_together_and_undo() {
        let mut s = Session::new();
        s.new_workbook();
        let tb = id_of(&s.execute("insert.textBox", json!({"text": "สวัสดี"})).unwrap());
        s.execute("shape.textFormat", json!({"id": tb, "font": "TH Sarabun New", "fontSize": 20})).unwrap();
        let f = shape(&s, tb).format;
        assert_eq!((f.font.as_deref(), f.font_size), (Some("TH Sarabun New"), Some(20.0)));
        s.execute("shape.textFormat", json!({"id": tb, "step": "up"})).unwrap();
        assert_eq!(shape(&s, tb).format.font_size, Some(24.0));
        s.execute("shape.textFormat", json!({"id": tb, "bold": true, "italic": true, "color": "#C00000"})).unwrap();
        let f = shape(&s, tb).format;
        assert!(f.bold && f.italic && f.text_color.is_some());
        s.execute("edit.undo", json!({})).unwrap();
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(shape(&s, tb).format.font_size, Some(20.0), "each change is one undo step");
        s.execute("shape.textFormat", json!({"id": tb, "font": null, "fontSize": null})).unwrap();
        let f = shape(&s, tb).format;
        assert_eq!((f.font, f.font_size), (None, None));
    }

    #[test]
    fn text_box_text_aligns_left_centre_right_and_top_middle_bottom() {
        use gridcraft_model::{ShapeTextAlign, ShapeTextAnchor};
        let mut s = Session::new();
        s.new_workbook();
        let tb = id_of(&s.execute("insert.textBox", json!({"text": "ส.11111\nแบบที่ 178"})).unwrap());
        s.execute("shape.textFormat", json!({"id": tb, "align": "right"})).unwrap();
        assert_eq!(shape(&s, tb).format.align, Some(ShapeTextAlign::Right));
        s.execute("shape.textFormat", json!({"id": tb, "align": "center", "anchor": "bottom"})).unwrap();
        let f = shape(&s, tb).format;
        assert_eq!((f.align, f.anchor), (Some(ShapeTextAlign::Center), Some(ShapeTextAnchor::Bottom)));
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(shape(&s, tb).format.align, Some(ShapeTextAlign::Right), "one undo step");
        assert!(s.execute("shape.textFormat", json!({"id": tb, "align": "justify"})).is_err());
        assert!(s.execute("shape.textFormat", json!({"id": tb, "anchor": 3})).is_err());
        assert_eq!(shape(&s, tb).format.align, Some(ShapeTextAlign::Right));
    }

    #[test]
    fn shapes_take_text_and_its_font_but_lines_do_not() {
        let mut s = Session::new();
        s.new_workbook();
        let rect = id_of(&s.execute("insert.shape", json!({"kind": "rectangle"})).unwrap());
        s.execute("shape.setText", json!({"id": rect, "text": "ข้อความ"})).unwrap();
        s.execute("shape.textFormat", json!({"id": rect, "font": "Sarabun", "fontSize": 16})).unwrap();
        let sp = shape(&s, rect);
        assert_eq!((sp.text.as_str(), sp.format.font.as_deref(), sp.format.font_size), ("ข้อความ", Some("Sarabun"), Some(16.0)));
        let line = id_of(&s.execute("insert.shape", json!({"kind": "line"})).unwrap());
        assert!(s.execute("shape.textFormat", json!({"id": line, "fontSize": 16})).is_err());
        assert!(s.execute("shape.setText", json!({"id": line, "text": "x"})).is_err());
    }

    #[test]
    fn bad_values_change_nothing() {
        let mut s = Session::new();
        s.new_workbook();
        let tb = id_of(&s.execute("insert.textBox", json!({"text": "a"})).unwrap());
        let was = shape(&s, tb);
        for bad in [
            json!({"id": tb, "fontSize": 0}),
            json!({"id": tb, "fontSize": 410}),
            json!({"id": tb, "fontSize": "big"}),
            json!({"id": tb, "font": ""}),
            json!({"id": tb, "font": 3}),
            json!({"id": tb, "step": "sideways"}),
            json!({"id": tb, "bold": "yes"}),
            json!({"id": tb, "color": "not a colour"}),
            json!({"id": 9999, "fontSize": 12}),
            json!({}),
        ] {
            assert!(s.execute("shape.textFormat", bad.clone()).is_err(), "{bad}");
            assert_eq!(shape(&s, tb), was, "{bad}");
        }
    }
}
