//! The QR code dialog (QR.1, approved by the owner 2026-12-01, draft
//! `ui-experiments/qr-code-2026-12-01`): a link (or any text) in, a live preview, a size, a
//! colour, the link as a caption or not, then Insert in the document, Save as File (PNG or SVG) or
//! Copy Picture. The codes are made by `krub_qr` on the computer itself. A logo picture can go in
//! the middle, in three sizes (QRLOGO.1, owner 2026-12-06, draft `qr-logo/qr-logo-draft-v2.png`):
//! the app picks the file when [`QrAction::PickLogo`] comes back and hands its bytes to
//! [`QrForm::set_logo`].
//!
//! Shared by the three apps: each opens it with its own prefill, draws it inside its dialog
//! window with [`body`], and does what the returned [`QrAction`] asks (KhianKrub inserts an inline
//! picture with a caption line, KhitKrub a picture over the cells, PhutKrub a picture on the
//! slide). Strings are English, translated by the app's `tr`.

use std::sync::Arc;

use egui::{Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};

/// Inches per centimetre, for apps set to inches.
const CM_PER_INCH: f32 = 2.54;
/// The preview's side, points.
const PREVIEW: f32 = 188.0;
/// The size the dialog opens with: medium, 4 cm.
pub const DEFAULT_SIZE: usize = 1;

/// What the dialog holds while it is open.
#[derive(Clone)]
pub struct QrForm {
    /// The link or text, as typed.
    pub text: String,
    /// Index into `krub_qr::SIZES_CM`.
    pub size: usize,
    /// Index into `krub_qr::COLOURS`.
    pub colour: usize,
    /// The link as text under the code.
    pub caption: bool,
    /// The logo in the middle, if any.
    pub logo: Option<Arc<krub_qr::Logo>>,
    /// The logo's file name, as shown.
    pub logo_name: String,
    /// Index into `krub_qr::LOGO_SIZES`.
    pub logo_size: usize,
    /// Why the last picked picture couldn't be the logo (English, translated where shown).
    pub logo_error: Option<&'static str>,
    /// Bumped whenever the logo changes, so the preview redraws.
    logo_gen: u64,
    focus: bool,
    preview: Option<(PreviewKey, TextureHandle)>,
    logo_tex: Option<(u64, TextureHandle)>,
}

/// What the preview was drawn from: text, colour, logo generation, logo size.
type PreviewKey = (String, usize, u64, usize);

impl std::fmt::Debug for QrForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QrForm")
            .field("text", &self.text)
            .field("size", &self.size)
            .field("colour", &self.colour)
            .field("caption", &self.caption)
            .field("logo", &self.logo)
            .field("logo_size", &self.logo_size)
            .finish()
    }
}

impl QrForm {
    /// A form holding `text` (the prefill), medium, black, with the caption.
    pub fn new(text: &str) -> Self {
        QrForm {
            text: text.trim().to_string(),
            size: DEFAULT_SIZE,
            colour: 0,
            caption: true,
            logo: None,
            logo_name: String::new(),
            logo_size: krub_qr::DEFAULT_LOGO_SIZE,
            logo_error: None,
            logo_gen: 0,
            focus: true,
            preview: None,
            logo_tex: None,
        }
    }

    /// Make the picture in `bytes` (a PNG or JPG file called `name`) the logo. A picture that
    /// can't be one leaves the logo as it was and says why in [`QrForm::logo_error`].
    pub fn set_logo(&mut self, bytes: &[u8], name: &str) -> Result<(), krub_qr::LogoError> {
        match krub_qr::Logo::from_bytes(bytes) {
            Ok(logo) => {
                self.logo = Some(Arc::new(logo));
                self.logo_name = std::path::Path::new(name).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.logo_error = None;
                self.logo_gen += 1;
                Ok(())
            }
            Err(e) => {
                self.logo_error = Some(e.message());
                Err(e)
            }
        }
    }

