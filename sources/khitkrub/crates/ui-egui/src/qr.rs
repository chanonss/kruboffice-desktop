//! Insert › QR Code (QR.1, owner 2026-12-01): the shared dialog (`krub_icons::qr_dialog`) in
//! KhitKrub. It opens prefilled with the active cell's web or mail hyperlink, else its text when
//! that is a link, else a web link on the clipboard; Insert runs `insert.qrCode` (one undo step:
//! a picture over the cells at the active cell, the link in a borderless text box under it), Save
//! as File downloads (web) or asks where (desktop), Copy Picture puts the picture on the
//! clipboard. Choose Picture… under Logo picks a picture with the app's picture picker (the
//! browser's arrives in the dialog's own inbox) and puts it in the middle (QRLOGO.1).

use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::dialogs::Dialog;
use krub_icons::qr_dialog::{QrAction, QrForm, QrLook};

/// The dialog title (English; translated where shown).
pub const TITLE: &str = "Make a QR Code from a Link";
/// The ribbon button's tooltip.
pub const TIP: &str = "Make a QR code from a link, then insert it in the document or save it as a file";

/// The active cell's web or mail hyperlink.
pub fn link_at_active(app: &SheetApp) -> Option<String> {
    let doc = app.session.active()?;
    let link = doc.wb.active()?.hyperlinks.get(&doc.selection.active)?;
    let t = link.target.trim();
    (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("mailto:")).then(|| t.to_string())
}

