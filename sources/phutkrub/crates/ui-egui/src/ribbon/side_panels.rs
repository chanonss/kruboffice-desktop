//! The side panes of the one-line ribbon (owner, 2026-12-06, as KhianKrub's and KhitKrub's): what
//! the Home tab no longer shows on its line, in KhianKrub's design language. Text is open from
//! the start; the panel's title menu switches between them. Every control runs the same command
//! as its ribbon button did.

use super::arrange::align_menu;
use super::galleries::{effects_menu, outline_menu, quick_styles, shapes_gallery, smartart_gallery};
use super::home::{font_box, layout_menu, new_slide_menu, section_menu, size_box};
use super::{
    Color32, Icon, Rect, Sense, SlideApp, Stroke, Tokens, Ui, Value, cref_param, enabled, fmt_state, json, pos2, run, scheme, vec2, widgets,
};
use crate::icons;
use crate::ribbon_layout::{SMALL_H, SMALL_ICON, SMALL_W};

/// Text: font, character formatting and colour; then the paragraph.
pub const TEXT_PANE: &str = "text";
/// Slides: new, duplicate, layout, sections, background and size.
pub const SLIDES_PANE: &str = "slides";
/// Drawing: shapes, their style, and arranging them.
pub const DRAWING_PANE: &str = "drawing";

/// Every side pane, in the order of the panel title's menu.
pub const SIDE_PANES: [&str; 3] = [TEXT_PANE, SLIDES_PANE, DRAWING_PANE];

/// A side pane's English title, `None` for any other pane.
pub fn pane_title(id: &str) -> Option<&'static str> {
    Some(match id {
        TEXT_PANE => "Text",
        SLIDES_PANE => "Slides",
        DRAWING_PANE => "Drawing",
        _ => return None,
    })
}

/// A side pane's icon, in the panel's title and its menu.
pub fn pane_icon(id: &str) -> Option<Icon> {
    Some(match id {
        TEXT_PANE => Icon::FontColor,
        SLIDES_PANE => Icon::Slide,
        DRAWING_PANE => Icon::Shapes,
        _ => return None,
    })
}

/// Draws side pane `id`'s body.
pub fn show_pane(app: &mut SlideApp, ui: &mut Ui, id: &str) {
    crate::widgets::in_pane(|| match id {
        TEXT_PANE => text_pane(app, ui),
        SLIDES_PANE => slides_pane(app, ui),
        DRAWING_PANE => drawing_pane(app, ui),
        _ => {}
    });
}

// ---------- The pieces, drawn as KhianKrub's panes draw them ----------

/// The gap between a side pane's buttons (KhianKrub's even grids).
const GAP: f32 = 6.0;
/// A page tile's height: the icon over the name.
const TILE_H: f32 = 48.0;

/// The face every pane control sits on: the ribbon's button face (KhianKrub's), gold while on or
/// pressed.
fn face(ui: &Ui, r: Rect, resp: &egui::Response, on: bool) {
    let t = Tokens::get(ui.ctx());
    let pressed = resp.is_pointer_button_down_on();
    let fill = if pressed {
        t.pressed
    } else if on {
        t.selected
    } else if resp.hovered() && ui.is_enabled() {
        t.hover
    } else {
        t.card
    };
    let border = if on || pressed { t.selected_border } else { t.separator.gamma_multiply(0.72) };
    crate::ribbon_layout::control_surface(ui.painter(), r, fill, border, t.text, on || pressed);
}

/// The ink for a control: the text colour, faint when disabled.
fn ink(ui: &Ui, enabled: bool) -> Color32 {
    let t = Tokens::get(ui.ctx());
    if enabled && ui.is_enabled() { t.text } else { t.text_faint }
}

fn paint(ui: &Ui, r: Rect, icon: Icon, enabled: bool) {
    let t = Tokens::get(ui.ctx());
    icons::paint_ex(ui.painter(), r, icon, t.text, !enabled, t.flat_icons);
}

/// A section that folds, with KhianKrub's heading (gold bar, bold navy title, chevron).
fn section(ui: &mut Ui, id: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, krub_icons::pane_ui::id(("side_pane_section", id)), crate::i18n::t(title), true, |ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        add(ui);
    });
}

/// The width of one of `n` even columns.
fn col_w(ui: &Ui, n: usize) -> f32 {
    let n = n.max(1) as f32;
    ((ui.available_width() - GAP * (n - 1.0)) / n).floor().max(SMALL_W)
}