    /// Take the logo out.
    pub fn remove_logo(&mut self) {
        self.logo = None;
        self.logo_name.clear();
        self.logo_error = None;
        self.logo_gen += 1;
    }

    /// The logo and its size, as `krub_qr` takes them.
    pub fn logo_arg(&self) -> Option<(&krub_qr::Logo, usize)> {
        self.logo.as_deref().map(|l| (l, self.logo_size))
    }

    /// The logo as base64 PNG, for the insert command's `logo` param.
    pub fn logo_base64(&self) -> Option<String> {
        self.logo.as_ref().map(|l| l.to_base64())
    }

    /// The text the code holds.
    pub fn content(&self) -> &str {
        krub_qr::clean(&self.text)
    }

    /// Whether a code can be made from the text.
    pub fn valid(&self) -> bool {
        krub_qr::matrix_for(&self.text, self.logo.is_some()).is_ok()
    }

    /// The chosen colour.
    pub fn rgb(&self) -> [u8; 3] {
        krub_qr::COLOURS.get(self.colour).copied().unwrap_or([0, 0, 0])
    }

    /// The colour as `RRGGBB`.
    pub fn hex(&self) -> String {
        let [r, g, b] = self.rgb();
        format!("{r:02X}{g:02X}{b:02X}")
    }

    /// The chosen size, centimetres.
    pub fn size_cm(&self) -> f32 {
        krub_qr::SIZES_CM.get(self.size).copied().unwrap_or(4.0)
    }

    /// The chosen size, points.
    pub fn size_pt(&self) -> f32 {
        krub_qr::cm_to_pt(self.size_cm())
    }

    /// The code as a PNG about 1000 pixels across.
    pub fn png(&self) -> Option<Vec<u8>> {
        krub_qr::png_with(&self.text, self.rgb(), krub_qr::PNG_TARGET, self.logo_arg()).ok()
    }

    /// The code as an SVG picture, with the caption when it is on.
    pub fn svg(&self) -> Option<String> {
        krub_qr::svg_with(&self.text, self.rgb(), self.caption.then_some(self.content()), self.logo_arg()).ok()
    }

    /// The file name to suggest: `qr-<host>.<ext>`.
    pub fn file_name(&self, ext: &str) -> String {
        format!("{}.{ext}", krub_qr::file_stem(&self.text))
    }

    /// Put the code on the clipboard as a picture (egui hands it to the system clipboard on the
    /// desktop and to the browser's on the web). False when there is no code to copy.
    pub fn copy(&self, ctx: &egui::Context) -> bool {
        let Ok(m) = krub_qr::matrix_for(&self.text, self.logo.is_some()) else { return false };
        // About 600 pixels: sharp when pasted, small enough for any clipboard.
        let img = krub_qr::rgba_with(&m, self.rgb(), krub_qr::scale_for(&m, 600), self.logo_arg());
        let size = [img.width() as usize, img.height() as usize];
        ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()));
        true
    }
}

/// What the person asked for. The app does it, then closes the dialog (except after Copy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QrAction {
    Insert,
    SavePng,
    SaveSvg,
    Copy,
    Cancel,
    /// Choose Picture… under Logo: the app asks for a picture and calls [`QrForm::set_logo`].
    PickLogo,
}

/// The draft's gold: the primary button, the chosen size and colour (the same in the three apps).
pub const GOLD: Color32 = Color32::from_rgb(0xF2, 0xB7, 0x05);
/// Text on [`GOLD`].
pub const ON_GOLD: Color32 = Color32::from_rgb(0x2B, 0x21, 0x00);

/// How the app draws: its translation and its units.
pub struct QrLook<'a> {
    pub tr: &'a dyn Fn(&str) -> String,
    /// Sizes in inches rather than centimetres.
    pub inches: bool,
    /// The app can put a picture on the clipboard (hides Copy Picture when not).
    pub can_copy: bool,
}

