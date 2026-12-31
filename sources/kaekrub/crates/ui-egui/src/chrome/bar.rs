//! KaeKrub: the KrubOffice top bar, as KhianKrub draws it (the family's design reference): the navigation panel's
//! button, File, Save / Undo / Redo, the numbered tabs, and the document's name in a red-outlined pill between the last
//! tab and the buttons on the right, all on light glass over the document (`chrome/glass.rs`). The old menu bar and the document tab strip
//! are gone from the window: File keeps the File menu, and the pill lists the open documents.

use craft::behavior::IconId;
use craft::ui::buttons::IconButton;
use craft::ui::contract::Show as _;
use craft::ui::primitives::IconSpec;
use egui::{Color32, FontId, Rect, Sense, Stroke, pos2, vec2};

use super::glass::token;
use super::{doc_tabs, ribbon};
use crate::PdfCraftApp;

const CONTEXT: &str = "KaeKrub ribbon";

/// The gold of the account circle (KrubOffice's band accent).
const GOLD: Color32 = Color32::from_rgb(0xF2, 0xB7, 0x05);
/// The narrowest pill worth drawing, and the room kept on each side of it.
const PILL_MIN_W: f32 = 140.0;
const PILL_MARGIN: f32 = 12.0;

/// The colours of the bar's own drawing, from the theme.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub text: Color32,
    /// The fill of a hovered button.
    pub hover: Color32,
    pub focus: Color32,
    /// A panel button while its panel shows.
    pub on: Color32,
    pub on_edge: Color32,
    /// The app's red: the shown tab and the file pill's outline.
    pub red: Color32,
    pub border: Color32,
}

impl Inks {
    pub(super) fn of(ui: &egui::Ui) -> Self {
        let c = &craft::ui::runtime::env::Env::of(ui).tokens.color;
        let text = token(c.text.normal);
        Self {
            text,
            hover: text.gamma_multiply(0.09),
            focus: token(c.line.focus),
            on: token(c.state.selected),
            on_edge: token(c.accent.border),
            red: token(c.accent.strong),
            border: token(c.line.border),
        }
    }
}

/// KrubOffice's side-panel button: a window with a panel on its side, on a gold pill while the panel shows. Returns the
/// command to run if clicked.
pub(crate) fn panel_toggle_button(ui: &mut egui::Ui, right: bool, swapped: bool, shown: bool) -> Option<&'static str> {
    let (cmd, label) = match (right, swapped) {
        (false, false) | (true, true) => ("view.side_panel", tl_ctx!(CONTEXT, "Navigation panel")),
        (false, true) | (true, false) => ("view.tools_pane", tl_ctx!(CONTEXT, "Tools panel")),
    };
    let inks = Inks::of(ui);
    let size = vec2(32.0, 28.0);
    let (slot, resp) = ui.allocate_exact_size(vec2(size.x, ui.available_height().max(size.y)), Sense::click());
    let pill = Rect::from_center_size(slot.center(), size);
    let radius = size.y / 2.0;
    if shown {
        ui.painter().rect(pill, radius, inks.on, Stroke::new(1.0, inks.on_edge), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(pill, radius, inks.hover);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(pill, radius, Stroke::new(2.0, inks.focus), egui::StrokeKind::Inside);
    }
    let s = 20.0 / 24.0;
    let o = pill.center() - vec2(10.0, 10.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let stroke = Stroke::new(1.5, inks.text);
    let window = Rect::from_min_max(at(3.0, 5.0), at(21.0, 19.0));
    let (x0, x1) = if right { (15.0, 21.0) } else { (3.0, 9.0) };
    if shown {
        ui.painter().rect_filled(Rect::from_min_max(at(x0, 5.0), at(x1, 19.0)), 1.5, inks.text.gamma_multiply(0.55));
    }
    ui.painter().rect_stroke(window, 2.0, stroke, egui::StrokeKind::Middle);
    let edge = if right { 15.0 } else { 9.0 };
    ui.painter().line_segment([at(edge, 5.0), at(edge, 19.0)], stroke);
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, shown, label));
    resp.clicked().then_some(cmd)
}

