//! Ribbon-style widgets: icon buttons, large buttons, split buttons, colour palettes, and the
//! message box / toast overlays.

use egui::{Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::SheetApp;
pub use crate::code_editor::{Lang, code_editor};
use crate::i18n;
use crate::icons::{self, Icon};
pub use crate::ribbon_layout::{BIG_H, BIG_ICON, BIG_ICON_Y, BIG_LABEL_Y, CONTENT_H, LABEL_PITCH, ROW_GAP, SMALL_H, SMALL_ICON, SMALL_W};
use crate::theme::{self, Cat, Tokens};

/// Translates a label or tooltip for the language of the frame being drawn (English if untranslated).
/// Ribbon chrome all flows through these widgets, so translating here localises it in one place.
fn tr<'a>(ui: &Ui, text: &'a str) -> &'a str {
    i18n::current(ui.ctx()).tr(text)
}

/// [`icons::paint`], in one colour on the teal band (see [`Tokens::flat_icons`]).
pub(crate) fn paint_icon(ui: &Ui, rect: Rect, icon: Icon, ink: Color32) {
    let t = Tokens::of(ui);
    if t.flat_icons {
        krub_icons::tabler_colour::with_colour(ui.ctx(), false, || icons::paint_flat(ui.painter(), rect, icon, ink, t.band));
    } else {
        mono_when_disabled(ui, || icons::paint(ui.painter(), rect, icon, ink));
    }
}

/// Runs `draw` with the accent colours (style A) off when `ui` is disabled: a disabled button
/// fades its whole `Ui`, so a coloured icon would stay coloured, only paler. Disabled stays grey.
pub(crate) fn mono_when_disabled<R>(ui: &Ui, draw: impl FnOnce() -> R) -> R {
    if ui.is_enabled() { draw() } else { krub_icons::tabler_colour::with_colour(ui.ctx(), false, draw) }
}

/// Fills a button's background; a selected one also gets the gold outline.
fn fill_button(painter: &egui::Painter, rect: Rect, radius: f32, fill: Color32, selected: bool, t: &Tokens) {
    painter.rect_filled(rect, radius, fill);
    if selected {
        painter.rect_stroke(rect, radius, Stroke::new(1.0, t.selected_border), StrokeKind::Inside);
    }
}

/// Keyboard shortcuts shown after a ribbon tooltip's command name: Excel for Mac's on macOS,
/// Excel for Windows' elsewhere (each one GridCraft binds). Only the name is translated.
const TOOLTIP_SHORTCUTS: &[(&str, &str, &str)] = &[
    ("Save", "⌘S", "Ctrl+S"),
    ("Undo", "⌘Z", "Ctrl+Z"),
    ("Redo", "⌘Y", "Ctrl+Y"),
    ("Paste", "⌘V", "Ctrl+V"),
    ("Cut", "⌘X", "Ctrl+X"),
    ("Copy", "⌘C", "Ctrl+C"),
    ("Bold", "⌘B", "Ctrl+B"),
    ("Italic", "⌘I", "Ctrl+I"),
    ("Underline", "⌘U", "Ctrl+U"),
    ("AutoSum", "⌘⇧T", "Alt+="),
    ("Table", "⌘T", "Ctrl+T"),
    ("Insert Link", "⌘K", "Ctrl+K"),
    ("Filter", "⌘⇧F", "Ctrl+Shift+L"),
    ("Flash Fill", "⌘E", "Ctrl+E"),
    // The Control key, written the way each platform names it. macOS's ⌃ is supplied by its
    // system fonts; elsewhere the Windows spelling avoids a glyph no bundled face has.
    ("Show Formulas", "⌃`", "Ctrl+`"),
];

/// The shortcut a ribbon tooltip shows after `tip`, for this platform (`mac`).
pub fn tooltip_shortcut(tip: &str, mac: bool) -> Option<&'static str> {
    TOOLTIP_SHORTCUTS.iter().find(|(name, _, _)| *name == tip).map(|(_, m, other)| if mac { *m } else { *other })
}

/// A ribbon tooltip: the translated command name, then its shortcut for this platform, as Excel
/// shows them ("Bold (Ctrl+B)" on Windows, "Bold (⌘B)" on macOS).
fn tip_text(ui: &Ui, tip: &str) -> String {
    // A name shared with a two-line ribbon label (Czech "Automatický\nsoučet") reads as one line.
    let name = tr(ui, tip).replace('\n', " ");
    let text = match tooltip_shortcut(tip, ui.ctx().os() == egui::os::OperatingSystem::Mac) {
        Some(keys) => format!("{name} ({keys})"),
        None => name,
    };
    // A tooltip must not paint a tofu box on a host whose faces lack one of its symbols.
    if text.chars().any(|c| theme::symbol_fallback(c).is_some()) { theme::available_text(ui, &text) } else { text }
}

/// A flat square icon button with hover highlight and tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, color: Color32, tip: &str, size: egui::Vec2) -> Response {
    icon_button_sized(ui, icon, color, tip, size, 16.0)
}

/// Ribbon-only square control; title-bar and gallery icons retain their own sizes.
/// A menu item with a small icon before its name (the Paste menu). The icon follows the text colour.
pub fn icon_menu_item(ui: &mut Ui, icon: Icon, label: &str, min_width: f32) -> Response {
    let atom = egui::IdSalt::new(("menu icon", label));
    let result =
        egui::Button::new((egui::Atom::custom(atom, vec2(20.0, 18.0)), label)).frame_when_inactive(false).min_size(vec2(min_width, 22.0)).atom_ui(ui);
    if let Some(rect) = result.rect(atom) {
        let t = Tokens::of(ui);
        paint_icon(ui, rect.shrink(1.0), icon, t.text);
    }
    result.response
}

/// [`icon_menu_item`] with a picture from the shared set, by name (Page Layout › Margins).
pub fn named_icon_menu_item(ui: &mut Ui, pic: &str, label: &str, min_width: f32) -> Response {
    let atom = egui::IdSalt::new(("menu picture", pic));
    let result =
        egui::Button::new((egui::Atom::custom(atom, vec2(20.0, 18.0)), label)).frame_when_inactive(false).min_size(vec2(min_width, 22.0)).atom_ui(ui);
    if let Some(rect) = result.rect(atom) {
        let t = Tokens::of(ui);
        let r = rect.shrink(1.0);
        if !krub_icons::paint_named(ui.painter(), r, pic, t.text, false, false) {
            krub_icons::line::paint(ui.painter(), r, pic, t.text, false);
        }
    }
    result.response
}

pub fn ribbon_icon_button(ui: &mut Ui, icon: Icon, color: Color32, tip: &str) -> Response {
    icon_button_sized(ui, icon, color, tip, vec2(SMALL_W, SMALL_H), SMALL_ICON)
}