/// The English strings the dialog shows, for the apps' translation tests.
pub const STRINGS: &[&str] = &[
    "Make a QR Code from a Link",
    "Link",
    "Paste a web link, an e-mail address or any text",
    "Size",
    "Small",
    "Medium",
    "Large",
    "cm",
    "in",
    "Color",
    "Black color",
    "Navy color",
    "Dark red color",
    "Dark green color",
    "Show the link as text under the QR code",
    "Scan to go to",
    "Copy Picture",
    "Cancel",
    "Save as File",
    "PNG Picture",
    "Works everywhere: chat apps, the web",
    "SVG Vector Picture",
    "Sharp at any size, good for print",
    "Insert in Document",
    "Type or paste a link",
    "This text is too long for a QR code",
    "The link is very long: the QR code will be dense and hard to scan",
    "Logo in the middle",
    "Choose Picture…",
    "Remove",
    "Logo size",
    "A PNG or JPG picture. It is kept small enough for the QR code to still scan",
    "This picture can't be used as a logo: choose a PNG or JPG picture",
    "This picture is too large for a logo",
];

/// The size choices as shown: "Small 3 cm", or in inches.
pub fn size_label(i: usize, look: &QrLook) -> String {
    let name = ["Small", "Medium", "Large"].get(i).copied().unwrap_or("Medium");
    let cm = krub_qr::SIZES_CM.get(i).copied().unwrap_or(4.0);
    let amount = if look.inches { format!("{:.1} {}", cm / CM_PER_INCH, (look.tr)("in")) } else { format!("{} {}", cm, (look.tr)("cm")) };
    format!("{} {amount}", (look.tr)(name))
}

/// Accessible descriptions. (`WidgetType` is renamed in newer egui; the three apps don't all use
/// the same one yet.)
#[allow(deprecated)]
fn radio_info(on: bool, label: &str) -> egui::WidgetInfo {
    egui::WidgetInfo::selected(crate::compat::Role::RadioButton, true, on, label)
}

#[allow(deprecated)]
fn button_info(enabled: bool, label: &str) -> egui::WidgetInfo {
    egui::WidgetInfo::labeled(crate::compat::Role::Button, enabled, label)
}

fn dim(ui: &Ui) -> Color32 {
    ui.visuals().weak_text_color()
}

fn error_red(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(0xF8, 0x71, 0x71) } else { Color32::from_rgb(0xC0, 0x1F, 0x1F) }
}

fn paint_icon(ui: &Ui, r: Rect, name: &str, ink: Color32) {
    crate::tabler_colour::with_colour(ui.ctx(), true, || crate::paint_named(ui.painter(), r, name, ink, true, false));
}

/// The dialog's heading: the QR icon and `title` (the window bar shows it too, in some apps
/// only as plain text).
pub fn heading(ui: &mut Ui, title: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        paint_icon(ui, r, "qrCode", ui.visuals().text_color());
        ui.label(RichText::new(title).strong().size(13.5));
    });
    ui.add_space(6.0);
}

/// One segmented control: the labels side by side, `current` filled with the accent's tint.
fn segments(ui: &mut Ui, labels: &[String], current: &mut usize, accent: Color32) {
    let v = ui.visuals().clone();
    let edge = Stroke::new(1.0, if v.dark_mode { Color32::from_gray(70) } else { Color32::from_rgb(0xCF, 0xD4, 0xDB) });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let n = labels.len();
        for (i, l) in labels.iter().enumerate() {
            let on = *current == i;
            let galley = ui.painter().layout_no_wrap(l.clone(), egui::FontId::proportional(12.5), v.text_color());
            let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, crate::dialog::FIELD_H), Sense::click());
            let radius = CornerRadius {
                nw: if i == 0 { 6 } else { 0 },
                sw: if i == 0 { 6 } else { 0 },
                ne: if i + 1 == n { 6 } else { 0 },
                se: if i + 1 == n { 6 } else { 0 },
            };
            let fill = if on {
                accent.gamma_multiply(if v.dark_mode { 0.45 } else { 0.32 })
            } else if resp.hovered() {
                v.widgets.hovered.weak_bg_fill
            } else {
                crate::dialog::card_fill(&v)
            };
            ui.painter().rect(r, radius, fill, edge, StrokeKind::Inside);
            let pos = r.center() - galley.size() / 2.0;
            ui.painter().galley(pos, galley, v.text_color());
            resp.widget_info(|| radio_info(on, l));
            if resp.clicked() {
                *current = i;
            }
        }
    });
}