/// Open side pane `pane` at page `page` (0 = the first tile), as a click on the panel's title
/// menu and the page's tile would.
pub fn open_side_pane(app: &mut SlideApp, ctx: &egui::Context, pane: &'static str, page: usize) {
    app.ui.pane = Some(pane.into());
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("side_pane_page", pane)), page));
}

/// The pane's pages as tiles, icon over name (KhianKrub's Styles / Text / Paragraph tiles);
/// returns the page that shows. The choice is kept under `key`.
fn page_tiles(ui: &mut Ui, key: &str, pages: &[(Icon, &str)]) -> usize {
    let id = egui::Id::unique(("side_pane_page", key));
    let mut page: usize = ui.data(|d| d.get_temp(id)).unwrap_or(0).min(pages.len().saturating_sub(1));
    let w = col_w(ui, pages.len());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (i, (icon, label)) in pages.iter().enumerate() {
            let label = crate::i18n::t(label);
            let (r, resp) = ui.allocate_exact_size(vec2(w, TILE_H), Sense::click());
            let on = page == i;
            face(ui, r, &resp, on);
            paint(ui, Rect::from_center_size(pos2(r.center().x, r.top() + 16.0), vec2(SMALL_ICON, SMALL_ICON)), *icon, true);
            let t = Tokens::get(ui.ctx());
            let room = (r.width() - 8.0).max(1.0);
            let size = name_size(ui, label, room);
            let job = egui::text::LayoutJob {
                wrap: egui::text::TextWrapping::truncate_at_width(room),
                ..egui::text::LayoutJob::simple_singleline(label.to_string(), crate::theme::font(size), t.text)
            };
            let galley = ui.painter().layout_job(job);
            let gs = galley.size();
            ui.painter().galley(pos2(r.center().x - gs.x / 2.0, r.top() + 30.0), galley, t.text);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
            if resp.clicked() {
                page = i;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, page));
    ui.add_space(4.0);
    page
}

/// The size a name is drawn at to fit `room`: 11.5 pt, shrunk down to 9.5 pt.
fn name_size(ui: &Ui, label: &str, room: f32) -> f32 {
    let wide = ui.painter().layout_no_wrap(label.to_string(), crate::theme::font(11.5), Color32::WHITE).size().x;
    if wide > room && wide > 0.0 { (11.5 * room / wide).max(9.5) } else { 11.5 }
}

/// A pane button exactly `w` wide (KhianKrub's): the face, the icon in the square at the left, the
/// name after it at `size` points; a chevron at the right when it opens a menu.
#[allow(clippy::too_many_arguments)]
fn face_button(ui: &mut Ui, w: f32, icon: Icon, label: &str, on: bool, enabled: bool, menu: bool, size: f32) -> egui::Response {
    face_button_named(ui, w, icon, label, label, on, enabled, menu, size)
}

/// A [`face_button`] for other panes (the Shape pane's grids): `w` wide, its name cut to fit,
/// `name` for screen readers.
pub fn pane_face_button(ui: &mut Ui, w: f32, icon: Icon, label: &str, name: &str, enabled: bool) -> egui::Response {
    let label = crate::i18n::t(label);
    let size = name_size(ui, label, (w - SMALL_W - 6.0).max(1.0));
    face_button_named(ui, w, icon, label, crate::i18n::t(name), false, enabled, false, size)
}

#[allow(clippy::too_many_arguments)]
fn face_button_named(ui: &mut Ui, w: f32, icon: Icon, label: &str, name: &str, on: bool, enabled: bool, menu: bool, size: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, SMALL_H), if enabled { Sense::click() } else { Sense::hover() });
    face(ui, r, &resp, on);
    paint(ui, Rect::from_center_size(pos2(r.left() + SMALL_W / 2.0, r.center().y), vec2(SMALL_ICON, SMALL_ICON)), icon, enabled);
    let col = ink(ui, enabled);
    let room = (w - SMALL_W - if menu { 16.0 } else { 6.0 }).max(1.0);
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(room),
        ..egui::text::LayoutJob::simple_singleline(label.to_string(), crate::theme::font(size), col)
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(pos2(r.left() + SMALL_W, r.center().y - galley.size().y / 2.0), galley, col);
    if menu {
        widgets::chevron(ui.painter(), pos2(r.right() - 8.0, r.center().y), 2.8, Tokens::get(ui.ctx()).text_dim);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    if name == label { resp } else { resp.on_hover_text(name) }
}