fn icon_button_sized(ui: &mut Ui, icon: Icon, color: Color32, tip: &str, size: egui::Vec2, icon_side: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = Tokens::of(ui);
    if small_surface(ui, rect, &resp, false, &t) {
        // The ribbon surface also draws the pressed edge.
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 4.0, t.pressed);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
    }
    paint_icon(ui, Rect::from_center_size(rect.center(), vec2(icon_side, icon_side)), icon, color);
    resp.on_hover_text(tip_text(ui, tip))
}

/// A button for a character the interface inserts (the Symbol gallery). When the current font set
/// has no glyph for it, the code-drawn icon with the same meaning is painted instead of a tofu
/// box. Only the button's appearance changes: clicking still inserts the exact requested character.
pub fn glyph_button(ui: &mut Ui, ch: char, tip: &str) -> Response {
    let font = theme::ui_font(13.0);
    let has_glyph = ui.ctx().fonts_mut(|f| f.has_glyph(&font, ch));
    if !has_glyph && let Some(icon) = icons::fallback_for_symbol(ch) {
        return icon_button(ui, icon, Tokens::of(ui).text, tip, vec2(24.0, 22.0));
    }
    // An unknown future character without a fallback icon still gets a readable label.
    let label = if has_glyph { ch.to_string() } else { format!("U+{:04X}", ch as u32) };
    ui.button(label).on_hover_text(tip_text(ui, tip))
}

/// A toggle-able small button (e.g. Bold) showing a checked state.
pub fn toggle_button(ui: &mut Ui, icon: Icon, on: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(SMALL_W, SMALL_H), Sense::click());
    let t = Tokens::of(ui);
    if small_surface(ui, rect, &resp, on, &t) {
        // The ribbon surface also draws the pressed edge.
    } else if on {
        fill_button(ui.painter(), rect, 4.0, t.selected, true, &t);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
    }
    paint_icon(ui, Rect::from_center_size(rect.center(), vec2(SMALL_ICON, SMALL_ICON)), icon, t.text);
    resp.on_hover_text(tip_text(ui, tip))
}

thread_local! {
    /// Set while an object's commands are drawn in the right-hand pane ([`in_pane`]).
    static PANE_MODE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Draw `add` (a former contextual tab's controls) in a side pane: large buttons become one-line
/// buttons with their names, separators become headings ([`pane_mode`]).
pub fn in_pane<R>(add: impl FnOnce() -> R) -> R {
    let was = PANE_MODE.with(|m| m.replace(true));
    let r = add();
    PANE_MODE.with(|m| m.set(was));
    r
}

/// A section title in a side pane (owner, 2026-12-06, as KhianKrub's panes): a short gold bar
/// before the bold title in the band's colour, across the pane's width, with room above.
pub fn pane_section_title(ui: &mut Ui, title: &str) {
    section_head(ui, title, None);
}

/// A side pane section that folds (owner, 2026-12-06): the heading of [`pane_section_title`] with a
/// chevron at the right; a click on it folds or opens `add`'s controls. Open at first.
pub fn pane_section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique(("pane_section_open", title));
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(true);
    if section_head(ui, title, Some(open)).is_some_and(|r| r.clicked()) {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    if open {
        add(ui);
    }
}

/// The heading: a hairline above, the gold bar, the bold title, and with `fold` a chevron (down
/// while open). Returns the heading's response when it folds.
fn section_head(ui: &mut Ui, title: &str, fold: Option<bool>) -> Option<Response> {
    let t = Tokens::get(ui.ctx());
    let text = tr(ui, title).to_string();
    // One full-width allocation (the gap above is inside it), so it works the same in a vertical
    // and a wrapped row and never pushes the pane wider.
    let width = ui.available_width().max(1.0);
    let sense = if fold.is_some() { Sense::click() } else { Sense::hover() };
    let (full, resp) = ui.allocate_exact_size(vec2(width, 34.0), sense);
    // A hairline between sections (Numbers' and LibreOffice's inspectors).
    ui.painter().hline(full.x_range(), full.top() + 4.5, Stroke::new(1.0, t.separator.gamma_multiply(0.6)));
    let rect = Rect::from_min_max(pos2(full.left(), full.bottom() - 22.0), full.max);
    let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - 8.0), vec2(3.0, 16.0));
    ui.painter().rect_filled(bar, 1.0, Color32::from_rgb(0xF2, 0xB7, 0x05));
    let ink = if ui.visuals().dark_mode { ui.visuals().strong_text_color() } else { t.band };
    ui.painter().text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, text.clone(), theme::ui_bold(13.0), ink);
    let open = fold?;
    let chevron = Rect::from_center_size(pos2(rect.right() - 8.0, rect.center().y), vec2(10.0, 10.0));
    paint_icon(ui, chevron, if open { Icon::Chevron } else { Icon::Right }, t.text_dim);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &text));
    Some(resp)
}

/// The gap between a side pane's buttons.
pub const PANE_GAP: f32 = 6.0;

/// The size a side pane button's name is drawn at to fit `room`: 11.5 pt, shrunk down to 9.5 pt.
pub fn pane_name_size(ui: &Ui, label: &str, room: f32) -> f32 {
    let wide = ui.painter().layout_no_wrap(label.to_string(), theme::ui_font(11.5), Color32::WHITE).size().x;
    if wide > room && wide > 0.0 { (11.5 * room / wide).max(9.5) } else { 11.5 }
}

/// Whether `label` fits a side pane button `width` wide at 10.5 pt or more (two to a row).
pub fn pane_name_fits(ui: &Ui, label: &str, width: f32) -> bool {
    let room = width - SMALL_W - 6.0;
    let wide = ui.painter().layout_no_wrap(label.to_string(), theme::ui_font(11.5), Color32::WHITE).size().x;
    wide * 10.5 / 11.5 <= room
}

/// A side pane button exactly `width` wide (KhianKrub's): the ribbon's face, a picture that `draw`
/// paints in the square at the left (none when `label` is centred alone), then the name, shrunk to
/// fit and cut short only below 9.5 pt. Gold while `selected`.
pub fn pane_face_button(ui: &mut Ui, width: f32, label: &str, selected: bool, draw: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    pane_face_button_sized(ui, width, label, selected, None, draw)
}

/// The room a [`pane_face_button`] `width` wide leaves its name.
pub fn pane_button_room(width: f32) -> f32 {
    (width.max(SMALL_W) - SMALL_W - 6.0).max(1.0)
}