/// The four colour swatches; the chosen one ringed in the accent.
fn swatches(ui: &mut Ui, form: &mut QrForm, look: &QrLook) {
    const NAMES: [&str; 4] = ["Black color", "Navy color", "Dark red color", "Dark green color"];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, [r, g, b]) in krub_qr::COLOURS.iter().copied().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
            let name = (look.tr)(NAMES.get(i).copied().unwrap_or("Black color"));
            if form.colour == i {
                ui.painter().rect_stroke(rect, CornerRadius::same(7), Stroke::new(2.0, GOLD), StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0, dim(ui)), StrokeKind::Inside);
            }
            let edge = if ui.visuals().dark_mode { Color32::from_gray(110) } else { Color32::from_black_alpha(40) };
            ui.painter().rect(rect.shrink(4.0), CornerRadius::same(4), Color32::from_rgb(r, g, b), Stroke::new(1.0, edge), StrokeKind::Inside);
            resp.widget_info(|| radio_info(form.colour == i, &name));
            if resp.on_hover_text(name).clicked() {
                form.colour = i;
            }
        }
    });
}

/// The preview: the code on white with a hairline, "Scan to go to" and the text under it.
fn preview(ui: &mut Ui, form: &mut QrForm, look: &QrLook) {
    let key: PreviewKey = (form.content().to_string(), form.colour, form.logo_gen, form.logo_size);
    let stale = form.preview.as_ref().is_none_or(|(k, _)| *k != key);
    if stale {
        form.preview = krub_qr::matrix_for(&key.0, form.logo.is_some()).ok().map(|m| {
            // Whole pixels per module, then drawn without smoothing (the logo is already smooth).
            let img = krub_qr::rgba_with(&m, form.rgb(), krub_qr::scale_for(&m, 400), form.logo_arg());
            let size = [img.width() as usize, img.height() as usize];
            let options = if form.logo.is_some() { egui::TextureOptions::LINEAR } else { egui::TextureOptions::NEAREST };
            let tex = ui.ctx().load_texture("krub-qr-preview", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), options);
            (key, tex)
        });
    }
    let v = ui.visuals().clone();
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, if v.dark_mode { Color32::from_gray(70) } else { Color32::from_rgb(0xE1, 0xE4, 0xE9) }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(PREVIEW, PREVIEW), Sense::hover());
            match &form.preview {
                Some((_, tex)) => {
                    ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    // An empty frame with the QR icon, faint.
                    let ic = Rect::from_center_size(r.center(), vec2(56.0, 56.0));
                    crate::paint_named(ui.painter(), ic, "qrCode", Color32::from_gray(205), true, false);
                }
            }
        });
    ui.add_space(4.0);
    if !form.content().is_empty() {
        ui.vertical_centered(|ui| {
            ui.set_max_width(PREVIEW + 16.0);
            ui.label(RichText::new((look.tr)("Scan to go to")).size(11.5).color(dim(ui)));
            let shown: String = form.content().chars().take(60).collect();
            let shown = if form.content().chars().count() > 60 { format!("{shown}…") } else { shown };
            ui.add(egui::Label::new(RichText::new(shown).size(11.5)).truncate());
        });
    }
}