/// What a pane button does: run a command, or open a menu drawn by the closure.
enum Act<'a> {
    Run(&'a str, Value),
    Menu(&'a str, Box<dyn FnOnce(&mut SlideApp, &mut Ui) + 'a>),
    /// Something that isn't a command (a dialog that opens), enabled by the command named.
    Do(&'a str, Box<dyn FnOnce(&mut SlideApp) + 'a>),
}

/// A pane button: picture, name, and what it does.
struct Btn<'a> {
    icon: Icon,
    label: &'a str,
    on: bool,
    act: Act<'a>,
}

fn cmd<'a>(icon: Icon, label: &'a str, id: &'a str, p: Value) -> Btn<'a> {
    Btn { icon, label, on: false, act: Act::Run(id, p) }
}

fn action<'a>(icon: Icon, label: &'a str, enabled_by: &'a str, f: impl FnOnce(&mut SlideApp) + 'a) -> Btn<'a> {
    Btn { icon, label, on: false, act: Act::Do(enabled_by, Box::new(f)) }
}

fn menu<'a>(icon: Icon, label: &'a str, enabled_by: &'a str, add: impl FnOnce(&mut SlideApp, &mut Ui) + 'a) -> Btn<'a> {
    Btn { icon, label, on: false, act: Act::Menu(enabled_by, Box::new(add)) }
}

/// Buttons in two even columns (owner, 2026-12-06: equal in length, as KhianKrub's even grids),
/// one name size for the whole grid.
fn grid2(app: &mut SlideApp, ui: &mut Ui, items: Vec<Btn<'_>>) {
    let w = col_w(ui, 2);
    let room = w - SMALL_W - 16.0;
    let size = items.iter().map(|b| name_size(ui, crate::i18n::t(b.label), room)).fold(11.5f32, f32::min);
    let mut items = items.into_iter();
    loop {
        let row: Vec<Btn<'_>> = items.by_ref().take(2).collect();
        if row.is_empty() {
            break;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for b in row {
                pane_button(app, ui, w, b, size);
            }
        });
    }
}

fn pane_button(app: &mut SlideApp, ui: &mut Ui, w: f32, b: Btn<'_>, size: f32) {
    let label = crate::i18n::t(b.label);
    match b.act {
        Act::Run(id, p) => {
            let en = enabled(app, id);
            if face_button(ui, w, b.icon, label, b.on, en, false, size).on_hover_text(label).clicked() {
                run(app, id, p);
            }
        }
        Act::Do(by, f) => {
            let en = by.is_empty() || enabled(app, by);
            if face_button(ui, w, b.icon, label, b.on, en, false, size).on_hover_text(label).clicked() {
                f(app);
            }
        }
        Act::Menu(by, add) => {
            let en = by.is_empty() || enabled(app, by);
            let r = face_button(ui, w, b.icon, label, b.on, en, true, size).on_hover_text(label);
            egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| add(app, ui));
        }
    }
}

/// Icons as one joined strip across the pane (KhianKrub's segmented groups: B I U S, alignment):
/// `(icon, name, command, params, on)`.
fn strip(app: &mut SlideApp, ui: &mut Ui, items: &[(Icon, &str, &str, Value, bool)]) {
    let w = ui.available_width();
    strip_w(app, ui, w, items);
}

fn strip_w(app: &mut SlideApp, ui: &mut Ui, w: f32, items: &[(Icon, &str, &str, Value, bool)]) {
    let t = Tokens::get(ui.ctx());
    let n = items.len().max(1) as f32;
    let cell = w / n;
    let (r, _) = ui.allocate_exact_size(vec2(w, SMALL_H), Sense::hover());
    let line = Stroke::new(0.75, t.separator.gamma_multiply(0.72));
    ui.painter().rect(r, 3.0, t.card, line, egui::StrokeKind::Inside);
    for (i, (icon, label, id, p, on)) in items.iter().enumerate() {
        // Whole-pixel edges, the last cell reaching the strip's end.
        let x0 = (r.left() + cell * i as f32).round();
        let x1 = if i + 1 == items.len() { r.right() } else { (r.left() + cell * (i + 1) as f32).round() };
        let c = Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom()));
        let en = enabled(app, id);
        let resp = ui.interact(c, ui.scope_id().with(("strip", *id, i)), if en { Sense::click() } else { Sense::hover() });
        if *on {
            ui.painter().rect(c.shrink(1.0), 2.5, t.selected, Stroke::new(0.75, t.selected_border), egui::StrokeKind::Inside);
        } else if resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(c.shrink(1.0), 2.5, t.pressed);
        } else if resp.hovered() && en {
            ui.painter().rect_filled(c.shrink(1.0), 2.5, t.hover);
        }
        if i > 0 && !on && !items.get(i - 1).is_some_and(|x| x.4) {
            ui.painter().vline(c.left(), c.y_range().shrink(6.0), line);
        }
        paint(ui, Rect::from_center_size(c.center(), vec2(SMALL_ICON, SMALL_ICON)), *icon, en);
        let name = crate::i18n::t(label);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, en, *on, name));
        if resp.on_hover_text(name).clicked() {
            run(app, id, p.clone());
        }
    }
}

