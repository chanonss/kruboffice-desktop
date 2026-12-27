//! The controls every KrubOffice side pane is made of (owner, 2026-12-22, round 1 of the side
//! panel overhaul): one gold for "on", one pill, one joined strip, one field, one number box, one
//! check box, in the sizes and colours of the approved draft. An app sets what is its own (the
//! section headings' ink, [`set_heading`]) and never draws its own copy of these.
//!
//! Hovering a control only turns its outline gold: nothing grows, moves or changes size.

use egui::{Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::compat::Role;
use crate::line_style::Look as LineLook;

/// A pill's height, and a joined strip's.
pub const PILL_H: f32 = 28.0;
/// A field's height (number, colour, line style, choice).
pub const FIELD_H: f32 = 26.0;
/// The gap between controls in a grid.
pub const GAP: f32 = 6.0;
/// A tile's height: a picture over its name.
pub const TILE_H: f32 = 52.0;
/// The width of a row's label.
pub const LABEL_W: f32 = 82.0;
/// The gap between a row's label and its field.
pub const LABEL_GAP: f32 = 8.0;
/// The smallest text a long label shrinks to before it is cut.
const MIN_TEXT: f32 = 9.5;

/// The colours of a side pane, for the light or the dark theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    /// The pane behind everything.
    pub pane: Color32,
    /// A control at rest.
    pub surface: Color32,
    /// Behind joined slots: the tab capsule and the strips.
    pub track: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// A section heading's ink; the light one is the app's own ([`set_heading`]).
    pub heading: Color32,
    /// The gold of a control that is on, and its outline (also the outline on hover).
    pub gold: Color32,
    pub gold_border: Color32,
    /// The short bar before a section heading.
    pub bar: Color32,
    pub hairline: Color32,
    pub icon: Color32,
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Colors {
    /// The light pane, with `heading` as the app's heading ink.
    pub const fn light(heading: Color32) -> Colors {
        Colors {
            pane: rgb(0xF2_F3F5),
            surface: rgb(0xFF_FFFF),
            track: rgb(0xE4_E7EB),
            border: rgb(0xCD_D3DB),
            text: rgb(0x1F_2328),
            muted: rgb(0x54_5C66),
            heading,
            gold: rgb(0xFC_EAB0),
            gold_border: rgb(0xE0_A800),
            bar: rgb(0xF2_B705),
            hairline: rgb(0xD8_DCE2),
            icon: rgb(0x33_415C),
        }
    }

    /// The dark pane, the same in every app.
    pub const DARK: Colors = Colors {
        pane: rgb(0x24_2426),
        surface: rgb(0x2E_2E31),
        track: rgb(0x18_181A),
        border: rgb(0x50_5056),
        text: rgb(0xEE_EEEE),
        muted: rgb(0xA6_ACB4),
        heading: rgb(0xF3_F4F6),
        gold: rgb(0x4D_421C),
        gold_border: rgb(0xC9_9608),
        bar: rgb(0xF2_B705),
        hairline: rgb(0x3E_3E44),
        icon: rgb(0xC9_D3E6),
    };

    /// The colours for the theme `ui` draws in.
    pub fn of(ui: &Ui) -> Colors {
        let c = if ui.visuals().dark_mode {
            Colors::DARK
        } else {
            let heading = ui.ctx().data(|d| d.get_temp::<Color32>(heading_id())).unwrap_or(DEFAULT_HEADING);
            Colors::light(heading)
        };
        // On glass the document shows through behind the text, so muted text would be too faint.
        if on_glass(ui.ctx()) { Colors { muted: c.text, ..c } } else { c }
    }
}

fn glass_id() -> egui::Id {
    crate::pane_ui::id("krub_kit_on_glass")
}

/// Whether what is being drawn lies on a see-through panel ([`draw_on_glass`]).
pub fn on_glass(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(glass_id())).unwrap_or(false)
}

/// Draw a pane that lies on a see-through panel: its muted text is in the normal text colour, so
/// it reads over whatever the document shows behind it. Controls keep their solid surfaces.
pub fn draw_on_glass<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let before = on_glass(&ctx);
    ctx.data_mut(|d| d.insert_temp(glass_id(), true));
    let text = Colors::of(ui).text;
    ui.visuals_mut().weak_text_color = Some(text);
    let out = add(ui);
    ctx.data_mut(|d| d.insert_temp(glass_id(), before));
    out
}

/// The heading ink until an app sets its own.
const DEFAULT_HEADING: Color32 = rgb(0x16_2A63);

fn heading_id() -> egui::Id {
    crate::pane_ui::id("krub_kit_heading")
}

/// Sets the ink of the section headings in the light theme: the app's own colour. Call it when
/// the app starts (or with each frame).
pub fn set_heading(ctx: &egui::Context, ink: Color32) {
    ctx.data_mut(|d| d.insert_temp(heading_id(), ink));
}

/// The picture on a control.
#[derive(Clone, Copy, Default)]
pub enum Pic<'a> {
    #[default]
    None,
    /// An icon of this crate, by name.
    Named(&'a str),
    /// Drawn by the app: the place for it and the ink.
    Draw(&'a dyn Fn(&Ui, Rect, Color32)),
}

impl Pic<'_> {
    fn is_none(&self) -> bool {
        matches!(self, Pic::None)
    }

    /// Paints it in `r`, for an app that draws a control of its own.
    pub fn paint(&self, ui: &Ui, r: Rect, ink: Color32) {
        match self {
            Pic::None => {}
            Pic::Named(name) => {
                crate::paint_named(ui.painter(), r, name, ink, false, false);
            }
            Pic::Draw(f) => f(ui, r, ink),
        }
    }
}