/// A menu row with an icon, a title and a line under it.
fn menu_item(ui: &mut Ui, icon: &str, title: &str, sub: &str) -> bool {
    let v = ui.visuals().clone();
    let (r, resp) = ui.allocate_exact_size(vec2(268.0, 44.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(5), v.widgets.hovered.weak_bg_fill);
    }
    paint_icon(ui, Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(18.0, 18.0)), icon, v.text_color());
    ui.painter().text(pos2(r.min.x + 36.0, r.min.y + 6.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(13.0), v.text_color());
    ui.painter().text(pos2(r.min.x + 36.0, r.min.y + 25.0), egui::Align2::LEFT_TOP, sub, egui::FontId::proportional(11.0), v.weak_text_color());
    resp.widget_info(|| button_info(true, title));
    resp.clicked()
}

/// A footer button with a drawn icon in front of its text.
fn icon_button(ui: &mut Ui, icon: &str, text: &str, enabled: bool, fill: Option<(Color32, Color32)>, menu: bool) -> egui::Response {
    let v = ui.visuals().clone();
    let ink = match fill {
        Some((_, on)) => on,
        None => v.text_color(),
    };
    let ink = if enabled { ink } else { ink.gamma_multiply(0.45) };
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, ink);
    let extra = if menu { 16.0 } else { 0.0 };
    let w = if icon.is_empty() { 14.0 + galley.size().x + 14.0 } else { 14.0 + 16.0 + 6.0 + galley.size().x + extra + 14.0 };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(w, crate::dialog::FIELD_H + 2.0), sense);
    let (bg, edge) = match fill {
        Some((bg, _)) => (if enabled { bg } else { bg.gamma_multiply(0.45) }, Stroke::NONE),
        // Framed the same in the three apps, whatever their own button style.
        None => {
            (crate::dialog::card_fill(&v), Stroke::new(1.0, if v.dark_mode { Color32::from_gray(80) } else { Color32::from_rgb(0xC9, 0xCE, 0xD6) }))
        }
    };
    let bg = if enabled && resp.hovered() { bg.gamma_multiply(0.88) } else { bg };
    ui.painter().rect(r, CornerRadius::same(crate::dialog::FIELD_RADIUS), bg, edge, StrokeKind::Inside);
    let ic = if icon.is_empty() {
        Rect::from_min_size(pos2(r.min.x + 14.0 - 6.0, r.center().y), vec2(0.0, 0.0))
    } else {
        let ic = Rect::from_center_size(pos2(r.min.x + 14.0 + 8.0, r.center().y), vec2(16.0, 16.0));
        // One ink, as on the draft's buttons.
        crate::tabler_colour::with_colour(ui.ctx(), false, || crate::paint_named(ui.painter(), ic, icon, ink, true, !enabled));
        ic
    };
    ui.painter().galley(pos2(ic.max.x + 6.0, r.center().y - galley.size().y / 2.0), galley.clone(), ink);
    if menu {
        let c = pos2(ic.max.x + 6.0 + galley.size().x + 10.0, r.center().y);
        crate::paint_named(ui.painter(), Rect::from_center_size(c, vec2(10.0, 10.0)), "dropdown", ink, true, !enabled);
    }
    resp.widget_info(|| button_info(enabled, text));
    resp
}