/// A name at the left and a control at the right, on one line a button tall (KhianKrub's rows).
/// The control gets the right half (less half a gap), so every row's controls line up.
fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui, f32)) {
    let w = ui.available_width();
    let control = ((w - GAP) / 2.0).floor();
    ui.allocate_ui_with_layout(vec2(w, SMALL_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        // Painted, not a label widget: the control beside it carries the same name for screen
        // readers, so it is not read twice.
        let t = Tokens::get(ui.ctx());
        let at = pos2(ui.max_rect().left(), ui.max_rect().center().y);
        ui.painter().text(at, egui::Align2::LEFT_CENTER, crate::i18n::t(label), egui::FontId::proportional(13.0), t.text);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| add(ui, control));
    });
}

/// A colour button for a [`row`]: a swatch of `color` and a chevron, `w` wide; returns its response.
fn swatch_button(ui: &mut Ui, w: f32, icon: Icon, label: &str, color: Color32, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, SMALL_H), if enabled { Sense::click() } else { Sense::hover() });
    face(ui, r, &resp, false);
    let ic = Rect::from_center_size(pos2(r.left() + SMALL_W / 2.0, r.center().y - 2.0), vec2(18.0, 18.0));
    paint(ui, ic, icon, enabled);
    let bar = Rect::from_min_max(pos2(r.left() + SMALL_W + 2.0, r.center().y - 5.0), pos2(r.right() - 22.0, r.center().y + 5.0));
    let t = Tokens::get(ui.ctx());
    ui.painter().rect(bar, 2.0, if enabled { color } else { t.text_faint }, Stroke::new(0.75, t.separator), egui::StrokeKind::Inside);
    widgets::chevron(ui.painter(), pos2(r.right() - 10.0, r.center().y), 2.8, t.text_dim);
    let name = crate::i18n::t(label);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    resp.on_hover_text(name)
}

/// A split colour button for a [`row`]: the icon and swatch apply `last` again (the last colour
/// picked, as the ribbon's split buttons do), the chevron opens the colour menu.
fn swatch_split(ui: &mut Ui, w: f32, icon: Icon, label: &str, color: Color32, enabled: bool) -> (egui::Response, egui::Response) {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, _) = ui.allocate_exact_size(vec2(w, SMALL_H), Sense::hover());
    let arrow_w = 20.0;
    let main_r = Rect::from_min_max(r.min, pos2(r.right() - arrow_w, r.bottom()));
    let arrow_r = Rect::from_min_max(pos2(r.right() - arrow_w, r.top()), r.max);
    let main = ui.interact(main_r, ui.scope_id().with(("swatch_main", label)), sense);
    let arrow = ui.interact(arrow_r, ui.scope_id().with(("swatch_arrow", label)), sense);
    let t = Tokens::get(ui.ctx());
    let hover = main.hovered() || arrow.hovered();
    let border = if hover && enabled { t.text_faint } else { t.separator.gamma_multiply(0.72) };
    crate::ribbon_layout::control_surface(ui.painter(), r, t.field_bg, border, t.text, false);
    for part in [&main, &arrow] {
        if part.hovered() && enabled {
            ui.painter().rect_filled(part.rect.shrink(1.0), 2.0, t.hover);
        }
    }
    ui.painter().line_segment([pos2(arrow_r.left(), r.top() + 5.0), pos2(arrow_r.left(), r.bottom() - 5.0)], Stroke::new(0.75, border));
    let ic = Rect::from_center_size(pos2(r.left() + SMALL_W / 2.0, r.center().y), vec2(18.0, 18.0));
    paint(ui, ic, icon, enabled);
    let bar = Rect::from_min_max(pos2(r.left() + SMALL_W + 2.0, r.center().y - 5.0), pos2(arrow_r.left() - 6.0, r.center().y + 5.0));
    ui.painter().rect(bar, 2.0, if enabled { color } else { t.text_faint }, Stroke::new(0.75, t.separator), egui::StrokeKind::Inside);
    widgets::chevron(ui.painter(), arrow_r.center(), 2.8, t.text_dim);
    let name = crate::i18n::t(label);
    main.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, crate::i18n::fmt(tl!("{name} options"), &[("name", name)])));
    (main.on_hover_text(name), arrow.on_hover_text(name))
}