/// `c`, faded when `ui` is disabled (half as strong, as in the draft).
fn dim(ui: &Ui, c: Color32) -> Color32 {
    if ui.is_enabled() { c } else { c.gamma_multiply(0.5) }
}

/// The face of a control: gold while on or pressed, a gold outline under the pointer.
pub fn face(ui: &Ui, r: Rect, radius: u8, resp: &Response, on: bool) {
    face_live(ui, r, radius, resp, on, ui.is_enabled());
}

/// [`face`] of a control whose command may be unavailable (`live` false) in an enabled pane.
pub fn face_live(ui: &Ui, r: Rect, radius: u8, resp: &Response, on: bool, live: bool) {
    let c = Colors::of(ui);
    let live = live && ui.is_enabled();
    let fade = |k: Color32| if live { k } else { k.gamma_multiply(0.5) };
    let gold = on || (live && resp.is_pointer_button_down_on());
    let line = if gold || (live && (resp.hovered() || resp.has_focus())) { c.gold_border } else { c.border };
    let fill = if gold { c.gold } else { c.surface };
    ui.painter().rect(r, CornerRadius::same(radius), fade(fill), Stroke::new(1.0, fade(line)), StrokeKind::Inside);
}

/// The size (at most `size`) at which `text` fits `room` on one line, no smaller than 9.5.
pub fn fit_size(ui: &Ui, text: &str, size: f32, room: f32) -> f32 {
    let wide = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE).size().x;
    if wide <= room || wide <= 0.0 { size } else { (size * room / wide).max(MIN_TEXT.min(size)) }
}

/// Draws `text` on one line in `r`, on its middle, from the left or `centred`; smaller, then cut,
/// when it is too long. Returns whether it was cut.
pub(crate) fn text_in(ui: &Ui, r: Rect, text: &str, size: f32, ink: Color32, strong: bool, centred: bool) -> bool {
    let room = r.width().max(0.0);
    let size = fit_size(ui, text, size, room);
    let mut rich = egui::RichText::new(text).size(size).color(ink);
    if strong {
        rich = rich.strong();
    }
    let galley = egui::WidgetText::from(rich).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, FontId::proportional(size));
    let x = if centred { r.center().x - galley.size().x / 2.0 } else { r.left() };
    let cut = galley.elided;
    ui.painter().galley(pos2(x, r.center().y - galley.size().y / 2.0), galley, ink);
    cut
}

fn chevron(ui: &Ui, at: egui::Pos2) {
    let c = Colors::of(ui);
    crate::paint_named(ui.painter(), Rect::from_center_size(at, vec2(12.0, 12.0)), "chevron-down", dim(ui, c.muted), false, false);
}

/// The width of one of `cols` equal columns across `ui`.
pub fn col_w(ui: &Ui, cols: usize) -> f32 {
    let n = cols.max(1) as f32;
    ((ui.available_width() - GAP * (n - 1.0)) / n).floor().max(1.0)
}

/// A grid of equal controls: `add` draws them one after another, each [`col_w`] wide.
pub fn grid(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        add(ui);
    });
}

/// A rounded button 28 high: a picture and a label from the left, with a chevron at the right end
/// when it opens a menu; gold while it is on.
#[derive(Clone, Copy)]
pub struct Pill<'a> {
    label: &'a str,
    name: &'a str,
    pic: Pic<'a>,
    on: bool,
    menu: bool,
    centred: bool,
    width: Option<f32>,
}

impl<'a> Pill<'a> {
    /// A pill showing `label` (already translated), which also names it.
    pub fn new(label: &'a str) -> Self {
        Pill { label, name: label, pic: Pic::None, on: false, menu: false, centred: false, width: None }
    }

    /// What assistive technology reads, when it isn't the label.
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn pic(mut self, pic: Pic<'a>) -> Self {
        self.pic = pic;
        self
    }

    pub fn icon(self, name: &'a str) -> Self {
        self.pic(Pic::Named(name))
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Shows the chevron of a button that opens a menu.
    pub fn menu(mut self) -> Self {
        self.menu = true;
        self
    }

    /// The picture and label in the middle, as a button across the whole pane has them.
    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    /// Exactly this wide; the width left otherwise.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        self.parts(ui, None).0
    }

    /// A pill that does something itself and has a menu: the chevron's end, called `options` by
    /// assistive technology, is a target of its own. It looks as [`Pill::menu`] does, one shape
    /// that lights whole from either part. Returns (the pill, the chevron); the chevron's place is
    /// the whole pill's, so its menu opens under the pill.
    pub fn show_split(self, ui: &mut Ui, options: &str) -> (Response, Response) {
        let (main, arrow) = self.menu().parts(ui, Some(options));
        let arrow = arrow.unwrap_or_else(|| main.clone());
        (main, arrow)
    }