/// [`pane_face_button`] with its name at `size` points (one size for a whole grid), else fitted.
pub fn pane_face_button_sized(
    ui: &mut Ui,
    width: f32,
    label: &str,
    selected: bool,
    size: Option<f32>,
    draw: impl FnOnce(&Ui, Rect, Color32),
) -> Response {
    let t = Tokens::get(ui.ctx());
    let enabled = ui.is_enabled();
    let ink = if enabled { t.text } else { t.text_disabled };
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(SMALL_W), SMALL_H), Sense::click());
    let pressed = resp.is_pointer_button_down_on();
    let fill = if pressed {
        t.pressed
    } else if selected {
        t.selected
    } else if resp.hovered() && enabled {
        t.hover
    } else {
        t.ribbon
    };
    let border = if selected || pressed { t.selected_border } else { t.separator.gamma_multiply(0.72) };
    crate::ribbon_layout::control_surface(ui.painter(), r, fill, border, t.text, selected || pressed);
    draw(ui, Rect::from_center_size(pos2(r.left() + SMALL_W / 2.0, r.center().y), vec2(SMALL_ICON, SMALL_ICON)), ink);
    if !label.is_empty() {
        let room = pane_button_room(r.width());
        let size = size.unwrap_or_else(|| pane_name_size(ui, label, room));
        let job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width(room),
            ..egui::text::LayoutJob::simple_singleline(label.to_string(), theme::ui_font(size), ink)
        };
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(r.left() + SMALL_W, r.center().y - galley.size().y / 2.0), galley, ink);
    }
    let name = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    resp
}

/// The room a [`pane_tile`] `width` wide leaves its name.
pub fn pane_tile_room(width: f32) -> f32 {
    (width.max(SMALL_W) - 8.0).max(1.0)
}

/// A side pane tile exactly `width` wide (KhianKrub's pane tiles): the ribbon's face, a picture that
/// `draw` paints at the top, the name under it (shrunk to fit), and a small chevron when it opens a
/// menu.
pub fn pane_tile(ui: &mut Ui, width: f32, label: &str, dropdown: bool, size: Option<f32>, draw: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    let t = Tokens::get(ui.ctx());
    let enabled = ui.is_enabled();
    let ink = if enabled { t.text } else { t.text_disabled };
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(SMALL_W), 52.0), Sense::click());
    let pressed = resp.is_pointer_button_down_on() || (dropdown && egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)));
    let fill = if pressed {
        t.pressed
    } else if resp.hovered() && enabled {
        t.hover
    } else {
        t.ribbon
    };
    let border = if pressed { t.selected_border } else { t.separator.gamma_multiply(0.72) };
    crate::ribbon_layout::control_surface(ui.painter(), r, fill, border, t.text, pressed);
    draw(ui, Rect::from_center_size(pos2(r.center().x, r.top() + 17.0), vec2(22.0, 22.0)), ink);
    let room = pane_tile_room(r.width());
    let size = size.unwrap_or_else(|| pane_name_size(ui, label, room));
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(room),
        ..egui::text::LayoutJob::simple_singleline(label.to_string(), theme::ui_font(size), ink)
    };
    let galley = ui.painter().layout_job(job);
    let gs = galley.size();
    ui.painter().galley(pos2(r.center().x - gs.x / 2.0, r.top() + 31.0), galley, ink);
    if dropdown {
        // In the top right corner, so the name has the tile's whole width.
        paint_icon(ui, Rect::from_center_size(pos2(r.right() - 9.0, r.top() + 9.0), vec2(8.0, 8.0)), Icon::Chevron, t.text_dim);
    }
    let name = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    resp
}

/// [`pane_face_button`] with an icon from the set.
pub fn pane_icon_button(ui: &mut Ui, icon: Icon, label: &str, width: f32, selected: bool) -> Response {
    pane_face_button(ui, width, label, selected, |ui, r, ink| paint_icon(ui, r, icon, ink))
}

/// Whether controls are being drawn in a side pane.
pub fn pane_mode() -> bool {
    PANE_MODE.with(std::cell::Cell::get)
}

/// A side pane's button: the icon, then the name on one line, and a chevron when it opens a menu
/// (KhianKrub's and PhutKrub's pane buttons).
fn pane_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str, dropdown: bool) -> Response {
    let t = Tokens::of(ui);
    let name = tr(ui, label).replace('\n', " ");
    let galley = ui.painter().layout_no_wrap(name.clone(), theme::ui_font(11.5), t.text);
    let arrow = if dropdown { 12.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(SMALL_W + galley.size().x + 8.0 + arrow, SMALL_H), Sense::click());
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 4.0, t.pressed);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
    }
    paint_icon(ui, Rect::from_center_size(pos2(rect.left() + SMALL_W / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON)), icon, t.text);
    ui.painter().galley(pos2(rect.left() + SMALL_W, rect.center().y - galley.size().y / 2.0), galley, t.text);
    if dropdown {
        paint_icon(ui, Rect::from_center_size(pos2(rect.right() - 7.0, rect.center().y), vec2(9.0, 9.0)), Icon::Chevron, t.text_dim);
    }
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    resp.on_hover_text(tip_text(ui, tip))
}

/// Large ribbon button: [`BIG_ICON`] icon over a one- or two-line label, as tall as two rows. In
/// a side pane ([`in_pane`]) it is a one-line button with its name.
pub fn big_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str, dropdown: bool) -> Response {
    if pane_mode() {
        return pane_button(ui, icon, label, tip, dropdown);
    }
    if crate::ribbon_layout::in_ribbon(ui) {
        // The one-line ribbon (owner, 2026-12-06): icon only, the name is the tooltip.
        let name = tr(ui, label).replace('\n', " ");
        return small_button(ui, icon, &name, tip, dropdown);
    }
    let t = Tokens::of(ui);
    let label = tr(ui, label);
    let (lines, w) = big_label(ui, label, dropdown);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, BIG_H), Sense::click());
    if small_surface(ui, rect, &resp, false, &t) {
        // The ribbon surface also draws the pressed edge.
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 5.0, t.pressed);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, t.hover);
    }
    paint_icon(ui, Rect::from_center_size(pos2(rect.center().x, rect.top() + BIG_ICON_Y), vec2(BIG_ICON, BIG_ICON)), icon, t.text);
    paint_big_label(ui, rect, &lines, dropdown);
    let name = label.replace('\n', " ");
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    resp.on_hover_text(tip_text(ui, tip))
}

/// Width of the dropdown target at the right end of a large split button's label row. It is
/// reserved beside the label, so no visible text opens the menu (the KrubOffice split button,
/// shared with KhianKrub and PhutKrub).
pub const SPLIT_ARROW_W: f32 = 18.0;