/// What the dialog opens with.
pub fn prefill(app: &mut SheetApp) -> String {
    if let Some(link) = link_at_active(app) {
        return link;
    }
    if let Some(doc) = app.session.active()
        && let Some(sheet) = doc.wb.active()
    {
        let text = gridcraft_engine::display::cell_text(&doc.wb, sheet, doc.selection.active);
        if krub_qr::looks_like_link(&text) {
            return text.trim().to_string();
        }
    }
    app.services.paste_text.as_mut().and_then(|f| f()).filter(|t| krub_qr::looks_like_link(t)).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// The dialog, opened by the ribbon (`dialog:qrCode`) or a linked cell's right-click menu.
pub fn open_dialog(app: &mut SheetApp) -> Dialog {
    let mut d = Dialog::custom("qrCode", TITLE, json!({}));
    d.qr = Some(Box::new(QrForm::new(&prefill(app))));
    d
}

/// `insert.qrCode`'s params for what the form holds.
pub fn insert_params(form: &QrForm) -> Json {
    let mut v = json!({"text": form.content(), "size": form.size_pt(), "color": form.hex(), "caption": form.caption});
    if let Some(logo) = form.logo_base64() {
        v["logo"] = json!(logo);
        v["logoSize"] = json!(form.logo_size);
    }
    v
}

/// Draw the dialog's content and do what was asked; clears `open` to close it.
pub fn dialog(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let lang = app.ui.language;
    let tr = |s: &str| lang.tr(s).to_string();
    let look = QrLook { tr: &tr, inches: false, can_copy: true };
    // A picture picked in the browser for the logo. The inbox dies with the dialog, so a late
    // pick can't reach another one.
    let arrived = d.picture_inbox.as_ref().and_then(|inbox| inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop());
    if arrived.is_some() {
        d.picture_inbox = None;
    }
    let Some(form) = d.qr.as_mut() else {
        *open = false;
        return;
    };
    if let Some((name, bytes)) = arrived {
        let _ = form.set_logo(&bytes, &name);
    }
    let Some(action) = krub_icons::qr_dialog::body(ui, form, &look) else { return };
    if action == QrAction::PickLogo {
        pick_logo(app, d);
        return;
    }
    let Some(form) = d.qr.as_mut() else { return };
    let form = form.clone();
    match action {
        QrAction::Cancel => *open = false,
        QrAction::PickLogo => {}
        QrAction::Insert => match app.run("insert.qrCode", insert_params(&form)) {
            Ok(_) => *open = false,
            Err(e) => app.message = Some((TITLE.into(), e)),
        },
        QrAction::Copy => {
            if form.copy(ui.ctx()) {
                app.toast = Some(("Copied the QR code".into(), crate::clock::now_ms()));
            }
        }
        QrAction::SavePng => {
            if let Some(bytes) = form.png() {
                save(app, &form.file_name("png"), &bytes);
            }
            *open = false;
        }
        QrAction::SaveSvg => {
            if let Some(svg) = form.svg() {
                save(app, &form.file_name("svg"), svg.as_bytes());
            }
            *open = false;
        }
    }
}

/// Choose Picture… under Logo: the browser's picker hands the picture to the dialog's inbox; the
/// desktop's returns a path, read here.
fn pick_logo(app: &mut SheetApp, d: &mut Dialog) {
    if let Some(start) = &app.services.pick_picture_async {
        let inbox = crate::Inbox::default();
        start(inbox.clone());
        d.picture_inbox = Some(inbox);
        return;
    }
    let Some(pick) = &app.services.pick_picture else { return };
    let Some(path) = pick() else { return };
    let Some(form) = d.qr.as_mut() else { return };
    match gridcraft_engine::io::read_file(&path) {
        Ok(bytes) => {
            let _ = form.set_logo(&bytes, &path);
        }
        Err(_) => form.logo_error = Some(krub_qr::LogoError::Unreadable.message()),
    }
}

/// A download on the web, the save picker's path on the desktop.
fn save(app: &mut SheetApp, name: &str, bytes: &[u8]) {
    if let Some(download) = &app.services.download {
        download(name, bytes);
        return;
    }
    let Some(pick) = &app.services.pick_save else { return };
    let Some(path) = pick(&app.save_suggestion(name)) else { return };
    if let Err(e) = gridcraft_engine::io::write_file(&path, bytes) {
        app.message = Some((TITLE.into(), e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> SheetApp {
        let mut session = gridcraft_engine::Session::new();
        session.new_workbook();
        SheetApp::new(session, crate::Services::default())
    }

    #[test]
    fn the_ribbon_opens_the_dialog_prefilled_with_the_cells_link() {
        let mut a = app();
        a.run("insert.link", json!({"cell": "A1", "target": "https://khitkrub.pages.dev", "text": "KhitKrub"})).unwrap();
        a.open_dialog("qrCode", json!({}));
        let d = a.dialog.as_ref().unwrap();
        assert_eq!(d.name, "qrCode");
        assert_eq!(d.qr.as_ref().unwrap().content(), "https://khitkrub.pages.dev");
    }

    #[test]
    fn insert_adds_one_picture_in_one_undo_step() {
        let mut a = app();
        a.run("insert.qrCode", insert_params(&QrForm::new("https://example.com"))).unwrap();
        assert_eq!(a.session.active().unwrap().wb.active().unwrap().images.len(), 1);
        a.run("edit.undo", json!({})).unwrap();
        assert!(a.session.active().unwrap().wb.active().unwrap().images.is_empty());
    }

    #[test]
    fn a_logo_picked_in_the_browser_reaches_the_dialog_and_the_picture() {
        let mut a = app();
        a.open_dialog("qrCode", json!({}));
        let mut d = a.dialog.take().unwrap();
        d.qr.as_mut().unwrap().text = "https://example.com".into();
        let inbox = crate::Inbox::default();
        let png = krub_qr::encode_png(&image::RgbaImage::from_pixel(12, 12, image::Rgba([10, 120, 10, 255])));
        inbox.lock().unwrap().push(("logo.png".into(), png));
        d.picture_inbox = Some(inbox);
        let ctx = egui::Context::default();
        let mut open = true;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut a, ui, &mut d, &mut open));
        out.textures_delta.clear();
        let form = d.qr.as_ref().unwrap();
        assert_eq!(form.logo_name, "logo.png");
        assert!(d.picture_inbox.is_none() && open);
        let params = insert_params(form);
        assert_eq!(params["logoSize"], 1);
        a.run("insert.qrCode", params).unwrap();
        assert_eq!(a.session.active().unwrap().wb.active().unwrap().images.len(), 1);
        assert!(a.run("insert.qrCode", json!({"text": "x", "logo": "%%"})).is_err());
    }

    #[test]
    fn every_dialog_string_is_in_thai() {
        let th = crate::i18n::Language::parse("th").unwrap();
        for s in krub_icons::qr_dialog::STRINGS.iter().chain(&[TITLE, TIP, "QR\nCode", "Make QR Code", "Copied the QR code"]) {
            assert_ne!(th.tr(s), *s, "no Thai for {s:?}");
        }
    }
}