    fn parts(self, ui: &mut Ui, options: Option<&str>) -> (Response, Option<Response>) {
        let w = self.width.unwrap_or_else(|| ui.available_width()).floor().max(PILL_H);
        let (r, resp) = ui.allocate_exact_size(vec2(w, PILL_H), Sense::click());
        let (enabled, on, name) = (ui.is_enabled(), self.on, self.name);
        resp.widget_info(|| {
            if on { egui::WidgetInfo::selected(Role::Button, enabled, true, name) } else { egui::WidgetInfo::labeled(Role::Button, enabled, name) }
        });
        // Added after the pill, so it wins the pointer at its end.
        let arrow = options.map(|options| {
            let end = Rect::from_min_max(pos2(r.right() - SPLIT_W, r.top()), r.max);
            let mut a = ui.interact(end, resp.id.with("menu"), Sense::click());
            a.widget_info(|| egui::WidgetInfo::labeled(Role::Button, enabled, options));
            a.rect = r;
            a
        });
        if !ui.is_rect_visible(r) {
            return (resp, arrow);
        }
        let c = Colors::of(ui);
        match &arrow {
            Some(a) => face(ui, r, 14, &resp.union(a.clone()), self.on),
            None => face(ui, r, 14, &resp, self.on),
        }
        let icon_w = if self.pic.is_none() { 0.0 } else { 16.0 };
        let icon_gap = if icon_w > 0.0 && !self.label.is_empty() { 6.0 } else { 0.0 };
        let right = if self.menu { 20.0 } else { 9.0 };
        let mut left = r.left() + 9.0;
        let room = (r.right() - right - left - icon_w - icon_gap).max(0.0);
        if self.centred || self.label.is_empty() {
            let size = fit_size(ui, self.label, 12.0, room);
            let wide = ui.painter().layout_no_wrap(self.label.to_string(), FontId::proportional(size), c.text).size().x.min(room);
            left = (r.center().x - (icon_w + icon_gap + wide) / 2.0).max(left);
        }
        if icon_w > 0.0 {
            self.pic.paint(ui, Rect::from_min_size(pos2(left, r.center().y - 8.0), vec2(16.0, 16.0)), dim(ui, c.icon));
        }
        let text = Rect::from_min_max(pos2(left + icon_w + icon_gap, r.top()), pos2(r.right() - right + 1.0, r.bottom()));
        let cut = text_in(ui, text, self.label, 12.0, dim(ui, c.text), self.on, false);
        if self.menu {
            chevron(ui, pos2(r.right() - 13.0, r.center().y));
        }
        (if cut { resp.on_hover_text(self.label) } else { resp }, arrow)
    }
}

/// How much of a split pill's end opens its menu.
const SPLIT_W: f32 = 24.0;

/// A picture over its name, 52 high; gold while it is on.
#[derive(Clone, Copy)]
pub struct Tile<'a> {
    label: &'a str,
    name: &'a str,
    pic: Pic<'a>,
    on: bool,
    menu: bool,
    width: Option<f32>,
}

impl<'a> Tile<'a> {
    pub fn new(label: &'a str, pic: Pic<'a>) -> Self {
        Tile { label, name: label, pic, on: false, menu: false, width: None }
    }

    /// What the tile is called when that is more than its text.
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn menu(mut self) -> Self {
        self.menu = true;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let w = self.width.unwrap_or_else(|| ui.available_width()).floor().max(PILL_H);
        let (r, resp) = ui.allocate_exact_size(vec2(w, TILE_H), Sense::click());
        let (enabled, on, label) = (ui.is_enabled(), self.on, self.name);
        resp.widget_info(|| {
            if on { egui::WidgetInfo::selected(Role::Button, enabled, true, label) } else { egui::WidgetInfo::labeled(Role::Button, enabled, label) }
        });
        if !ui.is_rect_visible(r) {
            return resp;
        }
        let c = Colors::of(ui);
        face(ui, r, 12, &resp, self.on);
        let shift = if self.menu { 5.0 } else { 0.0 };
        self.pic.paint(ui, Rect::from_center_size(pos2(r.center().x - shift, r.top() + 18.0), vec2(26.0, 22.0)), dim(ui, c.icon));
        if self.menu {
            chevron(ui, pos2(r.center().x + 16.0, r.top() + 18.0));
        }
        let text = Rect::from_min_max(pos2(r.left() + 4.0, r.bottom() - 20.0), pos2(r.right() - 4.0, r.bottom() - 4.0));
        let cut = text_in(ui, text, self.label, 10.5, dim(ui, c.text), self.on, true);
        if cut || self.name != self.label { resp.on_hover_text(self.name) } else { resp }
    }
}

/// A tile 52 high that is all picture (a table style, a slide layout without room for its name),
/// `width` across; `draw` fills the place it is given. `name` is its tooltip and accessible name.
pub fn picture_tile(ui: &mut Ui, width: f32, name: &str, on: bool, draw: impl FnOnce(&mut Ui, Rect)) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(width.floor().max(PILL_H), TILE_H), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| {
        if on { egui::WidgetInfo::selected(Role::Button, enabled, true, name) } else { egui::WidgetInfo::labeled(Role::Button, enabled, name) }
    });
    if ui.is_rect_visible(r) {
        face(ui, r, 12, &resp, on);
        draw(ui, r.shrink2(vec2(9.0, 7.0)));
    }
    resp.on_hover_text(name)
}

/// Check boxes in two columns, `(label, on)` row by row; the one clicked and its new state.
pub fn checks(ui: &mut Ui, items: &[(&str, bool)]) -> Option<(usize, bool)> {
    let w = col_w(ui, 2);
    let mut clicked = None;
    for (row, pair) in items.chunks(2).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (col, (label, on)) in pair.iter().enumerate() {
                ui.allocate_ui(vec2(w, 20.0), |ui| {
                    ui.set_width(w);
                    let mut v = *on;
                    if check(ui, &mut v, label).changed() {
                        clicked = Some((row * 2 + col, v));
                    }
                });
            }
        });
    }
    clicked
}

