//! The larger pieces the last panes share (side panels round 4, owner, 2026-12-23): a list's row, a
//! card, the frame of a page or slide thumbnail, a tile that shows a preview, a row with a number,
//! the title of a left panel, and the alt text of an object. Whatever is the current one is gold.
//!
//! They stand on [`crate::kit`]; an app gives the texts already translated.

use egui::text::LayoutJob;
use egui::{Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::compat::Role;
use crate::kit::{self, Colors, FIELD_H, Pic};

/// How far one level of a tree is set in.
pub const INDENT: f32 = 14.0;
/// The room for a row's fold triangle.
const FOLD_W: f32 = 16.0;

/// What happened to a [`ListRow`].
pub struct RowResponse {
    pub response: Response,
    /// Where the name is, for an app that draws it itself.
    pub text: Rect,
    /// The fold triangle was clicked (the row itself then wasn't).
    pub folded: bool,
}

/// A row across the pane: a fold triangle or an icon, a name, and a short muted text or mark at the
/// right end. Gold while it is the current one.
#[derive(Clone)]
pub struct ListRow<'a> {
    name: &'a str,
    said: Option<&'a str>,
    job: Option<LayoutJob>,
    right: &'a str,
    pic: Pic<'a>,
    fold: Option<(bool, &'a str)>,
    folds: bool,
    level: usize,
    on: bool,
    strong: bool,
    lines: usize,
}

impl<'a> ListRow<'a> {
    pub fn new(name: &'a str) -> Self {
        ListRow { name, said: None, job: None, right: "", pic: Pic::None, fold: None, folds: false, level: 0, on: false, strong: false, lines: 1 }
    }

    /// What assistive technology reads, when it isn't the name.
    pub fn said(mut self, said: &'a str) -> Self {
        self.said = Some(said);
        self
    }

    /// Shows this instead of the plain name: a name in its own style, a found word marked.
    pub fn job(mut self, job: LayoutJob) -> Self {
        self.job = Some(job);
        self
    }

    /// A short muted text at the right end: a page number, a kind.
    pub fn right(mut self, right: &'a str) -> Self {
        self.right = right;
        self
    }

    pub fn pic(mut self, pic: Pic<'a>) -> Self {
        self.pic = pic;
        self
    }

    /// The row is in a tree: with a triangle, `Some((open, what a click on it does))`, or `None`
    /// keeping its place empty.
    pub fn fold(mut self, open: Option<(bool, &'a str)>) -> Self {
        self.fold = open;
        self.folds = true;
        self
    }

    pub fn level(mut self, level: usize) -> Self {
        self.level = level;
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn strong(mut self, strong: bool) -> Self {
        self.strong = strong;
        self
    }

    /// Lets the text run over up to `lines` lines.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    pub fn show(self, ui: &mut Ui) -> RowResponse {
        let c = Colors::of(ui);
        let live = ui.is_enabled();
        let fade = |k: Color32| if live { k } else { k.gamma_multiply(0.5) };
        let width = ui.available_width().floor().max(40.0);
        // A deep tree still leaves its names some room.
        let set_in = (self.level as f32 * INDENT).min(width * 0.4);
        let mut left = 10.0 + set_in;
        if self.folds {
            left += FOLD_W - 6.0;
        }
        let pic_at = left;
        if !matches!(self.pic, Pic::None) {
            left += 22.0;
        }
        let right = (!self.right.is_empty())
            .then(|| ui.painter().layout_no_wrap(self.right.to_string(), FontId::proportional(11.0), fade(if self.on { c.text } else { c.muted })));
        let right_w = right.as_ref().map_or(0.0, |g| g.size().x + 8.0);
        let room = (width - left - 10.0 - right_w).max(20.0);
        let mut job = self.job.unwrap_or_else(|| {
            let rich = egui::RichText::new(self.name).size(12.0).color(fade(c.text));
            let rich = if self.strong || self.on { rich.strong() } else { rich };
            let text = egui::WidgetText::from(rich).into_layout_job(ui.style(), FontId::proportional(12.0).into(), egui::Align::Center);
            std::sync::Arc::unwrap_or_clone(text)
        });
        job.wrap = egui::text::TextWrapping { max_width: room, max_rows: self.lines, break_anywhere: self.lines == 1, ..Default::default() };
        let galley = ui.painter().layout_job(job);
        let (r, resp) = ui.allocate_exact_size(vec2(width, (galley.size().y + 6.0).max(FIELD_H)), Sense::click());
        let said = self.said.unwrap_or(self.name);
        resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, live, self.on, said));
        let triangle = Rect::from_center_size(pos2(r.left() + set_in + 10.0, r.center().y), vec2(FOLD_W, r.height()));
        let folded = self.fold.is_some_and(|(_, does)| {
            let t = ui.interact(triangle, resp.id.with("fold"), if live { Sense::click() } else { Sense::hover() });
            t.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, does));
            t.on_hover_text(does).clicked()
        });
        let text = Rect::from_min_size(pos2(r.left() + left, r.top()), vec2(room, r.height()));
        if ui.is_rect_visible(r) {
            if self.on || (live && (resp.hovered() || resp.has_focus())) {
                let (fill, line) = if self.on { (c.gold, c.gold_border) } else { (c.track, c.border) };
                ui.painter().rect(r, CornerRadius::same(12), fade(fill), Stroke::new(1.0, fade(line)), StrokeKind::Inside);
            }
            if let Some((open, _)) = self.fold {
                let at = Rect::from_center_size(triangle.center(), vec2(12.0, 12.0));
                crate::paint_named(ui.painter(), at, if open { "chevron-down" } else { "chevron-right" }, fade(c.muted), false, false);
            }
            self.pic.paint(ui, Rect::from_center_size(pos2(r.left() + pic_at + 8.0, r.center().y), vec2(16.0, 16.0)), fade(c.icon));
            let cut = galley.elided;
            ui.painter().galley(pos2(r.left() + left, r.center().y - galley.size().y / 2.0), galley, fade(c.text));
            if let Some(g) = right {
                ui.painter().galley(pos2(r.right() - 10.0 - g.size().x, r.center().y - g.size().y / 2.0), g, fade(c.muted));
            }
            if cut {
                return RowResponse { response: resp.on_hover_text(self.name), text, folded };
            }
        }
        RowResponse { response: resp, text, folded }
    }
}