pub(crate) fn panel_toggle(app: &PdfCraftApp, ui: &mut egui::Ui, right: bool) -> Option<&'static str> {
    let swapped = crate::side_panels::panels_swapped(app);
    let shown = match (right, swapped) {
        (false, false) | (true, true) => app.right().is_some(),
        (false, true) | (true, false) => app.left_open(),
    };
    panel_toggle_button(ui, right, swapped, shown)
}

/// The bar's leading row: everything left of the window's own trailing buttons.
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    ui.horizontal_centered(|ui| {
        show_inner(app, ui);
    });
}

fn show_inner(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let row = ui.max_rect();
    let right = row.right();
    let inks = Inks::of(ui);
    ui.spacing_mut().item_spacing.x = 2.0;
    // KaeKrub: the left button toggles the panel on the left, Tools when the sides are swapped (SIDE.1).
    if let Some(cmd) = panel_toggle(app, ui, false) {
        app.run_command(ui.ctx(), cmd);
    }
    ui.add_space(4.0);
    // KaeKrub: File holds the menus, so a document's HideMenubar (and F8) puts it away with them.
    if !app.hidden_interface().menubar {
        // The menu bar folds titles it has no room for into "…" and a row offers it only its least width: File gets a
        // cell of its own, as wide as its title.
        let title = tl_ctx!(CONTEXT, "File").to_owned();
        let file_w = ui.painter().layout_no_wrap(title, FontId::proportional(13.5), inks.text).size().x + 18.0;
        // KaeKrub: File drops the File menu (`chrome/file.rs`).
        let (rect, file) = ui.allocate_exact_size(vec2(file_w, row.height()), Sense::click());
        let open = app.file.menu_open();
        file.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, tl_ctx!(CONTEXT, "File")));
        if open || file.hovered() {
            let pill = Rect::from_center_size(rect.center(), vec2(rect.width(), 28.0));
            ui.painter().rect_filled(pill, 14.0, if open { inks.on } else { inks.hover });
        }
        if file.has_focus() {
            let pill = Rect::from_center_size(rect.center(), vec2(rect.width(), 28.0));
            ui.painter().rect_stroke(pill, 14.0, Stroke::new(2.0, inks.focus), egui::StrokeKind::Inside);
        }
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, tl_ctx!(CONTEXT, "File"), FontId::proportional(13.5), inks.text);
        app.file.set_button(file);
    }
    ui.add_space(4.0);
    for (icon, command) in [("tb-arrow-back-up", "edit.undo"), ("tb-arrow-forward-up", "edit.redo")] {
        IconButton::command(IconSpec::svg(IconId::new(icon)), command).show(ui);
    }
    // KaeKrub: start the ribbon tabs on the left, right after Save / Undo / Redo (as in KhitKrub and PhutKrub),
    // leaving room for the file pill on the right. Any tabs that do not fit go into a » overflow menu, keeping
    // visible tabs with their labels as KhianKrub does.
    let start = ui.cursor().min.x + 8.0;
    let room_for_tabs = (right - start - PILL_MIN_W - 2.0 * PILL_MARGIN).max(0.0);
    ui.add_space(8.0);
    ribbon::tabs(app, ui, room_for_tabs);
    let tabs_end = ui.cursor().min.x;
    if !(tabs_end.is_finite() && right.is_finite()) {
        return;
    }
    file_pill(app, ui, Rect::from_min_max(pos2(tabs_end.min(right), row.top()), pos2(right, row.bottom())));
}

