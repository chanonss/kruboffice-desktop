//! KaeKrub: the start page's head, as the KrubOffice drafts draw it (`01-start`): a greeting, a box to drop or choose
//! a PDF beside nine tool cards, and, after the recent files, a row of ways to create a PDF. Every card opens a tool
//! group of the engine's catalog and every chip runs a registered command, so the page adds no behaviour of its own.

use craft::behavior::IconId;
use craft::ui::contract::Show as _;
use craft::ui::display::Icon;
use craft::ui::primitives::IconSpec;
use egui::{Color32, FontId, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

const CONTEXT: &str = "KaeKrub ribbon";

/// What the head asked for; the page runs it once the screen has been shown.
pub(crate) enum Asked {
    Open,
    Group(&'static str),
    Command(&'static str),
}

/// The tool cards: a tool group, its icon, and its title and line (English keys translated under [`CONTEXT`]).
const CARDS: [(&str, &str, &str, &str); 9] = [
    ("edit", "tb-cursor-text", "Edit PDF text", "Thai text in its own font"),
    ("combine", "tb-files", "Combine files", "Many files into one"),
    ("export", "tb-file-export", "Convert to Word", "Keep editing in a word processor"),
    ("scan", "tb-scan", "Thai OCR", "Scans into text"),
    ("fill_sign", "tb-signature", "Fill and sign", "Signature, date, stamp"),
    ("compress", "tb-file-zip", "Compress a file", "Small enough to email"),
    ("organize", "tb-layout-grid", "Arrange pages", "Rotate, delete, reorder, split"),
    ("protect", "tb-lock", "Add a password", "Keep the file from opening"),
    ("redact", "tb-redact", "Redact", "ID numbers, phone numbers"),
];

/// The ways to create a PDF: a command of the Create a PDF group, its icon and its label.
pub(crate) const CREATE: [(&str, &str, &str); 4] = [
    ("create.blank", "tb-file", "Blank page"),
    ("create.images", "tb-photo-plus", "From pictures"),
    ("create.multiple", "tb-files", "From several files"),
    ("create.clipboard", "tb-copy", "From the clipboard"),
];

/// The widest the page's content grows, centred in a wider window.
pub(crate) const MAX_WIDTH: f32 = 1100.0;
const GAP: f32 = 14.0;
const CARD_H: f32 = 80.0;
/// The corners of the cards and the drop box, as KrubOffice's floating panels.
const RADIUS: f32 = 16.0;
const GOLD: Color32 = Color32::from_rgb(0xF2, 0xB7, 0x05);

/// A theme colour as egui paints it.
pub(crate) fn token(c: craft::theme::Rgba) -> Color32 {
    let [r, g, b, a] = c.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A card's face: the theme's raised surface, as the ribbon's buttons.
pub(crate) fn card_fill(ui: &egui::Ui) -> Color32 {
    token(craft::ui::runtime::env::Env::of(ui).tokens.color.surface.raised)
}

/// A card's outline: the theme's border.
pub(crate) fn line_stroke(ui: &egui::Ui) -> Stroke {
    Stroke::new(1.0, token(craft::ui::runtime::env::Env::of(ui).tokens.color.line.border))
}

fn cinnabar(ui: &egui::Ui) -> Color32 {
    token(craft::ui::runtime::env::Env::of(ui).tokens.color.accent.text)
}

/// The greeting, the drop box and the tool cards.
pub(crate) fn head(ui: &mut egui::Ui, asked: &mut Vec<Asked>) {
    let width = ui.available_width().min(MAX_WIDTH);
    let strong = ui.visuals().strong_text_color();
    let weak = token(craft::ui::runtime::env::Env::of(ui).tokens.color.text.muted);
    ui.add_space(8.0);
    ui.add(egui::Label::new(egui::RichText::new(tl_ctx!(CONTEXT, "Hello. Open a PDF and start editing")).size(32.0).color(strong)));
    ui.add(egui::Label::new(
        egui::RichText::new(tl_ctx!(CONTEXT, "Edit Thai text in PDF files in their own fonts · it all runs on this device")).size(15.0).color(weak),
    ));
    ui.add_space(18.0);

    let wide = width >= 760.0;
    let drop_w = if wide { (width - 2.0 * GAP) * 0.33 } else { width };
    let rows = if wide { 3 } else { 5 };
    let cards_h = rows as f32 * CARD_H + (rows - 1) as f32 * GAP;
    let top = ui.cursor().min;
    let drop = Rect::from_min_size(top, vec2(drop_w, if wide { cards_h } else { 190.0 }));
    drop_box(ui, drop, asked);
    let (cards_origin, columns, cards_w) =
        if wide { (pos2(drop.right() + GAP, top.y), 3, width - drop_w - GAP) } else { (pos2(top.x, drop.bottom() + GAP), 2, width) };
    let card_w = (cards_w - (columns - 1) as f32 * GAP) / columns as f32;
    let mut bottom = drop.bottom();
    for (i, (group, icon, title, line)) in CARDS.iter().enumerate() {
        let (row, col) = (i / columns, i % columns);
        let at = cards_origin + vec2(col as f32 * (card_w + GAP), row as f32 * (CARD_H + GAP));
        let rect = Rect::from_min_size(at, vec2(card_w, CARD_H));
        bottom = bottom.max(rect.bottom());
        if card(ui, rect, icon, tl_ctx!(CONTEXT, title), tl_ctx!(CONTEXT, line)) {
            asked.push(Asked::Group(group));
        }
    }
    ui.allocate_rect(Rect::from_min_max(top, pos2(top.x + width, bottom)), Sense::hover());
    ui.add_space(8.0);
}

/// The dashed box to drop a PDF on, with the button that opens one; a click anywhere in it opens one too.
fn drop_box(ui: &mut egui::Ui, rect: Rect, asked: &mut Vec<Asked>) {
    let accent = cinnabar(ui);
    let response = ui.interact(rect, ui.scope_id().with("kaekrub-drop-box"), Sense::click());
    let fill = if ui.visuals().dark_mode { Color32::from_rgb(0x33, 0x26, 0x24) } else { Color32::from_rgb(0xFD, 0xF3, 0xF1) };
    ui.painter().rect_filled(rect, RADIUS, fill);
    // The dashes follow the rounded corners.
    let mut outline = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut outline,
        egui::epaint::RoundedRect::new(rect.shrink(1.0), egui::epaint::CornerRadiusF32::same(RADIUS)),
    );
    if let Some(&first) = outline.first() {
        outline.push(first);
    }
    let dash = if response.hovered() { Stroke::new(1.5, accent) } else { Stroke::new(1.5, accent.gamma_multiply(0.6)) };
    ui.painter().extend(egui::Shape::dashed_line(&outline, dash, 6.0, 4.0));
    let center = rect.center();
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(center, vec2(rect.width() - 24.0, 190.0))));
    inner.vertical_centered(|ui| {
        Icon::new(IconSpec::svg(IconId::new("tb-file-plus"))).show(ui);
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(egui::RichText::new(tl_ctx!(CONTEXT, "Drop a PDF here")).size(17.0).color(ui.visuals().strong_text_color()))
                .selectable(false),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(tl_ctx!(CONTEXT, "or")).size(13.0).color(token(craft::ui::runtime::env::Env::of(ui).tokens.color.text.muted)),
            )
            .selectable(false),
        );
        ui.add_space(4.0);
        let label = egui::RichText::new(tl_ctx!(CONTEXT, "Choose a file on this device")).size(14.0).color(Color32::WHITE);
        let button = egui::Button::new(label)
            .fill(token(craft::ui::runtime::env::Env::of(ui).tokens.color.accent.strong))
            .corner_radius(16.0)
            .min_size(vec2(0.0, 32.0));
        if ui.add(button).clicked() {
            asked.push(Asked::Open);
        }
        ui.add_space(6.0);
        let hint = tl_ctx!(CONTEXT, "Open Word files, pictures and other files to turn them into PDF too");
        ui.add(
            egui::Label::new(egui::RichText::new(hint).size(12.5).color(token(craft::ui::runtime::env::Env::of(ui).tokens.color.text.muted)))
                .wrap()
                .selectable(false),
        );
    });
    if response.clicked() {
        asked.push(Asked::Open);
    }
}