/// Large split button (Formulas › AutoSum, Home › Paste): the icon and the label text run the
/// default action; only the chevron strip at the end of the label row opens the menu. Returns the
/// (main, arrow) responses; their accessible names are the label and "<label> options".
pub fn big_split_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str) -> (Response, Response) {
    if crate::ribbon_layout::in_ribbon(ui) {
        return small_split_button(ui, icon, label, tip);
    }
    let t = Tokens::of(ui);
    let label = tr(ui, label);
    let (lines, _) = big_label(ui, label, false);
    let text_w = lines.iter().map(|l| l.size().x).fold(0.0, f32::max);
    let w = (text_w + 12.0 + SPLIT_ARROW_W).max(crate::ribbon_layout::BIG_MIN_W);
    let (rect, main) = ui.allocate_exact_size(vec2(w, BIG_H), Sense::click());
    let arrow_rect = Rect::from_min_max(pos2(rect.right() - SPLIT_ARROW_W, rect.top() + BIG_LABEL_Y - 2.0), rect.max);
    let label_rect = Rect::from_min_max(rect.min, pos2(arrow_rect.left(), rect.bottom()));
    // Added after the main part, so it wins the pointer inside its strip.
    let arrow = ui.interact(arrow_rect, main.id.with("big-split-arrow"), Sense::click());
    let hovered = (main.hovered() || arrow.hovered()) && ui.is_enabled();
    let pressed = main.is_pointer_button_down_on() || arrow.is_pointer_button_down_on();
    if !surface(ui, rect, hovered, pressed, false, &t) {
        if main.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, 5.0, t.pressed);
        } else if hovered {
            ui.painter().rect_filled(rect, 5.0, t.hover);
        }
    }
    // The strip lights on its own, so it reads as a separate target.
    if arrow.is_pointer_button_down_on() {
        ui.painter().rect_filled(arrow_rect, 4.0, t.pressed);
    } else if arrow.hovered() && ui.is_enabled() {
        ui.painter().rect_filled(arrow_rect, 4.0, t.hover);
    }
    paint_icon(ui, Rect::from_center_size(pos2(rect.center().x, rect.top() + BIG_ICON_Y), vec2(BIG_ICON, BIG_ICON)), icon, t.text);
    paint_big_label(ui, label_rect, &lines, false);
    let last_y = rect.top() + BIG_LABEL_Y + lines.len().saturating_sub(1) as f32 * LABEL_PITCH;
    let line_h = lines.last().map_or(12.0, |l| l.size().y);
    paint_icon(
        ui,
        Rect::from_center_size(pos2(arrow_rect.center().x, last_y + line_h / 2.0 + 1.0), vec2(BIG_ARROW, BIG_ARROW)),
        Icon::Chevron,
        t.text_dim,
    );
    let name = label.replace('\n', " ");
    let enabled = ui.is_enabled();
    main.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{name} options")));
    let tip = tip_text(ui, tip);
    (main.on_hover_text(tip.clone()), arrow.on_hover_text(tip))
}

/// Size of the dropdown arrow beside a big button's last label line.
const BIG_ARROW: f32 = 10.0;

/// A big button's label lines, laid out, and the width the button needs for them.
fn big_label(ui: &Ui, label: &str, dropdown: bool) -> (Vec<std::sync::Arc<egui::Galley>>, f32) {
    let t = Tokens::of(ui);
    let font = theme::ui_font(11.5);
    let lines: Vec<_> = label.split('\n').map(|line| ui.painter().layout_no_wrap(line.to_string(), font.clone(), t.text)).collect();
    let arrow_space = if dropdown { 4.0 + BIG_ARROW } else { 0.0 };
    let text_w = lines.iter().enumerate().map(|(i, line)| line.size().x + if i + 1 == lines.len() { arrow_space } else { 0.0 }).fold(0.0, f32::max);
    (lines, (text_w + 12.0).max(crate::ribbon_layout::BIG_MIN_W))
}

/// Paints a big button's label lines in `rect`, with the dropdown arrow beside the last one.
fn paint_big_label(ui: &Ui, rect: Rect, lines: &[std::sync::Arc<egui::Galley>], dropdown: bool) {
    let t = Tokens::of(ui);
    let arrow_space = if dropdown { 4.0 + BIG_ARROW } else { 0.0 };
    for (i, line) in lines.iter().enumerate() {
        let has_arrow = dropdown && i + 1 == lines.len();
        let line_w = line.size().x + if has_arrow { arrow_space } else { 0.0 };
        let left = rect.center().x - line_w / 2.0;
        let y = rect.top() + BIG_LABEL_Y + i as f32 * LABEL_PITCH;
        ui.painter().galley(pos2(left, y), line.clone(), t.text);
        if has_arrow {
            paint_icon(
                ui,
                Rect::from_center_size(pos2(left + line_w - BIG_ARROW / 2.0, y + line.size().y / 2.0 + 1.0), vec2(BIG_ARROW, BIG_ARROW)),
                Icon::Chevron,
                t.text_dim,
            );
        }
    }
}

fn small_surface(ui: &Ui, rect: Rect, response: &Response, selected: bool, t: &Tokens) -> bool {
    surface(ui, rect, response.hovered() && ui.is_enabled(), response.is_pointer_button_down_on(), selected, t)
}

/// The face every ribbon button sits on (KhianKrub's button style): a light card with a fine outline,
/// gold when it is on or pressed. `false` outside the ribbon, where the caller paints its own.
fn surface(ui: &Ui, rect: Rect, hovered: bool, pressed: bool, selected: bool, t: &Tokens) -> bool {
    if !crate::ribbon_layout::in_ribbon(ui) {
        return false;
    }
    let fill = if pressed {
        t.pressed
    } else if selected {
        t.selected
    } else if hovered {
        t.hover
    } else {
        t.ribbon
    };
    let border = if selected || pressed { t.selected_border } else { t.separator.gamma_multiply(0.72) };
    crate::ribbon_layout::control_surface(ui.painter(), rect, fill, border, t.text, selected || pressed);
    true
}

/// Small ribbon button: 20 px icon in the shared 26 × 24 logical grid.
pub fn small_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str, dropdown: bool) -> Response {
    small_button_accent(ui, icon, None, label, tip, dropdown)
}

/// Small ribbon button whose icon takes an accent colour (see [`icons::paint_accent`]); `None`
/// draws it like [`small_button`]. A labelled button reports its label to accessibility.
pub fn small_button_accent(ui: &mut Ui, icon: Icon, accent: Option<Color32>, label: &str, tip: &str, dropdown: bool) -> Response {
    let t = Tokens::of(ui);
    let font = theme::ui_font(12.5);
    let label = tr(ui, label);
    // In the ribbon small buttons are icon only (two-size ribbon, owner 2026-11-13); the label stays
    // their accessible name and the tooltip says what they do. Elsewhere (dialogs) it is drawn.
    let text = !crate::ribbon_layout::in_ribbon(ui) && !label.is_empty();
    let tw = if text { ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x + 6.0 } else { 0.0 };
    let w = SMALL_W + tw + if dropdown { 12.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, SMALL_H), Sense::click());
    if small_surface(ui, rect, &resp, false, &t) {
        // The ribbon surface also draws the pressed edge.
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 4.0, t.pressed);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
    }
    let icon_rect = Rect::from_center_size(pos2(rect.left() + SMALL_W / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON));
    if accent.is_some() && !t.flat_icons {
        mono_when_disabled(ui, || icons::paint_accent(ui.painter(), icon_rect, icon, t.text, accent));
    } else {
        paint_icon(ui, icon_rect, icon, t.text);
    }
    if text {
        ui.painter().text(pos2(rect.left() + SMALL_W, rect.center().y), Align2::LEFT_CENTER, label, font, t.text);
    }
    if dropdown {
        paint_icon(ui, Rect::from_center_size(pos2(rect.right() - 7.0, rect.center().y + 1.0), vec2(10.0, 10.0)), Icon::Chevron, t.text_dim);
    }
    // The accessible name is the label, or the tooltip for an icon-only button.
    let name = if label.is_empty() { tr(ui, tip) } else { label };
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    resp.on_hover_text(tip_text(ui, tip))
}