/// The open document's name, outlined in the app's red and centred in `area`; a click lists the open documents and the start
/// page. With no document open it names the app.
fn file_pill(app: &mut PdfCraftApp, ui: &mut egui::Ui, area: Rect) {
    let doc = app.active_ids().and_then(|(index, id)| {
        let doc = app.session.get(id)?;
        Some((crate::canvas::tab_label(app, index).unwrap_or_else(|| doc.name.clone()), doc.dirty))
    });
    // With no document in front, the pill names the page there, as the window's title does: Combine files, else the app.
    let fallback = if app.combine_showing() { tl!("Combine files") } else { tl!("KaeKrub") };
    let (name, dirty) = doc.unwrap_or_else(|| (fallback.to_string(), false));
    let inks = Inks::of(ui);
    let text = inks.text;
    let font = FontId::proportional(12.5);
    let room = area.width() - 2.0 * PILL_MARGIN - 24.0;
    if room < 40.0 {
        return;
    }
    let width = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), text).size().x;
    let mut shown: String = name.chars().take(240).collect();
    if dirty {
        shown.push_str(" •");
    }
    if width(&shown) > room {
        while !shown.is_empty() && width(&format!("{shown}…")) > room {
            shown.pop();
        }
        shown.push('…');
    }
    let pill = Rect::from_center_size(area.center(), vec2(width(&shown) + 24.0, 26.0));
    let response = ui.interact(pill, ui.scope_id().with("kaekrub-file-pill"), Sense::click());
    let label = if dirty { format!("{name} — {}", tl!("Edited")) } else { name.clone() };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let fill = if response.hovered() { inks.red.gamma_multiply(0.1) } else { Color32::TRANSPARENT };
    ui.painter().rect(pill, 13.0, fill, Stroke::new(1.0, inks.red), egui::StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect_stroke(pill.expand(2.0), 15.0, Stroke::new(2.0, inks.focus), egui::StrokeKind::Outside);
    }
    let galley = ui.painter().layout_no_wrap(shown, font, text);
    let at = pos2(pill.center().x - galley.size().x / 2.0, pill.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(pill.shrink(2.0)).galley(at, galley, text);
    let response = response.on_hover_text(tl_ctx!(CONTEXT, "Open documents"));
    egui::Popup::menu(&response).show(|ui| doc_tabs::documents_menu(app, ui));
    doc_tabs::pill_tab_menu(app, ui, &response);
}

/// The author's initials in a gold circle at the end of the bar, KrubOffice's account circle; nothing without an
/// author name (Preferences ▸ Comments). Returns whether it was clicked.
pub(crate) fn avatar(ui: &mut egui::Ui, author: &str) -> bool {
    let shown = initials(author);
    if shown.is_empty() {
        return false;
    }
    const SIDE: f32 = 28.0;
    ui.add_space(4.0);
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, ui.available_height().max(SIDE)), Sense::click());
    let label = format!("{} — {author}", tl_ctx!(CONTEXT, "Preferences"));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let fill = if response.hovered() { Color32::from_rgb(0xF7, 0xC8, 0x3A) } else { GOLD };
    ui.painter().circle_filled(rect.center(), SIDE / 2.0, fill);
    if response.has_focus() {
        ui.painter().circle_stroke(rect.center(), SIDE / 2.0 + 2.0, Stroke::new(2.0, Inks::of(ui).focus));
    }
    // Dark ink on the gold, as the drafts' account circle.
    let ink = Color32::from_rgb(0x5A, 0x1A, 0x10);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, shown, FontId::proportional(12.5), ink);
    response.on_hover_text(author).clicked()
}

/// Up to two initials of `name`: the first letter of its first two words, a Thai word's first consonant (past a
/// leading vowel such as เ or ไ), Latin letters in capitals.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric() && !('\u{0E40}'..='\u{0E44}').contains(c)))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn initials_take_two_words_and_skip_thai_leading_vowels() {
        assert_eq!(initials("ada lovelace"), "AL");
        assert_eq!(initials("สมชาย ใจดี"), "สจ");
        assert_eq!(initials("  "), "");
        assert_eq!(initials("Ann"), "A");
    }
}