/// One slot of a [`strip`].
#[derive(Clone, Copy)]
pub struct Slot<'a> {
    pub pic: Pic<'a>,
    /// The text in the slot; empty for a picture alone.
    pub label: &'a str,
    /// What the slot is called (its tooltip when it shows no text).
    pub name: &'a str,
    pub on: bool,
    pub enabled: bool,
}

impl<'a> Slot<'a> {
    /// A slot with text.
    pub fn text(label: &'a str, on: bool) -> Self {
        Slot { pic: Pic::None, label, name: label, on, enabled: true }
    }

    /// A slot with a picture, named `name`.
    pub fn icon(pic: Pic<'a>, name: &'a str, on: bool) -> Self {
        Slot { pic, label: "", name, on, enabled: true }
    }
}

/// Joined slots of one width in a rounded track, `width` across; returns the slot clicked.
pub fn strip(ui: &mut Ui, id: egui::Id, width: f32, slots: &[Slot]) -> Option<usize> {
    strip_with(ui, id, width, slots, &mut |_, _| {})
}

/// [`strip`], giving `each` slot's response to the app: for a menu under the right button.
pub fn strip_with(ui: &mut Ui, id: egui::Id, width: f32, slots: &[Slot], each: &mut dyn FnMut(usize, &Response)) -> Option<usize> {
    let c = Colors::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(width.floor().max(PILL_H), PILL_H), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(14), dim(ui, c.track));
    let inner = r.shrink(2.0);
    let w = inner.width() / slots.len().max(1) as f32;
    let mut picked = None;
    for (i, s) in slots.iter().enumerate() {
        let at = Rect::from_min_size(pos2(inner.left() + w * i as f32, inner.top()), vec2(w, inner.height()));
        let live = ui.is_enabled() && s.enabled;
        let resp = ui.interact(at, id.with(i), if live { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, live, s.on, s.name));
        let line = if s.on || (live && (resp.hovered() || resp.has_focus())) { c.gold_border } else { Color32::TRANSPARENT };
        let fill = if s.on || (live && resp.is_pointer_button_down_on()) { c.gold } else { Color32::TRANSPARENT };
        ui.painter().rect(at, CornerRadius::same(12), dim(ui, fill), Stroke::new(1.0, dim(ui, line)), StrokeKind::Inside);
        let fade = |k: Color32| if live { k } else { k.gamma_multiply(0.5) };
        if s.label.is_empty() {
            s.pic.paint(ui, Rect::from_center_size(at.center(), vec2(16.0, 16.0)), fade(c.icon));
        } else {
            text_in(ui, at.shrink2(vec2(4.0, 0.0)), s.label, 11.5, fade(c.text), s.on, true);
        }
        let resp = if s.label.is_empty() || s.label != s.name { resp.on_hover_text(s.name) } else { resp };
        each(i, &resp);
        if resp.clicked() {
            picked = Some(i);
        }
    }
    picked
}

/// A line or more of the pane's own text, at the size of its controls.
pub fn text(ui: &mut Ui, text: &str) -> Response {
    let c = Colors::of(ui);
    let (font, ink) = (crate::word_wrap::body(ui, 12.0), dim(ui, c.text));
    crate::word_wrap::plain(ui, text, font, ink)
}

/// A label and its field on one line: the label in a column of one width, the field across the
/// rest. `add` gets the label's id (to name the field for assistive technology) and the field's
/// width.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui, egui::Id, f32) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let c = Colors::of(ui);
        let size = fit_size(ui, label, 12.0, LABEL_W);
        let (r, _) = ui.allocate_exact_size(vec2(LABEL_W, FIELD_H), Sense::hover());
        let text = egui::Label::new(egui::RichText::new(label).size(size).color(dim(ui, c.muted))).selectable(false).truncate();
        // A child of its own, so a short label leaves the fields of all rows in one line.
        let label = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center))).add(text);
        ui.add_space(LABEL_GAP);
        let w = ui.available_width().floor().max(40.0);
        add(ui, label.id, w)
    })
    .inner
}

/// A field that opens a list or a palette: a round swatch, a line or a text, and a chevron.
#[derive(Clone, Copy)]
pub struct Field<'a> {
    text: &'a str,
    name: &'a str,
    swatch: Option<Option<Color32>>,
    line: Option<LineLook>,
    width: Option<f32>,
}

impl<'a> Field<'a> {
    /// A field showing `text`, called `name`.
    pub fn new(name: &'a str, text: &'a str) -> Self {
        Field { text, name, swatch: None, line: None, width: None }
    }

    /// A colour field: the colour as a round dot before the text, `None` as an empty dot with a
    /// line across it.
    pub fn swatch(mut self, color: Option<Color32>) -> Self {
        self.swatch = Some(color);
        self
    }