/// Small labelled toggle button (Use Relative References): drawn pressed while `on`. Its
/// accessible role is a checkbox, selected while `on`.
pub fn small_toggle_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str, on: bool) -> Response {
    let t = Tokens::of(ui);
    let font = theme::ui_font(12.5);
    let label = tr(ui, label);
    let text = !crate::ribbon_layout::in_ribbon(ui);
    let tw = if text { ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x + 6.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(SMALL_W + tw, SMALL_H), Sense::click());
    if small_surface(ui, rect, &resp, on, &t) {
        // The ribbon surface also draws the pressed edge.
    } else if on {
        fill_button(ui.painter(), rect, 4.0, t.selected, true, &t);
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 4.0, t.pressed);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
    }
    let color = if ui.is_enabled() { t.text } else { t.text_disabled };
    paint_icon(ui, Rect::from_center_size(pos2(rect.left() + SMALL_W / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON)), icon, color);
    if text {
        ui.painter().text(pos2(rect.left() + SMALL_W, rect.center().y), Align2::LEFT_CENTER, label, font, color);
    }
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, on, label));
    resp.on_hover_text(tip_text(ui, tip))
}

/// A split button: main part runs the default action, the arrow opens a menu.
/// Returns (main clicked, arrow response).
pub fn split_button(ui: &mut Ui, icon: Icon, accent: Option<Color32>, tip: &str) -> (bool, Response) {
    let t = Tokens::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(SMALL_W + 13.0, SMALL_H), Sense::hover());
    let main = Rect::from_min_size(rect.min, vec2(SMALL_W, SMALL_H));
    let arrow = Rect::from_min_max(pos2(main.right(), rect.top()), rect.max);
    let m = ui.interact(main, ui.scope_id().with((tip, "main")), Sense::click());
    let a = ui.interact(arrow, ui.scope_id().with((tip, "arrow")), Sense::click());
    let hovered = (m.hovered() || a.hovered()) && ui.is_enabled();
    let pressed = m.is_pointer_button_down_on() || a.is_pointer_button_down_on();
    if surface(ui, rect, hovered, pressed, false, &t) {
        ui.painter().line_segment([pos2(main.right(), rect.top() + 3.0), pos2(main.right(), rect.bottom() - 3.0)], Stroke::new(1.0, t.separator));
    } else if m.hovered() || a.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
        ui.painter().line_segment([pos2(main.right(), rect.top() + 3.0), pos2(main.right(), rect.bottom() - 3.0)], Stroke::new(1.0, t.separator));
    }
    paint_icon(ui, Rect::from_center_size(main.center(), vec2(SMALL_ICON, SMALL_ICON)), icon, t.text);
    if let Some(c) = accent {
        ui.painter().rect_filled(Rect::from_min_size(pos2(main.left() + 4.0, main.bottom() - 5.0), vec2(SMALL_W - 8.0, 3.0)), 0.0, c);
    }
    paint_icon(ui, Rect::from_center_size(arrow.center(), vec2(10.0, 10.0)), Icon::Chevron, t.text_dim);
    (m.on_hover_text(tip_text(ui, tip)).clicked(), a)
}

/// A small ribbon split button with a label (Error Checking): the icon and label run the default
/// action, the arrow at the right opens a menu. Returns (main response, arrow response).
pub fn small_split_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str) -> (Response, Response) {
    let t = Tokens::of(ui);
    let font = theme::ui_font(12.5);
    let label = tr(ui, label);
    let text = !crate::ribbon_layout::in_ribbon(ui);
    let tw = if text { ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x + 6.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(SMALL_W + tw + 14.0, SMALL_H), Sense::hover());
    let main = Rect::from_min_size(rect.min, vec2(SMALL_W + tw, rect.height()));
    let arrow = Rect::from_min_max(pos2(main.right(), rect.top()), rect.max);
    let m = ui.interact(main, ui.scope_id().with((tip, "main")), Sense::click());
    let a = ui.interact(arrow, ui.scope_id().with((tip, "arrow")), Sense::click());
    let name = label.replace('\n', " ");
    let enabled = ui.is_enabled();
    m.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{name} options")));
    let hovered = (m.hovered() || a.hovered()) && ui.is_enabled();
    let pressed = m.is_pointer_button_down_on() || a.is_pointer_button_down_on();
    if surface(ui, rect, hovered, pressed, false, &t) {
        ui.painter().line_segment([pos2(main.right(), rect.top() + 3.0), pos2(main.right(), rect.bottom() - 3.0)], Stroke::new(1.0, t.separator));
    } else if m.hovered() || a.hovered() {
        ui.painter().rect_filled(rect, 4.0, t.hover);
        for (part, r) in [(&m, main), (&a, arrow)] {
            if part.is_pointer_button_down_on() {
                ui.painter().rect_filled(r, 4.0, t.pressed);
            }
        }
        ui.painter().line_segment([pos2(main.right(), rect.top() + 3.0), pos2(main.right(), rect.bottom() - 3.0)], Stroke::new(1.0, t.separator));
    }
    paint_icon(ui, Rect::from_center_size(pos2(rect.left() + SMALL_W / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON)), icon, t.text);
    if text {
        ui.painter().text(pos2(rect.left() + SMALL_W, rect.center().y), Align2::LEFT_CENTER, label, font, t.text);
    }
    paint_icon(ui, Rect::from_center_size(pos2(arrow.center().x, rect.center().y + 1.0), vec2(10.0, 10.0)), Icon::Chevron, t.text_dim);
    let tip = tip_text(ui, tip);
    (m.on_hover_text(tip.clone()), a.on_hover_text(tip))
}

/// A one-line text field for a value stored in the workbook, which callers reload every frame. The text being typed is
/// kept in egui memory until the field loses focus, then returned to commit (`None` when Escape cancels the edit).
pub fn committed_text(ui: &mut Ui, id: egui::Id, current: &str, width: Option<f32>) -> Option<String> {
    committed_text_labelled(ui, id, current, width, None)
}