/// A tool card: icon, title and line; returns whether it was clicked.
fn card(ui: &mut egui::Ui, rect: Rect, icon: &'static str, title: &str, line: &str) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("kaekrub-card", title)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let stroke = if response.hovered() { Stroke::new(1.5, GOLD) } else { line_stroke(ui) };
    ui.painter().rect(rect, RADIUS, card_fill(ui), stroke, StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), RADIUS + 2.0, ui.visuals().selection.stroke, StrokeKind::Outside);
    }
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(18.0, 16.0))));
    inner.horizontal_top(|ui| {
        Icon::new(IconSpec::svg(IconId::new(icon))).show(ui);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(egui::RichText::new(title).size(17.0).color(ui.visuals().strong_text_color())).truncate().selectable(false));
            ui.add(
                egui::Label::new(egui::RichText::new(line).size(14.0).color(token(craft::ui::runtime::env::Env::of(ui).tokens.color.text.muted)))
                    .truncate()
                    .selectable(false),
            );
        });
    });
    response.clicked()
}

/// The ways to create a PDF, after the recent files: a gold-barred heading and a row of chips.
pub(crate) fn create_row(ui: &mut egui::Ui, asked: &mut Vec<Asked>) {
    crate::chrome::ribbon::section_heading(ui, tl_ctx!(CONTEXT, "Create a new PDF"));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for (command, icon, label) in CREATE {
            let label = tl_ctx!(CONTEXT, label);
            let font = FontId::proportional(14.0);
            let text_w = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE).size().x;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(text_w + 58.0, 36.0), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            let stroke = if response.hovered() { Stroke::new(1.5, GOLD) } else { line_stroke(ui) };
            ui.painter().rect(rect, rect.height() / 2.0, card_fill(ui), stroke, StrokeKind::Inside);
            let ink = token(craft::ui::runtime::env::Env::of(ui).tokens.color.text.normal);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 6.0))));
            inner.horizontal_centered(|ui| {
                Icon::new(IconSpec::svg(IconId::new(icon))).show(ui);
                ui.add_space(4.0);
                ui.add(egui::Label::new(egui::RichText::new(label).font(font).color(ink)).selectable(false));
            });
            if response.clicked() {
                asked.push(Asked::Command(command));
            }
        }
    });
}