/// A row that tells what something is and can clear it: its label, `value` in a box as tall as it
/// needs (three lines at most, all of it on hover), and at the box's end a clear button called
/// `clear`, if there is something to clear. Returns whether that was clicked.
pub fn value_row(ui: &mut Ui, label: &str, value: &str, clear: Option<&str>) -> bool {
    kit::row(ui, label, |ui, _, w| {
        let c = Colors::of(ui);
        let live = ui.is_enabled();
        let fade = |k: Color32| if live { k } else { k.gamma_multiply(0.5) };
        let ink = fade(if clear.is_some() { c.text } else { c.muted });
        let mut job = LayoutJob::simple(value.to_string(), FontId::proportional(12.0), ink, (w - 44.0).max(20.0));
        job.wrap.max_rows = 3;
        let galley = ui.painter().layout_job(job);
        let (r, resp) = ui.allocate_exact_size(vec2(w, (galley.size().y + 8.0).max(FIELD_H)), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(Role::Label, live, format!("{label}: {value}")));
        ui.painter().rect(r, CornerRadius::same(13), fade(c.surface), Stroke::new(1.0, fade(c.border)), StrokeKind::Inside);
        let cut = galley.elided;
        ui.painter().galley(pos2(r.left() + 10.0, r.center().y - galley.size().y / 2.0), galley, ink);
        let clear_id = resp.id.with("clear");
        if cut {
            resp.on_hover_text(value);
        }
        clear.is_some_and(|name| {
            let at = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(22.0, 22.0));
            let b = ui.interact(at, clear_id, Sense::click());
            b.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, name));
            if live && (b.hovered() || b.has_focus()) {
                ui.painter().rect(at, CornerRadius::same(11), c.track, Stroke::new(1.0, c.gold_border), StrokeKind::Inside);
            }
            crate::paint_named(ui.painter(), at.shrink(3.0), "clear", fade(c.icon), false, false);
            b.on_hover_text(name).clicked()
        })
    })
}

