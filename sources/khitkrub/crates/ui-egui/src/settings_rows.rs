//! The settings rows of File › Options (OPTS.1, owner 2026-12-07, after Windows 11 Settings and
//! Chrome Settings): each setting is one row, its name and a one-line description on the left and
//! its control on the right; rows sit in rounded cards under a heading with KhianKrub's gold bar (copied from KhianKrub's settings_rows.rs, OPTS.1);
//! sub-settings fold under an expander row.
//!
//! The same code draws a pane and searches it. While a search runs ([`set_search`]), a group is
//! first run without drawing to see whether any of its rows match; only matching rows are drawn,
//! under the pane's name and the group's.

use std::cell::RefCell;

use egui::{Align, Color32, Galley, Layout, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use krub_icons::word_wrap::lines;
use std::sync::Arc;

use crate::SheetApp as WordApp;
use crate::theme::{self, Tokens};

fn regular(size: f32) -> egui::FontId {
    theme::ui_font(size)
}

fn semibold(size: f32) -> egui::FontId {
    theme::ui_bold(size)
}

/// `text` in the language the frame is drawn in.
fn tr<'a>(ui: &Ui, text: &'a str) -> &'a str {
    crate::i18n::current(ui.ctx()).tr(text)
}

/// KhianKrub's settings colours, taken from KhitKrub's tokens.
struct Ink {
    dark: bool,
    text: Color32,
    text_dim: Color32,
    text_disabled: Color32,
    panel: Color32,
    border: Color32,
    input: Color32,
    hover: Color32,
    accent: Color32,
    on_accent: Color32,
    /// Text on a pale accent tint (the document badge).
    accent_text: Color32,
}

impl Ink {
    fn get(ctx: &egui::Context) -> Self {
        let t = Tokens::get(ctx);
        Ink {
            dark: t.dark,
            text: t.text,
            text_dim: t.text_dim,
            text_disabled: t.text_disabled,
            // The card a shade off the page, as KhianKrub's.
            panel: if t.dark { Color32::from_rgb(0x26, 0x26, 0x26) } else { Color32::from_rgb(0xFA, 0xFA, 0xFA) },
            border: if t.dark { Color32::from_rgb(0x3A, 0x3A, 0x3A) } else { Color32::from_rgb(0xE1, 0xE1, 0xE1) },
            input: t.input_bg,
            hover: t.hover,
            accent: t.accent,
            on_accent: t.on_accent,
            accent_text: t.accent_dark,
        }
    }
}

/// The gold bar before a heading and the navy of its title (KhianKrub's band colours, as the
/// side panel's section titles).
const HEADING_GOLD: Color32 = Color32::from_rgb(0xF2, 0xB7, 0x05);
const HEADING_NAVY: Color32 = Color32::from_rgb(0x16, 0x2A, 0x63);
const PAD_X: f32 = 14.0;
const PAD_Y: f32 = 7.0;
const SUB_INDENT: f32 = 24.0;
const ROW_MIN_H: f32 = 46.0;
const SUB_MIN_H: f32 = 40.0;
const GAP: f32 = 16.0;
/// The narrowest the name and description may get beside the control before it moves under them.
const MIN_TEXT_W: f32 = 160.0;
const STACK_GAP: f32 = 6.0;
/// The height kept for a control under the text (a list box, a field, buttons).
const STACK_CTL_H: f32 = 26.0;

struct Search {
    /// Lower-case query.
    query: String,
    /// The translated name of the pane being searched, put before each group's heading.
    pane: String,
    /// Rows drawn so far.
    hits: usize,
}

thread_local! {
    static SEARCH: RefCell<Option<Search>> = const { RefCell::new(None) };
    /// The name node of the row whose control is being added (see [`row_name`]).
    static ROW_NAME: std::cell::Cell<Option<egui::Id>> = const { std::cell::Cell::new(None) };
}

/// The id of the row's name, while its control is added: a list or field there passes it to
/// `labelled_by`, so assistive technology (and the tests) find it by the row's title.
pub fn row_name() -> egui::Id {
    ROW_NAME.get().unwrap_or(egui::Id::NULL)
}