    /// Shows this line instead of the text (the text still names it for a pointer).
    pub fn line(mut self, look: Option<LineLook>) -> Self {
        self.line = look;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let w = self.width.unwrap_or_else(|| ui.available_width()).floor().max(FIELD_H);
        let (r, resp) = ui.allocate_exact_size(vec2(w, FIELD_H), Sense::click());
        let (enabled, name, text) = (ui.is_enabled(), self.name, self.text);
        resp.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(Role::ComboBox, enabled, name);
            info.current_text_value = Some(text.to_string());
            info
        });
        if !ui.is_rect_visible(r) {
            return resp;
        }
        let c = Colors::of(ui);
        face(ui, r, 13, &resp, false);
        let mut left = r.left() + 10.0;
        let right = r.right() - 20.0;
        if let Some(color) = self.swatch {
            crate::swatch::dot(ui, Rect::from_center_size(pos2(left + 7.0, r.center().y), vec2(15.0, 15.0)), color);
            left += 20.0;
        }
        let mut cut = false;
        match self.line {
            Some(look) => crate::line_style::paint(ui.painter(), left, right - 4.0, r.center().y, look, dim(ui, c.text)),
            None => {
                cut = text_in(ui, Rect::from_min_max(pos2(left, r.top()), pos2(right, r.bottom())), self.text, 12.0, dim(ui, c.text), false, false)
            }
        }
        chevron(ui, pos2(r.right() - 13.0, r.center().y));
        if cut || self.line.is_some() { resp.on_hover_text(self.text) } else { resp }
    }
}

/// One choice of [`choose`].
#[derive(Clone, Copy)]
pub struct Choice<'a, T> {
    pub value: T,
    pub name: &'a str,
    pub line: Option<LineLook>,
}

impl<'a, T> Choice<'a, T> {
    pub fn new(value: T, name: &'a str) -> Self {
        Choice { value, name, line: None }
    }
}

/// A field `width` across that opens a list of `items` and shows the `current` one (`other` when
/// none matches). Returns the field's response and the value picked this frame.
pub fn choose<T: PartialEq + Copy>(
    ui: &mut Ui,
    name: &str,
    width: f32,
    current: Option<T>,
    other: &str,
    items: &[Choice<T>],
) -> (Response, Option<T>) {
    let now = items.iter().find(|i| Some(i.value) == current);
    let resp = Field::new(name, now.map_or(other, |i| i.name)).line(now.and_then(|i| i.line)).width(width).show(ui);
    let mut picked = None;
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(width.max(120.0));
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for i in items {
                if list_row(ui, i.name, i.line, Some(i.value) == current).clicked() {
                    picked = Some(i.value);
                    ui.close();
                }
            }
        });
    });
    (resp, picked)
}

/// Paints the picture `tex` as large as fits in the middle of `r`, in its own shape and colours, and
/// returns where.
pub fn picture(ui: &Ui, r: Rect, tex: &egui::TextureHandle) -> Rect {
    let size = tex.size_vec2();
    let k = (r.width() / size.x.max(1.0)).min(r.height() / size.y.max(1.0));
    let at = Rect::from_center_size(r.center(), size * k);
    ui.painter().image(tex.id(), at, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
    at
}

/// The narrowest a menu gets, where the app doesn't set a width for it.
pub const MENU_MIN_W: f32 = 120.0;

/// The width of a menu's row that needs `need`: the menu's whole width. A menu measures its rows as
/// it opens, in the 600 points egui offers it: taking all there is then would keep it that wide.
pub fn menu_row_w(ui: &Ui, need: f32) -> f32 {
    let room = ui.available_width();
    if !ui.is_sizing_pass() {
        return room.max(need);
    }
    // Something in the menu already, or a least width the app set, is what the row has to match.
    let least = if ui.min_rect().width() < 1.0 { MENU_MIN_W } else { 0.0 };
    need.max(least.min(room))
}

/// A row of an open list: a line or a name across its width, gold while it is the current one.
pub fn list_row(ui: &mut Ui, name: &str, line: Option<LineLook>, on: bool) -> Response {
    let c = Colors::of(ui);
    let wide = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(12.0), c.text).size().x;
    let need = if line.is_some() { 0.0 } else { wide + 20.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(menu_row_w(ui, need), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, name));
    if on || resp.hovered() || resp.has_focus() {
        let line = if on { c.gold_border } else { c.border };
        let fill = if on { c.gold } else { c.track };
        ui.painter().rect(r, CornerRadius::same(8), fill, Stroke::new(1.0, line), StrokeKind::Inside);
    }
    match line {
        Some(look) => {
            crate::line_style::paint(ui.painter(), r.left() + 10.0, r.right() - 10.0, r.center().y, look, c.text);
            resp.on_hover_text(name)
        }
        None => {
            text_in(ui, r.shrink2(vec2(10.0, 0.0)), name, 12.0, c.text, on, false);
            resp
        }
    }
}

