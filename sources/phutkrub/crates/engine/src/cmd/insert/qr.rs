//! Insert › QR Code (QR.1, owner 2026-12-01): a link or any text as a QR code picture centred on
//! the slide (made here by `krub_qr`, nothing is sent anywhere), with the text in a centred text
//! box right under it when `caption` is on. One undo step.

use deckcraft_geom::Xfrm;
use deckcraft_model::style::PictureFill;
use deckcraft_model::text::Align;
use deckcraft_model::{Shape, ShapeKind};
use serde_json::{Value, json};

use super::{add_shape, new_text_box};
use crate::cmd::{bad, bool_param, f64_param, str_param};
use crate::{Result, Session};

/// The caption line's height, points.
const CAPTION_H: f64 = 28.0;

pub(super) fn qr_code(s: &mut Session, p: &Value) -> Result<Value> {
    let text = krub_qr::clean(str_param(p, "text").unwrap_or("")).to_string();
    let rgb = match str_param(p, "color") {
        Some(c) => parse_hex(c).ok_or_else(|| bad("insert.qrCode", "color must be RRGGBB"))?,
        None => [0, 0, 0],
    };
    let side = f64_param(p, "size").unwrap_or(f64::from(krub_qr::cm_to_pt(4.0))).clamp(18.0, 600.0);
    let caption = bool_param(p, "caption").unwrap_or(true);
    let logo = match str_param(p, "logo") {
        Some(data) => Some(krub_qr::Logo::from_base64(data).map_err(|e| bad("insert.qrCode", e.message()))?),
        None => None,
    };
    let logo_size = f64_param(p, "logoSize").map_or(krub_qr::DEFAULT_LOGO_SIZE, |n| n.clamp(0.0, (krub_qr::LOGO_SIZES.len() - 1) as f64) as usize);
    let png =
        krub_qr::png_with(&text, rgb, krub_qr::PNG_TARGET, logo.as_ref().map(|l| (l, logo_size))).map_err(|e| bad("insert.qrCode", e.message()))?;
    let size = s.active().map(|d| d.doc.slide_size).unwrap_or(deckcraft_model::defaults::WIDE);
    let total = side + if caption { CAPTION_H } else { 0.0 };
    let (x, y) = ((size.width - side) / 2.0, (size.height - total) / 2.0);
    let name = format!("{}.png", krub_qr::file_stem(&text));
    let media = s.edit(|doc, _| doc.add_media(&name, "image/png", png).ok_or_else(|| bad("insert.qrCode", "no room for another picture")))?;
    let shape = Shape {
        xfrm: Some(Xfrm::new(x, y, side, side)),
        kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
        descr: text.clone(),
        ..Default::default()
    };
    let id = add_shape(s, "insert.qrCode", shape, true)?;
    let caption_id = if caption {
        // As wide as the slide allows, centred under the code.
        let w = (size.width * 0.8).max(side);
        let mut tb = new_text_box(Xfrm::new((size.width - w) / 2.0, y + side + 2.0, w, CAPTION_H), &text);
        if let Some(body) = tb.text.as_mut() {
            for para in &mut body.paragraphs {
                para.props.align = Some(Align::Center);
            }
        }
        Some(add_shape(s, "insert.qrCode", tb, false)?)
    } else {
        None
    };
    Ok(json!({"id": id, "caption": caption_id, "width": side, "height": side}))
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
    use deckcraft_model::ShapeKind;
    use serde_json::json;

    use crate::Session;

    fn shapes(s: &Session) -> Vec<deckcraft_model::Shape> {
        s.active().and_then(|d| d.doc.slides.get(d.selection.slide)).map(|sl| sl.shapes.clone()).unwrap_or_default()
    }

    #[test]
    fn a_qr_code_is_one_centred_picture_and_its_caption_in_one_undo_step() {
        let mut s = Session::with_new();
        let before = shapes(&s).len();
        assert!(s.execute("insert.qrCode", &json!({"text": " "})).is_err());
        assert!(s.execute("insert.qrCode", &json!({"text": "x", "color": "navy"})).is_err());
        let undo_before = s.active().unwrap().history.undo.len();
        let r = s.execute("insert.qrCode", &json!({"text": "https://phutkrub.pages.dev", "size": 113.4, "color": "0E2F84"})).unwrap();
        assert_eq!(r["width"], 113.4);
        let all = shapes(&s);
        assert_eq!(all.len(), before + 2);
        let pic = all.iter().find(|x| matches!(x.kind, ShapeKind::Picture { .. })).unwrap();
        let size = s.active().unwrap().doc.slide_size;
        let x = pic.xfrm.unwrap();
        assert!(((x.x + x.w / 2.0) - size.width / 2.0).abs() < 0.01, "centred across");
        let caption = all.iter().find(|x| x.text_box).unwrap();
        assert_eq!(caption.text.as_ref().unwrap().text(), "https://phutkrub.pages.dev");
        assert_eq!(s.active().unwrap().history.undo.len(), undo_before + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(shapes(&s).len(), before);
        s.execute("insert.qrCode", &json!({"text": "hello", "caption": false})).unwrap();
        assert_eq!(shapes(&s).len(), before + 1);
        // A logo in the middle (QRLOGO.1); a bad one is refused.
        assert!(s.execute("insert.qrCode", &json!({"text": "hello", "logo": "%%"})).is_err());
        let logo = krub_qr::encode_png(&image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 20, 20, 255])));
        s.execute("insert.qrCode", &json!({"text": "hello", "caption": false, "logo": krub_qr::base64_encode(&logo), "logoSize": 0})).unwrap();
        assert_eq!(shapes(&s).len(), before + 2);
    }
}