/// Draw the dialog's content (fields left, preview right, then the button row). Returns what was
/// asked for this frame. Enter inserts, Escape cancels.
/// Logo in the middle: the picked picture's thumbnail and name, Choose Picture… and Remove, then
/// the logo's size once there is one.
fn logo_section(ui: &mut Ui, form: &mut QrForm, look: &QrLook) -> Option<QrAction> {
    let tr = look.tr;
    let mut action = None;
    ui.label(RichText::new(tr("Logo in the middle")).size(12.5));
    ui.horizontal(|ui| {
        if let Some(logo) = form.logo.clone() {
            if form.logo_tex.as_ref().is_none_or(|(g, _)| *g != form.logo_gen) {
                let size = [logo.image.width() as usize, logo.image.height() as usize];
                let tex = ui.ctx().load_texture(
                    "krub-qr-logo",
                    egui::ColorImage::from_rgba_unmultiplied(size, logo.image.as_raw()),
                    egui::TextureOptions::LINEAR,
                );
                form.logo_tex = Some((form.logo_gen, tex));
            }
            let (r, resp) = ui.allocate_exact_size(vec2(crate::dialog::FIELD_H, crate::dialog::FIELD_H), Sense::hover());
            let edge = if ui.visuals().dark_mode { Color32::from_gray(70) } else { Color32::from_rgb(0xCF, 0xD4, 0xDB) };
            ui.painter().rect(r, CornerRadius::same(5), Color32::WHITE, Stroke::new(1.0, edge), StrokeKind::Inside);
            if let Some((_, tex)) = &form.logo_tex {
                let room = r.shrink(3.0);
                let (w, h) = (logo.image.width().max(1) as f32, logo.image.height().max(1) as f32);
                let k = room.width() / w.max(h);
                let pic = Rect::from_center_size(room.center(), vec2(w * k, h * k));
                ui.painter().image(tex.id(), pic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            if !form.logo_name.is_empty() {
                resp.on_hover_text(form.logo_name.clone());
            }
        }
        if icon_button(ui, "picture", &tr("Choose Picture…"), true, None, false).clicked() {
            action = Some(QrAction::PickLogo);
        }
        if form.logo.is_some() && icon_button(ui, "", &tr("Remove"), true, None, false).clicked() {
            form.remove_logo();
        }
    });
    if form.logo.is_some() {
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Logo size")).size(12.5));
        let labels: Vec<String> = ["Small", "Medium", "Large"].iter().map(|l| tr(l)).collect();
        segments(ui, &labels, &mut form.logo_size, GOLD);
    }
    let (hint, colour) = match form.logo_error {
        Some(e) => (tr(e), error_red(ui)),
        None => (tr("A PNG or JPG picture. It is kept small enough for the QR code to still scan"), dim(ui)),
    };
    let font = crate::word_wrap::body(ui, 11.5);
    crate::word_wrap::label(ui, &hint, font, colour);
    action
}

pub fn body(ui: &mut Ui, form: &mut QrForm, look: &QrLook) -> Option<QrAction> {
    let tr = look.tr;
    let mut action = None;
    let check = krub_qr::check_for(&form.text, form.logo.is_some());
    let valid = check.is_ok();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(330.0);
            ui.label(RichText::new(tr("Link")).size(12.5));
            let edit = egui::TextEdit::singleline(&mut form.text).desired_width(318.0).hint_text("https://").margin(egui::Margin::symmetric(8, 6));
            let resp = ui.add(edit);
            if form.focus {
                resp.request_focus();
                form.focus = false;
            }
            let (hint, colour) = match check {
                Err(krub_qr::QrError::Empty) => (tr("Paste a web link, an e-mail address or any text"), dim(ui)),
                Err(e) => (tr(e.message()), error_red(ui)),
                Ok(Some(w)) => (tr(w), error_red(ui)),
                Ok(None) => (tr("Paste a web link, an e-mail address or any text"), dim(ui)),
            };
            let font = crate::word_wrap::body(ui, 11.5);
            crate::word_wrap::label(ui, &hint, font, colour);
            ui.add_space(10.0);
            ui.label(RichText::new(tr("Size")).size(12.5));
            let labels: Vec<String> = (0..krub_qr::SIZES_CM.len()).map(|i| size_label(i, look)).collect();
            segments(ui, &labels, &mut form.size, GOLD);
            ui.add_space(10.0);
            ui.label(RichText::new(tr("Color")).size(12.5));
            swatches(ui, form, look);
            ui.add_space(10.0);
            if let Some(a) = logo_section(ui, form, look) {
                action = Some(a);
            }
            ui.add_space(10.0);
            ui.checkbox(&mut form.caption, tr("Show the link as text under the QR code"));
        });
        ui.add_space(14.0);
        ui.vertical(|ui| preview(ui, form, look));
    });
    crate::dialog::footer(ui);
    ui.horizontal(|ui| {
        if look.can_copy && icon_button(ui, "copy", &tr("Copy Picture"), valid, None, false).clicked() {
            action = Some(QrAction::Copy);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, "plus", &tr("Insert in Document"), valid, Some((GOLD, ON_GOLD)), false).clicked() {
                action = Some(QrAction::Insert);
            }
            let save = icon_button(ui, "download", &tr("Save as File"), valid, None, true);
            egui::Popup::menu(&save).show(|ui| {
                if menu_item(ui, "picture", &tr("PNG Picture"), &tr("Works everywhere: chat apps, the web")) {
                    action = Some(QrAction::SavePng);
                    ui.close();
                }
                if menu_item(ui, "svgFile", &tr("SVG Vector Picture"), &tr("Sharp at any size, good for print")) {
                    action = Some(QrAction::SaveSvg);
                    ui.close();
                }
            });
            if icon_button(ui, "", &tr("Cancel"), true, None, false).clicked() {
                action = Some(QrAction::Cancel);
            }
        });
    });
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if action.is_none() && enter && valid {
        action = Some(QrAction::Insert);
    }
    if action.is_none() && escape {
        action = Some(QrAction::Cancel);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_starts_medium_black_with_the_caption() {
        let f = QrForm::new("  https://khiankrub.pages.dev ");
        assert_eq!(f.content(), "https://khiankrub.pages.dev");
        assert!((f.size_cm() - 4.0).abs() < 1e-6 && f.caption && f.hex() == "000000");
        assert!((f.size_pt() - 113.385).abs() < 0.01);
        assert_eq!(f.file_name("png"), "qr-khiankrub.pages.dev.png");
        assert!(f.png().is_some_and(|p| p.starts_with(b"\x89PNG")));
        assert!(f.svg().is_some_and(|s| s.contains("<text")));
        assert!(!QrForm::new(" ").valid());
    }

    #[test]
    fn a_logo_goes_in_and_out_of_the_form() {
        let mut f = QrForm::new("https://example.com");
        assert!(f.set_logo(b"nope", "x.txt").is_err());
        assert!(f.logo.is_none() && f.logo_error.is_some());
        let png = krub_qr::encode_png(&image::RgbaImage::from_pixel(20, 10, image::Rgba([200, 0, 0, 255])));
        f.set_logo(&png, "/home/a/logo.png").unwrap();
        assert_eq!(f.logo_name, "logo.png");
        assert!(f.logo_error.is_none() && f.valid());
        assert!(f.svg().is_some_and(|s| s.contains("<image ")));
        assert!(f.logo_base64().is_some_and(|b| b.starts_with("iVBOR")));
        f.remove_logo();
        assert!(f.logo.is_none() && f.svg().is_some_and(|s| !s.contains("<image ")));
    }

    #[test]
    fn sizes_follow_the_units() {
        let tr = |s: &str| s.to_string();
        let mut look = QrLook { tr: &tr, inches: false, can_copy: true };
        assert_eq!(size_label(1, &look), "Medium 4 cm");
        look.inches = true;
        assert_eq!(size_label(2, &look), "Large 2.4 in");
    }

    #[test]
    fn the_dialog_draws_and_enter_inserts() {
        let ctx = egui::Context::default();
        let tr = |s: &str| s.to_string();
        let look = QrLook { tr: &tr, inches: false, can_copy: true };
        let mut form = QrForm::new("https://example.com");
        let mut got = None;
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        let mut out = ctx.run_ui(input, |ui| {
            got = body(ui, &mut form, &look);
        });
        out.textures_delta.clear();
        assert_eq!(got, Some(QrAction::Insert));
        assert!(form.preview.is_some());
    }
}