/// A row of a list in a pane: a name, and a muted `sample` of it at the right end, cut short where
/// they don't both fit. Gold while it is the current one.
pub fn sample_row(ui: &mut Ui, name: &str, sample: &str, on: bool) -> Response {
    let c = Colors::of(ui);
    let width = if ui.is_sizing_pass() {
        let wide = |text: &str, size: f32| ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), c.text).size().x;
        // The name gets six tenths of the row at most (below).
        menu_row_w(ui, (wide(name, 12.0) + wide(sample, 11.5) + 34.0).max(wide(name, 12.0) / 0.6 + 21.0)).ceil()
    } else {
        ui.available_width().floor()
    };
    let (r, resp) = ui.allocate_exact_size(vec2(width, FIELD_H), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, enabled, on, name));
    if on || (enabled && (resp.hovered() || resp.has_focus())) {
        let (fill, line) = if on { (c.gold, c.gold_border) } else { (c.track, c.border) };
        ui.painter().rect(r, CornerRadius::same(13), dim(ui, fill), Stroke::new(1.0, dim(ui, line)), StrokeKind::Inside);
    }
    let inner = r.shrink2(vec2(10.0, 0.0));
    let name_w = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(12.0), c.text).size().x.min(inner.width() * 0.6);
    text_in(ui, Rect::from_min_max(inner.min, pos2(inner.left() + name_w + 2.0, inner.bottom())), name, 12.0, dim(ui, c.text), on, false);
    let room = (inner.width() - name_w - 12.0).max(1.0);
    let ink = dim(ui, if on { c.text } else { c.muted });
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(room),
        ..egui::text::LayoutJob::simple_singleline(sample.to_string(), FontId::proportional(11.5), ink)
    };
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(inner.right() - g.size().x, inner.center().y - g.size().y / 2.0), g, ink);
    resp
}

/// A row of an open menu: a picture (none leaves its place empty) before a name, gold while it is
/// the current one.
pub fn menu_item(ui: &mut Ui, pic: Pic, name: &str, on: bool) -> Response {
    let c = Colors::of(ui);
    let wide = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(12.0), c.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(menu_row_w(ui, wide + 44.0), 26.0), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, enabled, on, name));
    if on || (enabled && (resp.hovered() || resp.has_focus())) {
        let (fill, line) = if on { (c.gold, c.gold_border) } else { (c.track, c.border) };
        ui.painter().rect(r, CornerRadius::same(8), dim(ui, fill), Stroke::new(1.0, dim(ui, line)), StrokeKind::Inside);
    }
    pic.paint(ui, Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(18.0, 18.0)), dim(ui, c.icon));
    text_in(ui, Rect::from_min_max(pos2(r.left() + 34.0, r.top()), pos2(r.right() - 8.0, r.bottom())), name, 12.0, dim(ui, c.text), on, false);
    resp
}

/// A pill `width` across that shows a set of colours as a row of circles; `name` is its tooltip and
/// accessible name.
pub fn colors_pill(ui: &mut Ui, width: f32, name: &str, colors: &[Color32], on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(width.floor().max(PILL_H), PILL_H), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, enabled, on, name));
    if ui.is_rect_visible(r) {
        face(ui, r, 14, &resp, on);
        crate::swatch::dots(ui, r.shrink2(vec2(8.0, 7.0)), colors);
    }
    resp.on_hover_text(name)
}

/// A check box with its name; a click flips `value` (the response is then `changed`).
pub fn check(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let mut resp = check_mixed(ui, Some(*value), label);
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    resp
}

/// [`check`] for several things at once: `None` is a dash, some on and some off. The caller acts on
/// the click (a mixed box usually turns everything on).
pub fn check_mixed(ui: &mut Ui, value: Option<bool>, label: &str) -> Response {
    let (r, resp) = mark(ui, label);
    let (on, enabled) = (value != Some(false), ui.is_enabled());
    resp.widget_info(|| match value {
        Some(on) => egui::WidgetInfo::selected(crate::compat::CHECK_BOX, enabled, on, label),
        None => egui::WidgetInfo::labeled(crate::compat::CHECK_BOX, enabled, label),
    });
    let c = Colors::of(ui);
    let hot = on || (enabled && (resp.hovered() || resp.has_focus()));
    let line = Stroke::new(1.0, dim(ui, if hot { c.gold_border } else { c.border }));
    ui.painter().rect(r, CornerRadius::same(4), dim(ui, if on { c.gold } else { c.surface }), line, StrokeKind::Inside);
    let at = r.center();
    let shape = match value {
        Some(true) => vec![at + vec2(-3.6, 0.2), at + vec2(-1.0, 2.8), at + vec2(3.8, -2.8)],
        Some(false) => return resp,
        None => vec![at + vec2(-3.6, 0.0), at + vec2(3.6, 0.0)],
    };
    ui.painter().add(egui::Shape::line(shape, Stroke::new(1.6, dim(ui, c.text))));
    resp
}

/// One of several choices, of which one is on.
pub fn radio(ui: &mut Ui, on: bool, label: &str) -> Response {
    let (r, resp) = mark(ui, label);
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::RadioButton, enabled, on, label));
    let c = Colors::of(ui);
    let hot = enabled && (resp.hovered() || resp.has_focus());
    let line = if on || hot { c.gold_border } else { c.border };
    ui.painter().circle(r.center(), 7.0, dim(ui, c.surface), Stroke::new(1.0, dim(ui, line)));
    if on {
        ui.painter().circle_stroke(r.center(), 5.0, Stroke::new(4.0, dim(ui, c.gold_border)));
    }
    resp
}

/// The place of a check box or radio button and its name beside it, wrapped to the pane.
fn mark(ui: &mut Ui, label: &str) -> (Rect, Response) {
    let c = Colors::of(ui);
    let room = (ui.available_width() - 22.0).max(20.0);
    let font = FontId::proportional(12.0);
    let lines = crate::word_wrap::lines(ui, label, &font, room).into_owned();
    let galley = ui.painter().layout(lines, font, dim(ui, c.text), room);
    let h = galley.size().y.max(20.0);
    let (all, resp) = ui.allocate_exact_size(vec2(22.0 + galley.size().x, h), Sense::click());
    let first = galley.rows.first().map_or(h, |r| r.height());
    let top = all.center().y - galley.size().y / 2.0;
    let mark = Rect::from_center_size(pos2(all.left() + 7.5, top + first / 2.0), vec2(15.0, 15.0));
    ui.painter().galley(pos2(all.left() + 22.0, top), galley, c.text);
    (mark, resp)
}