/// [`committed_text`] named for assistive technology by the label `label` (its response id).
pub fn committed_text_labelled(ui: &mut Ui, id: egui::Id, current: &str, width: Option<f32>, label: Option<egui::Id>) -> Option<String> {
    let width = width.unwrap_or(ui.spacing().text_edit_width);
    let draft = id.with("draft");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(draft)).unwrap_or_else(|| current.to_string());
    let r = ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(width));
    let r = match label {
        Some(label) => r.labelled_by(label),
        None => r,
    };
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(draft));
        return (!ui.input(|i| i.key_pressed(egui::Key::Escape))).then_some(text);
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(draft, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(draft));
    }
    None
}

/// How many custom colours the palette's Recent Colors row remembers.
pub const RECENT_COLORS: usize = 10;

/// `#RRGGBB` for a colour.
pub fn hex_of(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// A colour typed as `#RRGGBB`, `RRGGBB`, `#RGB` or `RGB` (any case, spaces around it ignored).
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let t = text.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    let digits: Vec<u32> = t.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
    let byte = |hi: u32, lo: u32| u8::try_from(hi * 16 + lo).ok();
    match digits[..] {
        [r, g, b] => Some([byte(r, r)?, byte(g, g)?, byte(b, b)?]),
        [r1, r2, g1, g2, b1, b2] => Some([byte(r1, r2)?, byte(g1, g2)?, byte(b1, b2)?]),
        _ => None,
    }
}

/// Puts `hex` first in the recent colours, once, keeping at most [`RECENT_COLORS`].
pub fn remember_color(recent: &mut Vec<String>, hex: &str) {
    let hex = hex.to_ascii_uppercase();
    recent.retain(|h| *h != hex);
    recent.insert(0, hex);
    recent.truncate(RECENT_COLORS);
}

/// Returns the stable id for the recent-colors cache.
fn recent_colors_id() -> egui::Id {
    egui::Id::unique("gridcraft.recent_colors")
}

/// The More Colors… picker's state while it is open in a palette.
#[derive(Clone)]
struct MoreColors {
    hsva: egui::ecolor::Hsva,
    hex: String,
}

impl MoreColors {
    fn new(rgb: [u8; 3]) -> Self {
        Self { hsva: egui::ecolor::Hsva::from_srgb(rgb), hex: hex_of(rgb) }
    }
}

/// Our colour palette (theme row + tints + standard colours, then Recent Colors and More Colors…),
/// returns a picked hex colour, `Some("none")` for No Fill/Automatic. Arrow keys move a highlight
/// through the swatches and Enter applies; the key events are stripped so the grid behind the popup
/// does not also react (not while More Colors… is open, whose boxes take the keys).
pub fn color_palette(ui: &mut Ui, theme_colors: &[u32; 12], none_label: &str) -> Option<String> {
    palette(ui, theme_colors, none_label, true)
}

/// [`color_palette`] without More Colors…, for a menu that closes on any click inside it (a sub-menu
/// of a context menu), where the picker would vanish as soon as it is used. Recent Colors stays.
pub fn color_palette_fixed(ui: &mut Ui, theme_colors: &[u32; 12], none_label: &str) -> Option<String> {
    palette(ui, theme_colors, none_label, false)
}