/// A link to a dialog or pane for what the section doesn't show.
fn more(app: &mut SlideApp, ui: &mut Ui, label: &str, id: &str, p: Value) {
    if ui.link(crate::i18n::t(label)).clicked() {
        run(app, id, p);
    }
}

// ---------- Text ----------

fn text_pane(app: &mut SlideApp, ui: &mut Ui) {
    let st = fmt_state(app);
    match page_tiles(ui, "text", &[(Icon::FontColor, "Text"), (Icon::AlignLeft, "Paragraph")]) {
        1 => paragraph_page(app, ui, &st),
        _ => text_page(app, ui, &st),
    }
}

fn flag(st: &Value, k: &str) -> bool {
    st.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn text_page(app: &mut SlideApp, ui: &mut Ui, st: &Value) {
    let en = enabled(app, "format.bold");
    section(ui, "font", "Font", |ui| {
        let w = ui.available_width();
        font_box(app, ui, st, w);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let size_w = 64.0;
            size_box(app, ui, st, size_w);
            let rest = ui.available_width();
            strip_w(
                app,
                ui,
                rest,
                &[
                    (Icon::FontGrow, "Increase Font Size", "format.grow", json!({}), false),
                    (Icon::FontShrink, "Decrease Font Size", "format.shrink", json!({}), false),
                    (Icon::ClearFormatting, "Clear All Formatting", "format.clear", json!({}), false),
                ],
            );
        });
    });
    section(ui, "style", "Style", |ui| {
        strip(
            app,
            ui,
            &[
                (Icon::Bold, "Bold", "format.bold", json!({}), flag(st, "bold")),
                (Icon::Italic, "Italic", "format.italic", json!({}), flag(st, "italic")),
                (Icon::Underline, "Underline", "format.underline", json!({}), flag(st, "underline")),
                (Icon::Strikethrough, "Strikethrough", "format.strikethrough", json!({}), flag(st, "strike")),
                (Icon::Superscript, "Superscript", "format.superscript", json!({}), flag(st, "superscript")),
                (Icon::Subscript, "Subscript", "format.subscript", json!({}), flag(st, "subscript")),
            ],
        );
        grid2(
            app,
            ui,
            vec![
                menu(Icon::CharSpacing, "Character Spacing", "format.bold", |app, ui| {
                    for (label, pt) in [("Very Tight", -3.0), ("Tight", -1.5), ("Normal", 0.0), ("Loose", 3.0), ("Very Loose", 6.0)] {
                        if ui.button(crate::i18n::t(label)).clicked() {
                            run(app, "format.spacing", json!({"pt": pt}));
                            ui.close();
                        }
                    }
                }),
                menu(Icon::ChangeCase, "Change Case", "format.bold", |app, ui| {
                    for (label, mode) in [
                        ("Sentence case.", "sentence"),
                        ("lowercase", "lower"),
                        ("UPPERCASE", "upper"),
                        ("Capitalize Each Word", "title"),
                        ("tOGGLE cASE", "toggle"),
                    ] {
                        if ui.button(label).clicked() {
                            run(app, "format.case", json!({"mode": mode}));
                            ui.close();
                        }
                    }
                }),
            ],
        );
    });
    section(ui, "colour", "Color", |ui| {
        let sc = scheme(app);
        row(ui, "Font Color", |ui, w| {
            let r = swatch_button(ui, w, Icon::FontColor, "Font Color", Color32::from_rgb(0xD8, 0x3F, 0x3F), en);
            widgets::color_popup(&r).show(|ui| {
                if let Some(Some(c)) = widgets::color_grid(ui, &sc, None) {
                    run(app, "format.color", json!({"color": cref_param(&c)}));
                }
            });
        });
        row(ui, "Text Highlight Color", |ui, w| {
            let r = swatch_button(ui, w, Icon::Highlight, "Text Highlight Color", Color32::from_rgb(255, 230, 0), en);
            widgets::color_popup(&r).show(|ui| {
                if let Some(c) = widgets::color_grid(ui, &sc, Some("No Color")) {
                    run(app, "format.highlight", json!({"color": c.map(|c| serde_json::to_value(cref_param(&c)).unwrap_or_default())}));
                }
            });
        });
    });
    ui.add_space(4.0);
    more(app, ui, "Font…", "format.fontDialog", json!({}));
}

