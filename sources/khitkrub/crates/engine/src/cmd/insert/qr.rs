//! Insert › QR Code (QR.1, owner 2026-12-01): a link or any text as a QR code picture over the
//! cells at the active cell (made here by `krub_qr`, nothing is sent anywhere), with the text in a
//! borderless text box right under it when `caption` is on. One undo step.

use super::{
    Anchor, Color, EngineError, Image, Json, PROTECTED, Result, Session, Shape, ShapeKind, bad, bool_param, cell_param, edit, f64_param, json,
    str_param,
};

/// Points to the sheet's pixels (96 per inch).
const PX_PER_PT: f64 = 96.0 / 72.0;

pub(super) fn insert_qr_code(s: &mut Session, p: &Json) -> Result<Json> {
    let text = krub_qr::clean(str_param(p, "text").unwrap_or("")).to_string();
    let rgb = match str_param(p, "color") {
        Some(c) => parse_hex(c).ok_or_else(|| bad("insert.qrCode", "color must be RRGGBB"))?,
        None => [0, 0, 0],
    };
    let size_pt = f64_param(p, "size").unwrap_or(f64::from(krub_qr::cm_to_pt(4.0))).clamp(18.0, 600.0);
    let caption = bool_param(p, "caption").unwrap_or(true);
    let logo = match str_param(p, "logo") {
        Some(data) => Some(krub_qr::Logo::from_base64(data).map_err(|e| bad("insert.qrCode", e.message()))?),
        None => None,
    };
    let logo_size = f64_param(p, "logoSize").map_or(krub_qr::DEFAULT_LOGO_SIZE, |n| n.clamp(0.0, (krub_qr::LOGO_SIZES.len() - 1) as f64) as usize);
    let png =
        krub_qr::png_with(&text, rgb, krub_qr::PNG_TARGET, logo.as_ref().map(|l| (l, logo_size))).map_err(|e| bad("insert.qrCode", e.message()))?;
    let d = s.doc()?;
    // Sheet protection locks drawing objects.
    if d.wb.active().is_some_and(|sh| sh.is_protected()) {
        return Err(EngineError::Other(PROTECTED.into()));
    }
    let at = cell_param(s, p, "at")?.unwrap_or(d.selection.active);
    let id = d.wb.next_object_id();
    let side = (size_pt * PX_PER_PT) as f32;
    // The caption box is as wide as its text (about 7.5 px a character at 11 pt, at most 400 px:
    // a longer link wraps onto a second line), the picture centred over it.
    let text_w = (text.chars().count() as f32 * 7.5 + 16.0).min(400.0);
    let width = if caption { side.max(text_w) } else { side };
    let anchor = Anchor { locked: false, cell: at, dx: 0.0, dy: 0.0, width: side, height: side, mode: gridcraft_model::AnchorMode::MoveOnly };
    let img = Image { id, anchor: Anchor { dx: (width - side) / 2.0, ..anchor }, data: png.into(), mime: "image/png".into(), alt: text.clone() };
    let label = caption.then(|| {
        let lines = if text.chars().count() as f32 * 7.5 + 16.0 > 400.0 { 2.0 } else { 1.0 };
        let mut format = gridcraft_model::ShapeFormat { no_fill: true, no_line: true, ..Default::default() };
        format.align = Some(gridcraft_model::ShapeTextAlign::Center);
        Shape {
            id: id + 1,
            kind: ShapeKind::TextBox,
            anchor: Anchor { dy: side + 2.0, width, height: 8.0 + 17.0 * lines, ..anchor },
            fill: Color::rgb(255, 255, 255),
            line: Color::rgb(255, 255, 255),
            text: text.clone(),
            format,
            math: Default::default(),
        }
    });
    let sheet = d.wb.active_sheet();
    edit(s, |cx| {
        let sh = cx.sheet_mut(sheet)?;
        sh.images.push(img);
        let shape = label.map(|l| {
            let id = l.id;
            sh.shapes.push(l);
            id
        });
        Ok(json!({"image": id, "caption": shape, "width": side, "height": side}))
    })
}

fn parse_hex(c: &str) -> Option<[u8; 3]> {
    let c = c.trim_start_matches('#');
    if c.len() != 6 || !c.is_ascii() {
        return None;
    }
    let byte = |i: usize| c.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_qr_code_is_one_picture_and_its_caption_in_one_undo_step() {
        let mut s = crate::Session::new();
        s.new_workbook();
        assert!(s.execute("insert.qrCode", json!({"text": " "})).is_err());
        assert!(s.execute("insert.qrCode", json!({"text": "x", "color": "navy"})).is_err());
        let r = s.execute("insert.qrCode", json!({"text": "https://khitkrub.pages.dev", "size": 113.4, "color": "0E2F84"})).unwrap();
        assert!((r["width"].as_f64().unwrap() - 151.2).abs() < 0.1);
        let sh = s.doc().unwrap().wb.active().unwrap();
        assert_eq!(sh.images.len(), 1);
        assert_eq!(sh.shapes.len(), 1);
        assert_eq!(sh.shapes[0].text.to_string(), "https://khitkrub.pages.dev");
        let png = image::load_from_memory(&sh.images[0].data).unwrap();
        assert_eq!(png.width(), png.height());
        s.execute("edit.undo", json!({})).unwrap();
        let sh = s.doc().unwrap().wb.active().unwrap();
        assert!(sh.images.is_empty() && sh.shapes.is_empty());
        // Without the caption: the picture only.
        s.execute("insert.qrCode", json!({"text": "hello", "caption": false})).unwrap();
        let sh = s.doc().unwrap().wb.active().unwrap();
        assert_eq!((sh.images.len(), sh.shapes.len()), (1, 0));
    }
}