/// Start (`Some`) or end (`None`) a search for `query` in the pane named `pane`.
pub fn set_search(query: Option<(&str, &str)>) {
    SEARCH.with(|s| {
        let hits = s.borrow().as_ref().map_or(0, |s| s.hits);
        *s.borrow_mut() = query.map(|(q, pane)| Search { query: q.trim().to_lowercase(), pane: pane.to_string(), hits });
    });
}

/// Rows that matched since the search started.
pub fn search_hits() -> usize {
    SEARCH.with(|s| s.borrow().as_ref().map_or(0, |s| s.hits))
}

/// Forget the hit count before a new search.
pub fn reset_search() {
    SEARCH.with(|s| *s.borrow_mut() = None);
}

fn query() -> Option<String> {
    SEARCH.with(|s| s.borrow().as_ref().map(|s| s.query.clone()))
}

fn matches(q: &str, title: &str, desc: &str) -> bool {
    q.is_empty() || title.to_lowercase().contains(q) || desc.to_lowercase().contains(q)
}

/// A heading with the gold bar.
pub fn heading(ui: &mut Ui, title: &str) {
    let t = Ink::get(ui.ctx());
    ui.add_space(14.0);
    let ink = if t.dark { t.text } else { HEADING_NAVY };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(1.0), 22.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(3.0, 18.0)), 1.0, HEADING_GOLD);
    let size = ui.painter().layout_no_wrap(title.to_string(), semibold(15.0), ink).size();
    let w = size.x.min(rect.width() - 11.0).max(1.0);
    let at = Rect::from_min_size(pos2(rect.left() + 11.0, rect.center().y - size.y / 2.0), vec2(w, size.y));
    let label = egui::Label::new(egui::RichText::new(title).font(semibold(15.0)).color(ink)).selectable(false).truncate();
    ui.put(at, label);
    ui.add_space(6.0);
}

/// A group: `title` above a card of rows that `body` adds. `badge` is a small tag after the title
/// (the document's name for its own settings).
pub fn group(ui: &mut Ui, app: &mut WordApp, title: &str, badge: Option<&str>, mut body: impl FnMut(&mut Rows, &mut WordApp)) {
    let q = query();
    if let Some(q) = &q {
        let mut probe = Rows { ui: None, query: Some(q.clone()), first: true, sub: false, hits: 0 };
        body(&mut probe, app);
        if probe.hits == 0 {
            return;
        }
    }
    let shown = match (&q, SEARCH.with(|s| s.borrow().as_ref().map(|s| s.pane.clone()))) {
        (Some(_), Some(pane)) => format!("{pane} › {title}"),
        _ => title.to_string(),
    };
    heading_with_badge(ui, &shown, badge);
    let t = Ink::get(ui.ctx());
    let hits = egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut rows = Rows { ui: Some(ui), query: q.clone(), first: true, sub: false, hits: 0 };
            body(&mut rows, app);
            rows.hits
        })
        .inner;
    if q.is_some() {
        SEARCH.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.hits += hits;
            }
        });
    }
}

fn heading_with_badge(ui: &mut Ui, title: &str, badge: Option<&str>) {
    let Some(badge) = badge else {
        heading(ui, title);
        return;
    };
    let t = Ink::get(ui.ctx());
    let before = ui.cursor().min;
    heading(ui, title);
    let ink = if t.dark { t.text } else { HEADING_NAVY };
    let w = ui.painter().layout_no_wrap(title.to_string(), semibold(15.0), ink).size().x;
    let galley = ui.painter().layout_no_wrap(badge.to_string(), regular(12.0), t.accent_text);
    let at = pos2(before.x + 11.0 + w + 10.0, before.y + 14.0 + 11.0 - galley.size().y / 2.0 - 2.0);
    let pill = Rect::from_min_size(at, galley.size() + vec2(16.0, 4.0));
    // In a narrow window a name that doesn't fit is left out rather than run past the card.
    if pill.right() > ui.max_rect().right() {
        return;
    }
    ui.painter().rect_filled(pill, pill.height() / 2.0, t.accent.gamma_multiply(0.14));
    ui.painter().galley(at + vec2(8.0, 2.0), galley, t.accent_text);
}