/// Shared body of [`color_palette`] and [`color_palette_fixed`]: a 7×10 palette (six tinted theme rows
/// above ten standard colours), then Recent Colors; the separator and More Colors… button appear only
/// when `more_colors` is true; an existing picker state renders while open. Arrow keys move a highlight
/// through all 70 swatches (rows clamp, columns
/// wrap), Enter picks it, and those key events are stripped so the grid behind does not react; while More
/// Colors… is open its HSVA/hex widgets take the keys instead. The None label returns `Some("none")`;
/// otherwise the result is the picked hex or `None`. Highlight, picker state and recent colours live in
/// egui temp storage, and More Colors… OK falls back to the picker colour for an invalid typed hex and
/// records the result as the newest recent colour (capped at `RECENT_COLORS`).
fn palette(ui: &mut Ui, theme_colors: &[u32; 12], none_label: &str, more_colors: bool) -> Option<String> {
    let t = Tokens::of(ui);
    let mut picked = None;
    const ROWS: usize = 7; // 6 tint rows + 1 standard row
    const COLS: usize = 10;
    let pal_id = ui.scope_id().with("__color_palette");
    let mut cur: Option<(usize, usize)> = ui.data_mut(|d| d.get_temp(pal_id)).unwrap_or(None);
    let more_id = pal_id.with("more");
    let mut more: Option<MoreColors> = ui.data_mut(|d| d.get_temp(more_id)).unwrap_or(None);
    let (mut dl, mut dr, mut du, mut dd, mut ent) = (false, false, false, false, false);
    if more.is_none() {
        ui.input(|i| {
            dl = i.key_pressed(egui::Key::ArrowLeft);
            dr = i.key_pressed(egui::Key::ArrowRight);
            du = i.key_pressed(egui::Key::ArrowUp);
            dd = i.key_pressed(egui::Key::ArrowDown);
            ent = i.key_pressed(egui::Key::Enter);
        });
    }
    if dl || dr || du || dd {
        cur = match cur {
            None => Some((
                0,
                if dr {
                    1
                } else if dl {
                    COLS - 1
                } else {
                    0
                },
            )),
            Some((r, c)) => {
                let r2 = if du {
                    r.saturating_sub(1)
                } else if dd {
                    (r + 1).min(ROWS - 1)
                } else {
                    r
                };
                let c2 = if dl {
                    (c + COLS - 1) % COLS
                } else if dr {
                    (c + 1) % COLS
                } else {
                    c
                };
                Some((r2, c2))
            }
        };
    }
    if dl || dr || du || dd || ent {
        ui.ctx().input_mut(|i| {
            i.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::Enter,
                        pressed: true,
                        ..
                    }
                )
            });
        });
    }
    let theme_hex = |base: u32, tint: f64| -> String {
        let rgb = [(base >> 16) as u8, (base >> 8) as u8, base as u8];
        let c = gridcraft_engine::model::style::apply_tint(rgb, tint);
        let (r0, r1, r2) = (c[0], c[1], c[2]);
        format!("#{r0:02X}{r1:02X}{r2:02X}")
    };
    let std_hex = ["#C00000", "#FF0000", "#FFC000", "#FFFF00", "#92D050", "#00B050", "#00B0F0", "#0070C0", "#002060", "#7030A0"];
    if ent && let Some((r, c)) = cur {
        picked = Some(if r < ROWS - 1 {
            let base = theme_colors.get(c).copied().unwrap_or(0);
            theme_hex(base, [0.0f64, 0.8, 0.6, 0.4, -0.25, -0.5][r])
        } else {
            std_hex[c].to_string()
        });
        ui.data_mut(|d| d.remove_temp::<Option<(usize, usize)>>(pal_id));
    }
    if ui.button(none_label).clicked() {
        picked = Some("none".to_string());
    }
    ui.label(egui::RichText::new("Theme Colors").small());
    let order = [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    let tints = [0.0f64, 0.8, 0.6, 0.4, -0.25, -0.5];
    // Columns as wide as egui's default (a menu), or narrower where the width is less (a side pane
    // of fixed width, which a 418-pixel grid would push wider).
    let col_w = ((ui.available_width() - 18.0) / 10.0).clamp(16.0, ui.spacing().interact_size.x.max(16.0));
    egui::Grid::new(ui.scope_id().with("theme_grid")).spacing(vec2(2.0, 2.0)).min_col_width(col_w).show(ui, |ui| {
        for (row, tint) in tints.iter().enumerate() {
            for (col, &i) in order.iter().enumerate() {
                let base = theme_colors.get(i).copied().unwrap_or(0);
                let rgb = [(base >> 16) as u8, (base >> 8) as u8, base as u8];
                let c = gridcraft_engine::model::style::apply_tint(rgb, *tint);
                let col32 = Color32::from_rgb(c[0], c[1], c[2]);
                let (r, resp) = ui.allocate_exact_size(vec2(16.0, 14.0), Sense::click());
                ui.painter().rect_filled(r, 1.0, col32);
                ui.painter().rect_stroke(r, 1.0, Stroke::new(1.0, t.separator), StrokeKind::Inside);
                if resp.hovered() || cur == Some((row, col)) {
                    ui.painter().rect_stroke(r.expand(1.0), 1.0, Stroke::new(1.5, t.cat(Cat::Orange)), StrokeKind::Outside);
                }
                if resp.clicked() {
                    picked = Some(theme_hex(base, *tint));
                }
            }
            ui.end_row();
        }
    });
    ui.label(egui::RichText::new("Standard Colors").small());
    ui.horizontal(|ui| {
        // Lined up with the grid's columns above.
        ui.spacing_mut().item_spacing.x = col_w - 16.0 + 2.0;
        for (col, hex) in std_hex.iter().enumerate() {
            let c = gridcraft_engine::model::Color::from_hex(hex)
                .and_then(|c| c.resolve(&Default::default()))
                .map(theme::color32)
                .unwrap_or(Color32::BLACK);
            let (r, resp) = ui.allocate_exact_size(vec2(16.0, 14.0), Sense::click());
            ui.painter().rect_filled(r, 1.0, c);
            if resp.hovered() || cur == Some((ROWS - 1, col)) {
                ui.painter().rect_stroke(r.expand(1.0), 1.0, Stroke::new(1.5, t.cat(Cat::Orange)), StrokeKind::Outside);
            }
            if resp.clicked() {
                picked = Some(hex.to_string());
            }
        }
    });
    // Recent Colors: the custom colours picked below, newest first.
    let mut recent: Vec<String> = ui.ctx().data(|d| d.get_temp(recent_colors_id())).unwrap_or_default();
    if !recent.is_empty() {
        ui.label(egui::RichText::new("Recent Colors").small());
        ui.horizontal(|ui| {
            // Lined up with the grid's columns above.
            ui.spacing_mut().item_spacing.x = col_w - 16.0 + 2.0;
            for hex in &recent {
                let c = parse_hex(hex).map_or(Color32::BLACK, |c| Color32::from_rgb(c[0], c[1], c[2]));
                let (r, resp) = ui.allocate_exact_size(vec2(16.0, 14.0), Sense::click());
                ui.painter().rect_filled(r, 1.0, c);
                ui.painter().rect_stroke(r, 1.0, Stroke::new(1.0, Color32::from_gray(200)), StrokeKind::Inside);
                if resp.hovered() {
                    ui.painter().rect_stroke(r.expand(1.0), 1.0, Stroke::new(1.5, Color32::from_rgb(0xE8, 0x7D, 0x2B)), StrokeKind::Outside);
                }
                if resp.on_hover_text(hex).clicked() {
                    picked = Some(hex.clone());
                }
            }
        });
    }
    if more_colors {
        ui.separator();
    }
    if more_colors && ui.button("More Colors…").clicked() {
        let start = recent.first().and_then(|h| parse_hex(h)).unwrap_or([0x44, 0x72, 0xC4]);
        more = Some(MoreColors::new(start));
    }
    if let Some(m) = more.as_mut() {
        let mut done = false;
        // The saturation / value area with its hue bar and egui's red-green-blue boxes, then the hex
        // box with the new colour beside it.
        if egui::color_picker::color_picker_hsva_2d(ui, &mut m.hsva, egui::color_picker::Alpha::Opaque) {
            m.hex = hex_of(m.hsva.to_srgb());
        }
        ui.horizontal(|ui| {
            let label = ui.label("Hex");
            let r = ui.add(egui::TextEdit::singleline(&mut m.hex).desired_width(72.0).char_limit(7)).labelled_by(label.id);
            if r.changed()
                && let Some(c) = parse_hex(&m.hex)
            {
                m.hsva = egui::ecolor::Hsva::from_srgb(c);
            }
            let c = m.hsva.to_srgb();
            let (sw, _) = ui.allocate_exact_size(vec2(36.0, 18.0), Sense::hover());
            ui.painter().rect_filled(sw, 1.0, Color32::from_rgb(c[0], c[1], c[2]));
            ui.painter().rect_stroke(sw, 1.0, Stroke::new(1.0, Color32::from_gray(160)), StrokeKind::Inside);
            ui.label(egui::RichText::new("New").small());
        });
        ui.horizontal(|ui| {
            if ui.button("  OK  ").clicked() {
                // A hex still being typed that is not a colour falls back to the picker's.
                let c = parse_hex(&m.hex).unwrap_or_else(|| m.hsva.to_srgb());
                let hex = hex_of(c);
                remember_color(&mut recent, &hex);
                picked = Some(hex);
                done = true;
            }
            if ui.button("Cancel").clicked() {
                done = true;
            }
        });
        if done {
            more = None;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(recent_colors_id(), recent));
    ui.data_mut(|d| d.insert_temp(more_id, more));
    ui.data_mut(|d| d.insert_temp(pal_id, cur));
    picked
}

/// Draws the modal warning/error message; OK, Enter or Esc clears it and restores editor focus when an edit exists.
pub fn message_box(app: &mut SheetApp, ctx: &egui::Context) {
    let Some((title, msg)) = app.message.clone() else { return };
    let title = app.ui.language.tr(&title).to_owned();
    let msg = app.ui.language.tr_error(&msg);
    let mut close = false;
    egui::Modal::new(egui::Id::unique("message_box")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            let t = Tokens::of(ui);
            ui.painter().circle_filled(r.center(), 16.0, t.warning);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "!", theme::ui_bold(20.0), t.on_warning);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(title).strong());
                ui.add(egui::Label::new(msg).wrap());
            });
        });
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("  OK  ").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
    });
    if close {
        app.message = None;
        // Back to the entry the message was about (a validation alert, a formula error), so it can
        // be fixed from the keyboard without clicking the cell again.
        if let Some(ed) = &mut app.editor {
            ed.request_focus = true;
        }
    }
}