/// A rounded card, gold-edged while it is the current one, with a stripe of `bar` down its left side
/// if it has a kind. The response is the card's own, under what `add` puts in it.
pub fn card(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, on: bool, bar: Option<Color32>, add: impl FnOnce(&mut Ui)) -> Response {
    let c = Colors::of(ui);
    let back = ui.painter().add(egui::Shape::Noop);
    let stripe = ui.painter().add(egui::Shape::Noop);
    let left = if bar.is_some() { 16 } else { 10 };
    let out = ui.scope_builder(egui::UiBuilder::new().id_salt(key).sense(Sense::click()), |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin { left, right: 10, top: 8, bottom: 8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            add(ui);
        });
    });
    let r = out.response.rect;
    let line = if on || out.response.hovered() { c.gold_border } else { c.border };
    let edge = Stroke::new(if on { 2.0 } else { 1.0 }, line);
    ui.painter().set(back, egui::epaint::RectShape::new(r, CornerRadius::same(12), c.surface, edge, StrokeKind::Inside));
    if let Some(bar) = bar {
        let at = Rect::from_min_max(pos2(r.left() + 6.0, r.top() + 8.0), pos2(r.left() + 10.0, r.bottom() - 8.0));
        ui.painter().set(stripe, egui::epaint::RectShape::filled(at, CornerRadius::same(2), bar));
    }
    out.response
}

/// The colour of a card's stripe: something wrong, something to look at, or something to know, and
/// for changes something new, something gone, something different.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Bad,
    Warn,
    Info,
    Good,
}

impl Tone {
    pub fn color(self, ui: &Ui) -> Color32 {
        let (light, dark) = match self {
            Tone::Bad => ([0xC9, 0x3A, 0x3A], [0xF0, 0x7A, 0x7A]),
            Tone::Warn => ([0xE0, 0xA8, 0x00], [0xF2, 0xB7, 0x05]),
            Tone::Info => ([0x3A, 0x78, 0xC9], [0x7A, 0xB0, 0xF0]),
            Tone::Good => ([0x2E, 0x9A, 0x62], [0x62, 0xC8, 0x92]),
        };
        let [r, g, b] = if ui.visuals().dark_mode { dark } else { light };
        Color32::from_rgb(r, g, b)
    }
}

/// The frame round a page or slide thumbnail drawn at `r`: gold and thicker while it is the current
/// one, thin otherwise, gold under the pointer.
pub fn thumb_frame(ui: &Ui, r: Rect, on: bool, hovered: bool) {
    let c = Colors::of(ui);
    let edge = if on { Stroke::new(3.0, c.gold_border) } else { Stroke::new(1.0, if hovered { c.gold_border } else { c.border }) };
    ui.painter().rect_stroke(r, CornerRadius::same(3), edge, StrokeKind::Outside);
}

/// A tile that shows a preview over its name: `size` is the whole tile's; an empty `label` leaves
/// the picture all of it. `draw` fills the place it is given. `name` is what the tile is called.
pub fn preview_tile(ui: &mut Ui, size: egui::Vec2, label: &str, name: &str, on: bool, draw: impl FnOnce(&mut Ui, Rect)) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let live = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, live, on, name));
    if !ui.is_rect_visible(r) {
        return resp;
    }
    kit::face(ui, r, 10, &resp, on);
    let under = if label.is_empty() { 0.0 } else { 18.0 };
    let inner = r.shrink(5.0);
    draw(ui, Rect::from_min_max(inner.min, pos2(inner.right(), inner.bottom() - under)));
    let mut cut = false;
    if !label.is_empty() {
        let c = Colors::of(ui);
        let at = Rect::from_min_max(pos2(inner.left(), inner.bottom() - under + 2.0), inner.max);
        cut = kit::text_in(ui, at, label, 10.5, if live { c.text } else { c.muted }, on, true);
    }
    if cut || label != name { resp.on_hover_text(name) } else { resp }
}

/// The number of a [`number_row`], in the unit it is shown in.
pub struct Num<'a> {
    pub value: f64,
    pub range: std::ops::RangeInclusive<f64>,
    /// What an arrow adds or takes away.
    pub step: f64,
    /// The unit, with the space before it (" pt").
    pub unit: &'a str,
    /// The arrows' names: Increase, Decrease.
    pub steps: [&'a str; 2],
}

/// A row with a number: its label, and the shared number box with arrows. `name` is the full name
/// when `label` is short for it. Returns the new number, once, when it was changed.
pub fn number_row(ui: &mut Ui, label: &str, name: &str, n: Num) -> Option<f64> {
    kit::row(ui, label, |ui, id, w| {
        let (r, v) = number_field(ui, id, w, n, 0);
        if label != name {
            r.on_hover_text(name);
        }
        v
    })
}

/// The box of a [`number_row`], `w` across and named by `label`, for a row with more in it. An
/// arrow keeps the number's own decimals (21.75 goes to 22.75).
pub fn number_box(ui: &mut Ui, label: egui::Id, w: f32, n: Num) -> Option<f64> {
    number_field(ui, label, w, n, 2).1
}