/// The rows of one card.
pub struct Rows<'u> {
    /// None while probing a search.
    ui: Option<&'u mut Ui>,
    query: Option<String>,
    first: bool,
    /// Rows added now are sub-rows of an expander.
    sub: bool,
    hits: usize,
}

impl Rows<'_> {
    /// A row: the name (and a quiet description under it) on the left, `control` on the right.
    /// `control` is laid out right to left, so add its widgets from the right end.
    pub fn row(&mut self, app: &mut WordApp, title: &str, desc: &str, control: impl FnOnce(&mut Ui, &mut WordApp)) {
        self.row_named(app, title, desc, true, control);
    }

    /// A row; `named` gives assistive technology the row's name (off when its control already
    /// carries it, as a switch does).
    pub fn row_named(&mut self, app: &mut WordApp, title: &str, desc: &str, named: bool, control: impl FnOnce(&mut Ui, &mut WordApp)) {
        if let Some(q) = &self.query
            && !matches(q, title, desc)
        {
            return;
        }
        self.hits += 1;
        if let Some(ui) = self.ui.as_deref_mut() {
            draw_row(ui, self.first, self.sub, title, desc, if named { Fold::Named } else { Fold::Plain }, |ui| control(ui, app));
            self.first = false;
        }
    }

    /// An on/off row; `change` runs with the new value when the switch is flipped.
    pub fn switch(&mut self, app: &mut WordApp, title: &str, desc: &str, on: bool, change: impl FnOnce(&mut WordApp, bool)) {
        self.switch_enabled(app, title, desc, on, true, change);
    }

    /// An on/off row that can be greyed out.
    pub fn switch_enabled(&mut self, app: &mut WordApp, title: &str, desc: &str, on: bool, enabled: bool, change: impl FnOnce(&mut WordApp, bool)) {
        let title_owned = title.to_string();
        self.row_named(app, title, desc, false, |ui, app| {
            let mut v = on;
            if ui.add_enabled_ui(enabled, |ui| switch(ui, &mut v, &title_owned)).inner.changed() {
                change(app, v);
            }
        });
    }

    /// A row that folds `children` under it; `key` keeps it open or closed between frames.
    /// While searching, the children that match show whether it is open or not.
    #[allow(dead_code)] // KhianKrub's, kept for the first setting that folds
    pub fn expander(
        &mut self,
        app: &mut WordApp,
        key: &str,
        title: &str,
        desc: &str,
        control: impl FnOnce(&mut Ui, &mut WordApp),
        mut children: impl FnMut(&mut Rows, &mut WordApp),
    ) {
        // Which children match (all of them when not searching or when the row itself matches).
        let self_match = self.query.as_deref().is_none_or(|q| matches(q, title, desc));
        let child_query = if self_match { None } else { self.query.clone() };
        let mut probe = Rows { ui: None, query: child_query.clone(), first: false, sub: true, hits: 0 };
        children(&mut probe, app);
        if !self_match && probe.hits == 0 {
            return;
        }
        self.hits += 1 + if self.query.is_some() { probe.hits } else { 0 };
        let Some(ui) = self.ui.as_deref_mut() else { return };
        let id = egui::Id::unique(("options_expander", key));
        let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, false));
        let searching_children = !self_match;
        let clicked = draw_row(ui, self.first, self.sub, title, desc, Fold::Expander(open || searching_children), |ui| control(ui, app));
        self.first = false;
        if clicked {
            open = !open;
            ui.data_mut(|d| d.insert_persisted(id, open));
        }
        if open || searching_children {
            let mut rows = Rows { ui: Some(ui), query: child_query, first: false, sub: true, hits: 0 };
            children(&mut rows, app);
        }
    }

    /// Rows added by `add` are indented under the row before them.
    pub fn indented(&mut self, add: impl FnOnce(&mut Self)) {
        let was = self.sub;
        self.sub = true;
        add(self);
        self.sub = was;
    }

    /// A full-width row with the title and description stacked above `control` (for tall visual
    /// pickers such as thumbnails that should not be squeezed into the right column).
    pub fn tall_row(&mut self, app: &mut WordApp, title: &str, desc: &str, control: impl FnOnce(&mut Ui, &mut WordApp)) {
        if let Some(q) = &self.query
            && !matches(q, title, desc)
        {
            return;
        }
        self.hits += 1;
        let Some(ui) = self.ui.as_deref_mut() else { return };
        let t = Ink::get(ui.ctx());
        if !self.first {
            let y = ui.cursor().min.y;
            ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, t.border));
        }
        self.first = false;
        let left = PAD_X + if self.sub { SUB_INDENT } else { 0.0 };
        egui::Frame::NONE.inner_margin(egui::Margin { left: left as i8, right: PAD_X as i8, top: 10, bottom: 12 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            krub_icons::word_wrap::label(ui, title, semibold(13.5), t.text);
            if !desc.is_empty() {
                krub_icons::word_wrap::label(ui, desc, regular(12.0), t.text_dim);
            }
            ui.add_space(4.0);
            control(ui, app);
        });
    }

    /// The context, when drawing (None while a search probes the rows).
    pub fn ctx(&self) -> Option<egui::Context> {
        self.ui.as_deref().map(|ui| ui.ctx().clone())
    }

    /// A row that only explains something (no control).
    pub fn info(&mut self, app: &mut WordApp, title: &str, desc: &str) {
        self.row(app, title, desc, |_, _| {});
    }
}