/// Shows a translated toast for 2.5 seconds and clears it after the deadline.
pub fn toast(app: &mut SheetApp, ctx: &egui::Context) {
    let Some((msg, at)) = app.toast.clone() else { return };
    if crate::now_ms() - at > 2500.0 {
        app.toast = None;
        return;
    }
    let msg = app.ui.language.tr_error(&msg);
    let Some(rect) = app.grid.rect else { return };
    egui::Area::new(egui::Id::unique("toast")).fixed_pos(pos2(rect.center().x - 160.0, rect.bottom() - 48.0)).order(egui::Order::Tooltip).show(
        ctx,
        |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(320.0);
                ui.label(msg);
            });
        },
    );
    ctx.request_repaint_after(std::time::Duration::from_millis(200));
}

/// The info bar under the ribbon (Excel's message-bar slot). Shows an open-time notice with an
/// optional action button and a dismiss ✕. Returns nothing; dismissing clears `app.notice`.
pub fn notice_bar(app: &mut SheetApp, ui: &mut Ui) {
    let Some(notice) = app.notice.clone() else { return };
    let t = Tokens::of(ui);
    let (bg, border) = match notice.kind {
        crate::NoticeKind::Warning => (t.notice_warn_bg, t.notice_warn_border),
        crate::NoticeKind::Info => (t.notice_info_bg, t.notice_info_border),
    };
    let mut dismiss = false;
    let mut action: Option<(String, String)> = None;
    egui::Panel::top("notice_bar").frame(egui::Frame::NONE.fill(bg).inner_margin(egui::Margin::symmetric(12, 0))).show(ui, |ui| {
        // Bottom border as a 1px strip spanning the bar.
        let bar = ui.max_rect();
        ui.painter().rect_stroke(bar, 0.0, Stroke::new(1.0, border), StrokeKind::Inside);
        ui.horizontal_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            paint_icon(
                ui,
                r,
                match notice.kind {
                    crate::NoticeKind::Warning => Icon::Lock,
                    crate::NoticeKind::Info => Icon::Note,
                },
                border,
            );
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&notice.text).font(theme::ui_font(12.5)).color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Close, t.text_dim, "Dismiss", vec2(20.0, 20.0)).clicked() {
                    dismiss = true;
                }
                if let Some((label, dialog)) = &notice.action
                    && ui.button(egui::RichText::new(label).font(theme::ui_font(12.5))).clicked()
                {
                    action = Some((label.clone(), dialog.clone()));
                }
            });
        });
    });
    if let Some((_, dialog)) = action {
        app.open_dialog(&dialog, serde_json::json!({}));
    }
    if dismiss {
        app.notice = None;
    }
}

#[cfg(test)]
mod color_tests {
    use super::*;

    #[test]
    fn hex_is_read_in_the_forms_people_type() {
        assert_eq!(parse_hex("#1A2b3C"), Some([0x1A, 0x2B, 0x3C]));
        assert_eq!(parse_hex(" 1a2b3c "), Some([0x1A, 0x2B, 0x3C]));
        assert_eq!(parse_hex("#f80"), Some([0xFF, 0x88, 0x00]));
        for bad in ["", "#", "#12", "#1234", "#12345", "#1234567", "#12345G", "##123456", "é12345"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
        assert_eq!(hex_of([0, 10, 255]), "#000AFF");
    }

    #[test]
    fn recent_colours_keep_the_newest_first_once_each_and_at_most_ten() {
        let mut r = Vec::new();
        for i in 0..12u8 {
            remember_color(&mut r, &hex_of([i, 0, 0]));
        }
        assert_eq!(r.len(), RECENT_COLORS);
        assert_eq!(r[0], "#0B0000");
        remember_color(&mut r, "#050000");
        remember_color(&mut r, "#0b0000");
        assert_eq!(&r[..2], ["#0B0000", "#050000"]);
        assert_eq!(r.iter().filter(|h| *h == "#050000").count(), 1);
        assert_eq!(r.len(), RECENT_COLORS);
    }
}

#[cfg(test)]
mod glyph_button_tests {
    use super::*;

    #[test]
    /// The `✓` gallery button paints vector paths instead of the missing character.
    fn a_symbol_with_no_bundled_glyph_paints_a_code_icon() {
        // ✓ has no bundled egui face. The gallery button must paint Icon::Check (vector paths),
        // not the missing character, without weakening the font or accessibility policy.
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let response = glyph_button(ui, '✓', "Insert check mark");
            assert!(response.rect.width() > 0.0);
        });
        out.textures_delta.clear();
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.contains('✓'))));
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Path(_))), "the code-drawn check must paint vector paths");
    }
}

#[cfg(test)]
mod tooltip_shortcut_tests {
    use super::tooltip_shortcut;

    #[test]
    /// Windows/Linux tooltips use Ctrl/Alt shortcuts and macOS uses Command glyphs; a command without a shortcut reports none.
    fn tooltips_show_each_platforms_own_shortcut() {
        // #1191: Windows and Linux show Excel for Windows' shortcuts, never the Mac ⌘ ones.
        assert_eq!(tooltip_shortcut("Bold", false), Some("Ctrl+B"));
        assert_eq!(tooltip_shortcut("AutoSum", false), Some("Alt+="));
        assert_eq!(tooltip_shortcut("Filter", false), Some("Ctrl+Shift+L"));
        assert_eq!(tooltip_shortcut("Bold", true), Some("⌘B"));
        assert_eq!(tooltip_shortcut("Filter", true), Some("⌘⇧F"));
        // Search commands has no shortcut of its own (Ctrl+Shift+Space selects all).
        assert_eq!(tooltip_shortcut("Search commands", false), None);
        for (name, mac, other) in super::TOOLTIP_SHORTCUTS {
            assert!(!other.contains(['⌘', '⇧', '⌥']), "{name}: {other}");
            assert!(mac.starts_with('⌘') || mac.starts_with('⌃'), "{name}: {mac}");
        }
    }

    #[test]
    fn ribbon_tip_text_obeys_runtime_os() {
        use egui::os::OperatingSystem;

        for (os, expected) in [(OperatingSystem::Windows, "Flash Fill (Ctrl+E)"), (OperatingSystem::Mac, "Flash Fill (⌘E)")] {
            let ctx = egui::Context::default();
            ctx.set_os(os);

            let mut actual = String::new();

            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                actual = super::tip_text(ui, "Flash Fill");
            });
            output.textures_delta.clear();

            assert_eq!(actual, expected, "{os:?}");
        }
    }
}