/// Small muted text over a group of controls.
pub fn caption(ui: &mut Ui, text: &str) -> Response {
    let c = Colors::of(ui);
    ui.add(egui::Label::new(egui::RichText::new(text).size(11.0).color(dim(ui, c.muted))).selectable(false))
}

/// The face of a number box `width` across, with ▲▼ inside its right edge. `add` draws the text
/// box, whose id is `text`, in the width it is given. Returns what `add` did and the steps
/// clicked: 1, -1 or 0. `names` are the arrows' names.
pub fn number_shell<R>(ui: &mut Ui, width: f32, text: egui::Id, names: [&str; 2], add: impl FnOnce(&mut Ui, f32) -> R) -> (R, f64) {
    let (r, back) = ui.allocate_exact_size(vec2(width.floor().max(40.0), FIELD_H), Sense::hover());
    let c = Colors::of(ui);
    let live = ui.is_enabled();
    let base = back.id;
    let arrows = Rect::from_min_max(pos2(r.right() - 20.0, r.top() + 2.0), pos2(r.right() - 5.0, r.bottom() - 2.0));
    let face_at = ui.painter().add(egui::Shape::Noop);
    let inner = Rect::from_min_max(pos2(r.left() + 10.0, r.top()), pos2(arrows.left(), r.bottom()));
    // A child of its own: what comes next on the line starts after the box, not after its text.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.visuals_mut().override_text_color = Some(dim_with(live, c.text));
    let out = add(&mut child, inner.width());
    let mut step = 0.0;
    for (up, name) in [(true, names[0]), (false, names[1])] {
        let half = if up {
            Rect::from_min_max(arrows.min, pos2(arrows.right(), arrows.center().y))
        } else {
            Rect::from_min_max(pos2(arrows.left(), arrows.center().y), arrows.max)
        };
        let resp = ui.interact(half, base.with(("step", up)), if live { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, name));
        let ink = dim(ui, if live && resp.hovered() { c.text } else { c.muted });
        let at = half.center();
        let k = if up { 1.0 } else { -1.0 };
        let tri = vec![at + vec2(-3.5, 1.6 * k), at + vec2(3.5, 1.6 * k), at + vec2(0.0, -2.2 * k)];
        ui.painter().add(egui::Shape::convex_polygon(tri, ink, Stroke::NONE));
        if resp.clicked() {
            step += if up { 1.0 } else { -1.0 };
        }
    }
    ui.painter().set(face_at, shell_face(ui, r, text));
    (out, step)
}

/// The rounded box behind a text being typed in, gold while it is under the pointer or typed in.
fn shell_face(ui: &Ui, r: Rect, text: egui::Id) -> egui::Shape {
    let c = Colors::of(ui);
    let hot = ui.is_enabled() && (ui.rect_contains_pointer(r) || ui.memory(|m| m.has_focus(text)));
    let line = if hot { c.gold_border } else { c.border };
    egui::Shape::Rect(egui::epaint::RectShape::new(
        r,
        CornerRadius::same(13),
        dim(ui, c.surface),
        Stroke::new(1.0, dim(ui, line)),
        StrokeKind::Inside,
    ))
}

/// A one-line text box of the panes, `width` wide, called `name`: a rounded box around `text`,
/// with `hint` while it is empty. The response is the text's, whose id is `id`.
pub fn text_box(ui: &mut Ui, id: egui::Id, name: &str, hint: &str, text: &mut String, width: f32) -> Response {
    one_line(ui, id, [name, hint], text, width, false, 0.0)
}

/// [`text_box`] for a password: what is typed shows as dots, here and to assistive technology.
pub fn password_box(ui: &mut Ui, id: egui::Id, name: &str, text: &mut String, width: f32) -> Response {
    one_line(ui, id, [name, ""], text, width, true, 0.0)
}

/// [`text_box`] across the pane with a magnifying glass before the text, which says `hint`.
pub fn search_box(ui: &mut Ui, id: egui::Id, hint: &str, text: &mut String) -> Response {
    let w = ui.available_width();
    let resp = one_line(ui, id, [hint, hint], text, w, false, 18.0);
    let c = Colors::of(ui);
    let at = pos2(resp.rect.left() - 11.0, resp.rect.center().y);
    crate::paint_named(ui.painter(), Rect::from_center_size(at, vec2(14.0, 14.0)), "search", dim(ui, c.muted), false, false);
    resp
}

fn one_line(ui: &mut Ui, id: egui::Id, [name, hint]: [&str; 2], text: &mut String, width: f32, secret: bool, set_in: f32) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(width.floor().max(40.0), FIELD_H), Sense::hover());
    let c = Colors::of(ui);
    ui.painter().add(shell_face(ui, r, id));
    let edit = egui::TextEdit::singleline(text).id(id).frame(egui::Frame::NONE).margin(egui::Margin::ZERO);
    let edit = edit.hint_text(hint).text_color(dim(ui, c.text)).font(FontId::proportional(12.5)).password(secret);
    let live = ui.is_enabled();
    let mut inner = r.shrink2(vec2(10.0, 3.0));
    inner.min.x += set_in;
    let resp = ui.put(inner, crate::compat::centred(edit));
    resp.widget_info(|| {
        let shown = if secret { "•".repeat(text.chars().count()) } else { text.clone() };
        let mut info = egui::WidgetInfo::text_edit(live, shown.as_str(), shown.as_str(), hint);
        info.label = Some(name.to_string());
        info
    });
    resp
}