/// What kind of row [`draw_row`] draws.
#[derive(Clone, Copy, PartialEq)]
enum Fold {
    /// A plain row whose control carries its name.
    Plain,
    /// A plain row, named for assistive technology by its title and description.
    Named,
    /// An expander, open or closed: a chevron at the right end, the row clickable.
    #[allow(dead_code)]
    Expander(bool),
}

/// Draw one row; returns true when an expander row was clicked.
fn draw_row(ui: &mut Ui, first: bool, sub: bool, title: &str, desc: &str, kind: Fold, control: impl FnOnce(&mut Ui)) -> bool {
    let fold = if let Fold::Expander(open) = kind { Some(open) } else { None };
    let t = Ink::get(ui.ctx());
    let full = ui.available_width();
    let top = ui.cursor().min;
    let left = PAD_X + if sub { SUB_INDENT } else { 0.0 };
    let id = ui.scope_id().with(("options_row", title));
    // The control's size from the last frame decides how wide the text may run. In a narrow
    // window, where the text would get less than MIN_TEXT_W beside it, the control goes under
    // the text instead of past the card's right edge.
    let measured: Option<f32> = ui.data(|d| d.get_temp(id));
    let control_w = measured.unwrap_or(180.0);
    let chevron_w = if fold.is_some() { 22.0 } else { 0.0 };
    let beside = full - left - PAD_X - control_w - chevron_w - GAP;
    // Only a measured control moves under the text, so a row's first frame never jumps.
    let stacked = measured.is_some() && beside < MIN_TEXT_W && control_w > 0.5;
    let text_w = if stacked { (full - left - PAD_X - chevron_w).max(1.0) } else { beside.max(MIN_TEXT_W) };
    let painter = ui.painter().clone();
    let title_g: Arc<Galley> = painter.layout(lines(ui, title, &regular(14.0), text_w).into_owned(), regular(14.0), t.text, text_w);
    let desc_g: Option<Arc<Galley>> =
        (!desc.is_empty()).then(|| painter.layout(lines(ui, desc, &regular(12.0), text_w).into_owned(), regular(12.0), t.text_dim, text_w));
    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 1.0);
    let min_h = if sub { SUB_MIN_H } else { ROW_MIN_H };
    let h = if stacked { text_h + 2.0 * PAD_Y + STACK_GAP + STACK_CTL_H } else { (text_h + 2.0 * PAD_Y).max(min_h) };
    let rect = Rect::from_min_size(top, vec2(full, h));
    let resp = ui.allocate_rect(rect, if fold.is_some() { Sense::click() } else { Sense::hover() });
    if sub {
        painter.rect_filled(rect.shrink(1.0), 0.0, t.input);
    }
    if fold.is_some() && resp.hovered() {
        painter.rect_filled(rect.shrink(1.0), 0.0, t.hover);
    }
    if !first {
        painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, t.border));
    }
    let text_top = if stacked { rect.top() + PAD_Y } else { rect.center().y - text_h / 2.0 };
    let mut y = text_top;
    let x = rect.left() + left;
    let title_h = title_g.size().y;
    painter.galley(pos2(x, y), title_g, t.text);
    y += title_h + 1.0;
    if let Some(g) = desc_g {
        painter.galley(pos2(x, y), g, t.text_dim);
    }
    // The title (unless the control carries it) and the description, for assistive technology.
    if kind == Fold::Named {
        let node = ui.interact(Rect::from_min_size(pos2(x, text_top), vec2(text_w, title_h)), id.with("name"), Sense::hover());
        node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
    }
    if !desc.is_empty() {
        let node =
            ui.interact(Rect::from_min_size(pos2(x, text_top + title_h), vec2(text_w, (text_h - title_h).max(1.0))), id.with("desc"), Sense::hover());
        node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, desc));
    }
    let right = rect.right() - PAD_X;
    if let Some(open) = fold {
        let c = Rect::from_center_size(pos2(right - 7.0, rect.center().y), vec2(14.0, 14.0));
        krub_icons::paint_named(&painter, c, if open { "chevron-down" } else { "chevron-right" }, t.text_dim, false, false);
        let label = tr(ui, "{name}: more settings").replace("{name}", title);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.as_str()));
    }
    let ctl_rect = if stacked {
        Rect::from_min_max(pos2(x, text_top + text_h + STACK_GAP), pos2(right - chevron_w, rect.bottom() - PAD_Y))
    } else {
        Rect::from_min_max(pos2(x + text_w.min(full) + GAP, rect.top()), pos2(right - chevron_w, rect.bottom()))
    };
    let mut child = ui.new_child(UiBuilder::new().max_rect(ctl_rect).layout(Layout::right_to_left(Align::Center)));
    child.spacing_mut().item_spacing.x = 8.0;
    ROW_NAME.set((kind == Fold::Named).then(|| id.with("name")));
    control(&mut child);
    ROW_NAME.set(None);
    let used = child.min_rect().width();
    if (used - control_w).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
    fold.is_some() && resp.clicked()
}