fn paragraph_page(app: &mut SlideApp, ui: &mut Ui, st: &Value) {
    let en = enabled(app, "format.bullets");
    let al = st.get("align").and_then(Value::as_str).unwrap_or("").to_string();
    section(ui, "align", "Alignment", |ui| {
        strip(
            app,
            ui,
            &[
                (Icon::AlignLeft, "Align Left", "format.alignLeft", json!({}), al == "l"),
                (Icon::AlignCenter, "Center", "format.alignCenter", json!({}), al == "ctr"),
                (Icon::AlignRight, "Align Right", "format.alignRight", json!({}), al == "r"),
                (Icon::Justify, "Justify", "format.justify", json!({}), al == "just"),
                (Icon::ThaiDistribute, "Thai Distribution", "format.thaiDistribute", json!({}), al == "thaiDist"),
            ],
        );
        row(ui, "Align Text", |ui, w| {
            strip_w(
                app,
                ui,
                w,
                &[
                    (Icon::AlignObjTop, "Top", "format.anchor", json!({"anchor": "top"}), false),
                    (Icon::AlignObjMiddle, "Middle", "format.anchor", json!({"anchor": "middle"}), false),
                    (Icon::AlignObjBottom, "Bottom", "format.anchor", json!({"anchor": "bottom"}), false),
                ],
            );
        });
    });
    section(ui, "lists", "Lists", |ui| {
        let mut bullets = menu(Icon::Bullets, "Bullets", "format.bullets", |app, ui| {
            if ui.button(crate::i18n::t("None")).clicked() {
                run(app, "format.bullets", json!({"on": false}));
            }
            for ch in ["•", "○", "■", "□", "◆", "➢", "✓", "–", "★"] {
                if ui.button(egui::RichText::new(crate::i18n::fmt(crate::i18n::t("{ch}  Bullet"), &[("ch", ch)])).size(14.0)).clicked() {
                    run(app, "format.bullets", json!({"on": true, "char": ch}));
                }
            }
            ui.separator();
            if ui.button(crate::i18n::t("Bullets and Numbering…")).clicked() {
                let mut dlg = crate::dialogs::Dialog::new("bullets");
                dlg.fields.insert("tab".into(), "bulleted".into());
                app.dialog = Some(dlg);
            }
        });
        bullets.on = flag(st, "bullets");
        let mut numbering = menu(Icon::Numbering, "Numbering", "format.numbering", |app, ui| {
            if ui.button(crate::i18n::t("None")).clicked() {
                run(app, "format.numbering", json!({"on": false}));
            }
            for (label, sch) in [
                ("1. 2. 3.", "arabicPeriod"),
                ("1) 2) 3)", "arabicParenR"),
                ("I. II. III.", "romanUcPeriod"),
                ("i. ii. iii.", "romanLcPeriod"),
                ("A. B. C.", "alphaUcPeriod"),
                ("a) b) c)", "alphaLcParenR"),
                ("a. b. c.", "alphaLcPeriod"),
            ] {
                if ui.button(label).clicked() {
                    run(app, "format.numbering", json!({"on": true, "scheme": sch}));
                }
            }
            ui.separator();
            if ui.button(crate::i18n::t("Bullets and Numbering…")).clicked() {
                let mut dlg = crate::dialogs::Dialog::new("bullets");
                dlg.fields.insert("tab".into(), "numbered".into());
                app.dialog = Some(dlg);
            }
        });
        numbering.on = flag(st, "numbering");
        grid2(
            app,
            ui,
            vec![
                bullets,
                numbering,
                cmd(Icon::DecreaseIndent, "Decrease List Level", "format.outdent", json!({})),
                cmd(Icon::IncreaseIndent, "Increase List Level", "format.indent", json!({})),
            ],
        );
    });
    section(ui, "spacing", "Spacing", |ui| {
        row(ui, "Line Spacing", |ui, w| {
            let current = st.get("lineSpacing").and_then(Value::as_f64).map(|v| format!("{v:.1}")).unwrap_or_default();
            widgets::dropdown(ui, "Line Spacing", &current, w, en, |ui| {
                for v in [1.0, 1.5, 2.0, 2.5, 3.0] {
                    if ui.button(format!("{v:.1}")).clicked() {
                        run(app, "format.lineSpacing", json!({"lines": v}));
                    }
                }
            });
        });
        row(ui, "Columns", |ui, w| {
            widgets::dropdown(ui, "Columns", "", w, en, |ui| {
                for n in 1..=3 {
                    let label = if n == 1 {
                        crate::i18n::t("1 Column").to_string()
                    } else {
                        crate::i18n::fmt(crate::i18n::t("{n} Columns"), &[("n", &n.to_string())])
                    };
                    if ui.button(label).clicked() {
                        run(app, "format.columns", json!({"count": n, "spacing": 18}));
                    }
                }
                if ui.button(crate::i18n::t("More Columns…")).clicked() {
                    run(app, "format.columns", json!({}));
                }
            });
        });
        row(ui, "Text Direction", |ui, w| {
            widgets::dropdown(ui, "Text Direction", "", w, en, |ui| {
                for (l, d) in
                    [("Horizontal", "horizontal"), ("Rotate all text 90°", "rotate90"), ("Rotate all text 270°", "rotate270"), ("Stacked", "stacked")]
                {
                    if ui.button(crate::i18n::t(l)).clicked() {
                        run(app, "format.direction", json!({"dir": d}));
                    }
                }
            });
        });
    });
    section(ui, "diagram", "More", |ui| {
        grid2(
            app,
            ui,
            vec![
                menu(Icon::SmartArt, "Convert to Diagram", "smartArt.fromText", |app, ui| {
                    smartart_gallery(app, ui, "smartArt.fromText", json!({}), "", ("", ""), None);
                }),
                action(Icon::Ruler, "Tabs…", "format.bullets", |app| app.dialog = Some(crate::dialogs::Dialog::new("tabs"))),
            ],
        );
    });
    ui.add_space(4.0);
    more(app, ui, "Paragraph…", "format.paragraphDialog", json!({}));
}