fn number_field(ui: &mut Ui, label: egui::Id, w: f32, n: Num, decimals: usize) -> (Response, Option<f64>) {
    let mut v = n.value;
    let field = crate::num_field::NumField::new(&mut v).range(n.range).clamp_existing_to_range(false).speed(n.step).min_decimals(decimals);
    // As many decimals as the number has, two at most: "1.27 cm", "0 cm".
    let field = field.custom_formatter(|v, _| {
        let s = format!("{v:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".to_string() } else { s.to_string() }
    });
    let r = ui.add(field.suffix(n.unit).pane(w, n.steps).on_commit()).labelled_by(label);
    let changed = r.changed();
    (r, changed.then_some(v))
}

/// The title of a panel that has no list of panes to switch to: an icon and its name, and a × called
/// `close` if it can be closed here. Returns whether that was clicked.
/// `name` comes in the app's own bold face and size, as its other pane titles.
pub fn title(ui: &mut Ui, icon: &str, name: impl Into<egui::RichText>, close: Option<&str>) -> bool {
    let c = Colors::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    crate::paint_named(ui.painter(), Rect::from_center_size(pos2(r.left() + 10.0, r.center().y), vec2(18.0, 18.0)), icon, c.icon, false, false);
    let room = Rect::from_min_max(pos2(r.left() + 26.0, r.top()), pos2(r.right() - if close.is_some() { 28.0 } else { 0.0 }, r.bottom()));
    let rich = name.into().color(c.text);
    let mut line = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Center)));
    line.add(egui::Label::new(rich).selectable(false).truncate());
    close.is_some_and(|close| close_button(ui, pos2(r.right() - 12.0, r.center().y), close).clicked())
}

/// A small × with its middle at `at`, called `name`.
pub fn close_button(ui: &mut Ui, at: egui::Pos2, name: &str) -> Response {
    let c = Colors::of(ui);
    let r = Rect::from_center_size(at, vec2(22.0, 22.0));
    let id = crate::compat::scope_id(ui).with(("krub_close", name, ui.next_auto_id()));
    ui.skip_ahead_auto_ids(1);
    let resp = ui.interact(r, id, Sense::click());
    let live = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, name));
    let hot = resp.hovered() || resp.has_focus();
    if hot {
        ui.painter().rect(r, CornerRadius::same(11), c.surface, Stroke::new(1.0, c.gold_border), StrokeKind::Inside);
    }
    let ink = Stroke::new(1.4, if hot { c.text } else { c.muted });
    for (dx, dy) in [(1.0, 1.0), (1.0, -1.0)] {
        ui.painter().line_segment([at + vec2(-3.8 * dx, -3.8 * dy), at + vec2(3.8 * dx, 3.8 * dy)], ink);
    }
    resp.on_hover_text(name)
}

/// The English texts of [`alt_text`], for the apps' translation tables.
pub const ALT_NAMES: [&str; 6] = [
    "Describe what this object shows, for people who can't see it.",
    "Describe what this table shows, for people who can't see it.",
    "Alt text",
    "Title",
    "Decorative only",
    "Screen readers skip a decorative object.",
];

/// The alt text of one object, as the pane shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Alt {
    pub text: String,
    /// A table's title; `None` for an object, which has none.
    pub title: Option<String>,
    /// Marked as decorative; `None` where that can't be set.
    pub decorative: Option<bool>,
}

/// The alt text pane of the object called `key` (its text being typed is kept under it): a hint, the
/// title of a table, the text and the decorative mark. Returns the new alt text when it changed.
pub fn alt_text(ui: &mut Ui, key: egui::Id, now: &Alt, tr: &dyn Fn(&str) -> String) -> Option<Alt> {
    let mut alt = now.clone();
    kit::caption(ui, &tr(ALT_NAMES[usize::from(now.title.is_some())]));
    if let Some(title) = &mut alt.title {
        let name = tr("Title");
        kit::row(ui, &name, |ui, _, w| kit::text_box(ui, key.with("title"), &name, "", title, w));
    }
    let decorative = alt.decorative == Some(true);
    ui.add_enabled_ui(!decorative, |ui| kit::text_area(ui, key.with("text"), &tr("Alt text"), "", &mut alt.text, 5));
    if let Some(on) = &mut alt.decorative {
        kit::check(ui, on, &tr("Decorative only"));
        kit::caption(ui, &tr("Screen readers skip a decorative object."));
    }
    (alt != *now).then_some(alt)
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
