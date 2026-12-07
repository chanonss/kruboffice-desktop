//! Insert › QR Code (QR.1, owner 2026-12-01): the shared dialog (`krub_icons::qr_dialog`) in
//! PhutKrub. It opens prefilled with the web or mail link on the selected text or shape; Insert
//! runs `insert.qrCode` (one undo step: the picture centred on the slide, the link in a centred
//! text box under it), Save as File downloads (web) or asks where (desktop), Copy Picture puts
//! the picture on the clipboard. Choose Picture… under Logo picks a picture with the app's
//! picker and puts it in the middle (QRLOGO.1).

use krub_icons::qr_dialog::{QrAction, QrForm, QrLook};
use serde_json::{Value, json};

use super::{Dialog, SlideApp, Ui};

/// The dialog title (English; translated where shown).
pub(crate) const TITLE: &str = "Make a QR Code from a Link";
/// The ribbon button's tooltip.
pub(crate) const TIP: &str = "Make a QR code from a link, then insert it in the document or save it as a file";

/// The web or mail link on the selection, if there is one.
pub(crate) fn link_at_selection(app: &SlideApp) -> Option<String> {
    let seed = super::hyperlink::hyperlink_seed_of(app.session.active());
    match seed.mode {
        "email" if !seed.email.trim().is_empty() => Some(format!("mailto:{}", seed.email.trim())),
        "url" if krub_qr::looks_like_link(&seed.url) && seed.url.trim() != "https://" => Some(seed.url.trim().to_string()),
        _ => None,
    }
}

/// The dialog, prefilled.
pub(crate) fn open(app: &SlideApp) -> Dialog {
    let mut d = Dialog::new("qrCode");
    d.qr = Some(Box::new(QrForm::new(&link_at_selection(app).unwrap_or_default())));
    d
}

/// `insert.qrCode`'s params for what the form holds.
pub(crate) fn insert_params(form: &QrForm) -> Value {
    let mut v = json!({"text": form.content(), "size": form.size_pt(), "color": form.hex(), "caption": form.caption});
    if let Some(logo) = form.logo_base64() {
        v["logo"] = json!(logo);
        v["logoSize"] = json!(form.logo_size);
    }
    v
}

/// Draw the dialog's content and do what was asked; true closes it.
pub(super) fn qr_dialog(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    if d.qr.is_none() {
        d.qr = Some(Box::new(QrForm::new(&link_at_selection(app).unwrap_or_default())));
    }
    let tr = |s: &str| tl!(s).to_string();
    let look = QrLook { tr: &tr, inches: app.session.prefs.units == deckcraft_geom::Unit::Inches, can_copy: true };
    let Some(form) = d.qr.as_mut() else { return true };
    let Some(action) = krub_icons::qr_dialog::body(ui, form, &look) else { return false };
    if action == QrAction::PickLogo {
        if let Some((name, bytes)) = app.pick_qr_logo()
            && let Some(form) = d.qr.as_mut()
        {
            let _ = form.set_logo(&bytes, &name);
        }
        return false;
    }
    let Some(form) = d.qr.as_ref() else { return true };
    let form = form.clone();
    match action {
        QrAction::Cancel => true,
        QrAction::PickLogo => false,
        QrAction::Insert => match app.run("insert.qrCode", insert_params(&form)) {
            Ok(_) => true,
            Err(e) => {
                app.set_status(e.to_string());
                false
            }
        },
        QrAction::Copy => {
            if form.copy(ui.ctx()) {
                app.set_status(tl!("Copied the QR code"));
            }
            false
        }
        QrAction::SavePng => {
            if let Some(bytes) = form.png() {
                save(app, &form.file_name("png"), &bytes);
            }
            true
        }
        QrAction::SaveSvg => {
            if let Some(svg) = form.svg() {
                save(app, &form.file_name("svg"), svg.as_bytes());
            }
            true
        }
    }
}