// ---------- Slides ----------

fn slides_pane(app: &mut SlideApp, ui: &mut Ui) {
    section(ui, "slides", "Slides", |ui| {
        grid2(
            app,
            ui,
            vec![
                menu(Icon::NewSlide, "New Slide", "slide.new", |app, ui| {
                    if ui.button(crate::i18n::t("New Slide")).clicked() {
                        run(app, "slide.new", json!({}));
                        ui.close();
                    }
                    ui.separator();
                    new_slide_menu(app, ui);
                }),
                cmd(Icon::DuplicateSlide, "Duplicate Slide", "slide.duplicate", json!({})),
                cmd(Icon::ResetSlide, "Reset", "slide.reset", json!({})),
                cmd(Icon::HideSlide, "Hide Slide", "slide.hide", json!({})),
                menu(Icon::Section, "Section", "section.add", section_menu),
                cmd(Icon::DeleteSlide, "Delete Slide", "slide.delete", json!({})),
            ],
        );
    });
    section(ui, "layout", "Layout", |ui| {
        layout_menu(app, ui, "slide.layout");
    });
    section(ui, "design", "Design", |ui| {
        grid2(
            app,
            ui,
            vec![
                Btn {
                    icon: Icon::FormatBackground,
                    label: "Format Background",
                    on: false,
                    act: Act::Run("view.pane", json!({"pane": "background"})),
                },
                Btn { icon: Icon::DesignIdeas, label: "Design Ideas", on: false, act: Act::Run("view.pane", json!({"pane": "designer"})) },
                Btn { icon: Icon::Themes, label: "Themes", on: false, act: Act::Run("view.tab", json!({"tab": "Design"})) },
                Btn { icon: Icon::SlideSize, label: "Slide Size", on: false, act: Act::Run("view.tab", json!({"tab": "Design"})) },
            ],
        );
    });
}

// ---------- Drawing ----------