/// A text box of several lines, as wide as there is room, called `name`: at least `rows` lines, and
/// taller as the text grows. The response is the text's, whose id is `id`.
pub fn text_area(ui: &mut Ui, id: egui::Id, name: &str, hint: &str, text: &mut String, rows: usize) -> Response {
    text_area_in(ui, id, [name, hint], text, rows, FontId::proportional(12.5))
}

/// [`text_area`] in a font of the caller's, for a box drawn on a page at its zoom.
pub fn text_area_in(ui: &mut Ui, id: egui::Id, [name, hint]: [&str; 2], text: &mut String, rows: usize, font: FontId) -> Response {
    let c = Colors::of(ui);
    let back = ui.painter().add(egui::Shape::Noop);
    let live = ui.is_enabled();
    let shown = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
        let edit = egui::TextEdit::multiline(text).id(id).frame(egui::Frame::NONE).margin(egui::Margin::ZERO);
        let edit = edit.hint_text(hint).text_color(dim(ui, c.text)).font(font);
        ui.add(edit.desired_rows(rows).desired_width(f32::INFINITY))
    });
    let resp = shown.inner;
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(live, text.as_str(), text.as_str(), hint);
        info.label = Some(name.to_string());
        info
    });
    // The line above names a text box, which reads as one of a single line.
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_role(egui::accesskit::Role::MultilineTextInput));
    ui.painter().set(back, shell_face(ui, shown.response.rect, id));
    resp
}

fn dim_with(live: bool, c: Color32) -> Color32 {
    if live { c } else { c.gamma_multiply(0.5) }
}

/// The gold line on top of a locked object's pane: a padlock, `text` and an `unlock` pill.
/// Returns whether the pill was clicked.
pub fn lock_banner(ui: &mut Ui, text: &str, unlock: &str) -> bool {
    let c = Colors::of(ui);
    let wide = ui.painter().layout_no_wrap(unlock.to_string(), FontId::proportional(12.0), c.text).size().x;
    let mut clicked = false;
    egui::Frame::new().fill(c.gold).stroke(Stroke::new(1.0, c.gold_border)).corner_radius(10.0).inner_margin(egui::Margin::symmetric(8, 5)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                crate::paint_named(ui.painter(), r, "lock", c.text, true, false);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked = Pill::new(unlock).centred().width(wide + 22.0).show(ui).clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let font = crate::word_wrap::body(ui, 11.5);
                        crate::word_wrap::label(ui, text, font, c.text);
                    });
                });
            });
        },
    );
    ui.add_space(4.0);
    clicked
}

#[cfg(test)]
#[path = "kit_tests.rs"]
mod tests;

/// The everyday name of `c`, in Thai or English, for a colour field ("Blue", "Light green").
pub fn color_name(c: Color32, thai: bool) -> &'static str {
    let [r, g, b, _] = c.to_srgba_unmultiplied().map(f32::from);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, spread) = ((max + min) / 510.0, max - min);
    let names = if spread < 18.0 {
        match light {
            l if l > 0.96 => ("White", "ขาว"),
            l if l > 0.7 => ("Light gray", "เทาอ่อน"),
            l if l > 0.35 => ("Gray", "เทา"),
            l if l > 0.12 => ("Dark gray", "เทาเข้ม"),
            _ => ("Black", "ดำ"),
        }
    } else {
        let hue = if max == r {
            ((g - b) / spread).rem_euclid(6.0)
        } else if max == g {
            (b - r) / spread + 2.0
        } else {
            (r - g) / spread + 4.0
        } * 60.0;
        let shades = match hue {
            h if !(15.0..345.0).contains(&h) => [("Light red", "แดงอ่อน"), ("Red", "แดง"), ("Dark red", "แดงเข้ม")],
            h if h < 42.0 => [("Light orange", "ส้มอ่อน"), ("Orange", "ส้ม"), ("Brown", "น้ำตาล")],
            h if h < 70.0 => [("Light yellow", "เหลืองอ่อน"), ("Yellow", "เหลือง"), ("Dark yellow", "เหลืองเข้ม")],
            h if h < 160.0 => [("Light green", "เขียวอ่อน"), ("Green", "เขียว"), ("Dark green", "เขียวเข้ม")],
            h if h < 200.0 => [("Light teal", "เขียวอมฟ้าอ่อน"), ("Teal", "เขียวอมฟ้า"), ("Dark teal", "เขียวอมฟ้าเข้ม")],
            h if h < 255.0 => [("Light blue", "ฟ้า"), ("Blue", "น้ำเงิน"), ("Dark blue", "น้ำเงินเข้ม")],
            h if h < 295.0 => [("Light purple", "ม่วงอ่อน"), ("Purple", "ม่วง"), ("Dark purple", "ม่วงเข้ม")],
            _ => [("Light pink", "ชมพูอ่อน"), ("Pink", "ชมพู"), ("Dark pink", "ชมพูเข้ม")],
        };
        shades[if light > 0.72 {
            0
        } else if light > 0.3 {
            1
        } else {
            2
        }]
    };
    if thai { names.1 } else { names.0 }
}