/// A download on the web, the save picker's path on the desktop.
fn save(app: &mut SlideApp, name: &str, bytes: &[u8]) {
    if let Some(download) = app.services.download.as_mut() {
        download(name, bytes);
        return;
    }
    let name = app.save_suggestion(name);
    let Some(path) = app.services.pick_save.as_mut().and_then(|pick| pick(&name)) else { return };
    let r = match app.services.write.as_mut() {
        Some(write) => write(&path, bytes).map_err(|e| e.to_string()),
        None => Err("saving files needs the desktop app".to_string()),
    };
    if let Err(e) = r {
        app.set_status(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ribbon_opens_the_dialog_and_insert_is_one_undo_step() {
        let mut app = SlideApp::new(deckcraft_engine::Session::with_new(), crate::Services::default());
        app.run("app.dialog", json!({"id": "qrCode"})).unwrap();
        let d = app.dialog.as_ref().unwrap();
        assert_eq!(d.id, "qrCode");
        assert!(d.qr.is_some());
        let before = app.session.active().unwrap().history.undo.len();
        app.run("insert.qrCode", insert_params(&QrForm::new("https://example.com"))).unwrap();
        assert_eq!(app.session.active().unwrap().history.undo.len(), before + 1);
    }

    #[test]
    fn a_logo_picked_in_the_browser_goes_to_the_open_dialog() {
        let inbox = crate::Inbox::default();
        let services = crate::Services { open_async: Some(Box::new(|_: &str, _| {})), inbox: Some(inbox.clone()), ..Default::default() };
        let mut app = SlideApp::new(deckcraft_engine::Session::with_new(), services);
        app.run("app.dialog", json!({"id": "qrCode"})).unwrap();
        assert!(app.pick_qr_logo().is_none());
        let id = app.pending_files.last().unwrap().id;
        let png = krub_qr::encode_png(&image::RgbaImage::from_pixel(12, 12, image::Rgba([10, 120, 10, 255])));
        inbox.lock().unwrap().push(crate::InboxEvent::File(crate::InboxFile { id, name: "logo.png".into(), bytes: png }));
        let media = app.session.active().unwrap().doc.media.len();
        app.drain_inbox();
        assert_eq!(app.session.active().unwrap().doc.media.len(), media, "the logo went onto the slide");
        let form = app.dialog.as_ref().unwrap().qr.as_ref().unwrap();
        assert_eq!(form.logo_name, "logo.png");
        let mut params = insert_params(form);
        params["text"] = json!("https://example.com");
        assert_eq!(params["logoSize"], 1);
        app.run("insert.qrCode", params).unwrap();
        assert_eq!(app.session.active().unwrap().doc.media.len(), media + 1);
    }

    #[test]
    fn every_dialog_string_is_in_thai() {
        let th = crate::i18n::Lang::from_pref("th");
        for s in krub_icons::qr_dialog::STRINGS.iter().chain(&[TITLE, TIP, "QR\nCode", "Copied the QR code"]) {
            assert!(crate::i18n::has(th, s), "no Thai for {s:?}");
        }
    }

    /// Screenshots for review (QR.1): the ribbon button, the dialog with Save as File open and
    /// the result, light and dark, in Thai. Writes to `QR_SHOTS` (a folder).
    #[test]
    #[ignore = "writes screenshots for review"]
    fn screenshots() {
        use egui_kittest::kittest::Queryable;
        let _gpu = crate::gpu_lock::gpu_lock();
        let dir = std::env::var("QR_SHOTS").unwrap_or_else(|_| "/tmp".into());
        for (name, brightness) in [("light", crate::theme::Brightness::Light), ("dark", crate::theme::Brightness::Dark)] {
            let mut s = deckcraft_engine::Session::with_new();
            s.execute("slide.new", &json!({"layout": "titleOnly", "title": "ขอเชิญร่วมตอบแบบสอบถาม"})).ok();
            let mut app = SlideApp::new(s, crate::Services::default());
            app.ui.language = "th".into();
            app.ui.brightness = brightness;
            app.ui.tab = "Insert".into();
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_pixels_per_point(2.0).build_ui_state(
                |ui, app: &mut SlideApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(6);
            h.render().unwrap().save(format!("{dir}/phut-1-ribbon-{name}.png")).unwrap();
            let mut d = Dialog::new("qrCode");
            d.qr = Some(Box::new(QrForm::new("https://phutkrub.pages.dev")));
            h.state_mut().dialog = Some(d);
            h.run_steps(4);
            h.get_by_label_contains("บันทึกเป็นไฟล์").click();
            h.run_steps(4);
            h.render().unwrap().save(format!("{dir}/phut-2-dialog-{name}.png")).unwrap();
            h.state_mut().dialog = None;
            h.run_steps(2);
            h.state_mut().run("insert.qrCode", insert_params(&QrForm::new("https://phutkrub.pages.dev"))).unwrap();
            h.run_steps(6);
            h.render().unwrap().save(format!("{dir}/phut-3-result-{name}.png")).unwrap();
        }
    }
}