fn drawing_pane(app: &mut SlideApp, ui: &mut Ui) {
    section(ui, "insert", "Insert", |ui| {
        grid2(
            app,
            ui,
            vec![
                menu(Icon::Shapes, "Shapes", "shape.insert", |app, ui| {
                    if let Some(p) = shapes_gallery(ui) {
                        app.session.set_tool(deckcraft_engine::ToolKind::Shape { preset: p.to_string() });
                    }
                }),
                cmd(Icon::TextBox, "Text Box", "insert.textBox", json!({})),
                cmd(Icon::Picture, "Picture", "app.insertPictureDialog", json!({})),
                cmd(Icon::WordArt, "Decorative Text", "insert.wordArt", json!({"style": 0})),
            ],
        );
    });
    let sel = enabled(app, "shape.fill");
    section(ui, "style", "Shape Style", |ui| {
        let sc = scheme(app);
        row(ui, "Shape Fill", |ui, w| {
            let (m, a) = swatch_split(ui, w, Icon::ShapeFill, "Shape Fill", Color32::from_rgb(0x44, 0x72, 0xC4), sel);
            if m.clicked() {
                let c = app.last_fill.clone();
                run(app, "shape.fill", json!({"color": c}));
            }
            widgets::color_popup(&a).show(|ui| {
                if let Some(c) = widgets::color_grid(ui, &sc, Some("No Fill")) {
                    match c {
                        Some(c) => {
                            app.last_fill = cref_param(&c);
                            run(app, "shape.fill", json!({"color": cref_param(&c)}));
                        }
                        None => run(app, "shape.fill", json!({"none": true})),
                    }
                }
                if ui.button(tl!("Gradient…")).clicked() {
                    let _ = app.run("view.pane", json!({"pane": "format", "tab": "fill"}));
                    ui.close();
                }
            });
        });
        row(ui, "Shape Outline", |ui, w| {
            let (m, a) = swatch_split(ui, w, Icon::ShapeOutline, "Shape Outline", Color32::from_rgb(0x2F, 0x52, 0x8F), sel);
            if m.clicked() {
                let c = app.last_outline.clone();
                run(app, "shape.line", json!({"color": c}));
            }
            widgets::color_popup(&a).show(|ui| outline_menu(app, ui, &sc));
        });
        grid2(
            app,
            ui,
            vec![
                menu(Icon::QuickStyles, "Quick Styles", "shape.fill", quick_styles),
                menu(Icon::ShapeEffects, "Shape Effects", "shape.fill", effects_menu),
            ],
        );
        more(app, ui, "Format Shape…", "view.pane", json!({"pane": "format"}));
    });
    section(ui, "arrange", "Arrange", |ui| {
        strip(
            app,
            ui,
            &[
                (Icon::BringToFront, "Bring to Front", "arrange.bringToFront", json!({}), false),
                (Icon::BringForward, "Bring Forward", "arrange.bringForward", json!({}), false),
                (Icon::SendBackward, "Send Backward", "arrange.sendBackward", json!({}), false),
                (Icon::SendToBack, "Send to Back", "arrange.sendToBack", json!({}), false),
            ],
        );
        strip(
            app,
            ui,
            &[
                (Icon::RotateRight, "Rotate Right 90°", "arrange.rotateRight", json!({}), false),
                (Icon::RotateLeft, "Rotate Left 90°", "arrange.rotateLeft", json!({}), false),
                (Icon::FlipV, "Flip Vertical", "arrange.flipVertical", json!({}), false),
                (Icon::FlipH, "Flip Horizontal", "arrange.flipHorizontal", json!({}), false),
            ],
        );
        grid2(
            app,
            ui,
            vec![
                cmd(Icon::Group, "Group", "arrange.group", json!({})),
                cmd(Icon::Ungroup, "Ungroup", "arrange.ungroup", json!({})),
                menu(Icon::AlignObjects, "Align", "arrange.align", align_menu),
                cmd(Icon::Group, "Regroup", "arrange.regroup", json!({})),
            ],
        );
    });
    section(ui, "editing", "Editing", |ui| {
        grid2(
            app,
            ui,
            vec![
                Btn { icon: Icon::SelectionPane, label: "Selection Pane", on: false, act: Act::Run("view.pane", json!({"pane": "selection"})) },
                action(Icon::Fonts, "Replace Fonts…", "font.replace", |app| app.dialog = Some(crate::dialogs::Dialog::new("replaceFonts"))),
            ],
        );
    });
}