/// An on/off switch with its state written before it ("On"/"Off"), read by screen readers as a
/// checkbox named `label`.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let t = Ink::get(ui.ctx());
    let enabled = ui.is_enabled();
    let (r, mut resp) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, value, label));
    let k = ui.ctx().animate_bool_responsive(resp.id, value);
    let p = ui.painter();
    let track = if !enabled {
        t.text_disabled
    } else if value {
        t.accent
    } else {
        t.input
    };
    p.rect_filled(r, r.height() / 2.0, track);
    if !value {
        p.rect_stroke(r, r.height() / 2.0, Stroke::new(1.5, if enabled { t.text_dim } else { t.text_disabled }), egui::StrokeKind::Inside);
    }
    let x = egui::lerp(r.min.x + r.height() / 2.0..=r.max.x - r.height() / 2.0, k);
    let knob = if value {
        t.on_accent
    } else if enabled {
        t.text_dim
    } else {
        t.text_disabled
    };
    p.circle_filled(pos2(x, r.center().y), if value { 6.5 } else { 5.5 }, knob);
    let state = tr(ui, if value { "Options|On" } else { "Options|Off" });
    let g = p.layout_no_wrap(state.to_string(), regular(12.0), t.text_dim);
    let at = pos2(r.left() - 8.0 - g.size().x, r.center().y - g.size().y / 2.0);
    p.galley(at, g.clone(), t.text_dim);
    ui.allocate_exact_size(vec2(g.size().x + 0.0, 20.0), Sense::hover());
    resp
}
