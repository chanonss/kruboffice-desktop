//! What File's floating windows are made of (owner, 2026-12-24), the same in every KrubOffice app.
//! File itself is a menu; its Settings open a panel with a tile for each category, and Print, the
//! templates and the document's information open in windows of their own. Here are the panel's
//! header (close, back and forward, every category, the title, search), the header of the other
//! windows, the tiles, and the pages walked through. The app draws the pages;
//! `krub_glass::Glass::window` is the sheet they lie on.

use egui::{Color32, CornerRadius, FontId, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::compat::Role;
use crate::kit::{self, Colors};

/// The width of the settings' first page, of the other pages, of a short one (Protect, About) and
/// of Print.
pub const SETTINGS_W: f32 = 520.0;
pub const PAGE_W: f32 = 620.0;
pub const SHORT_W: f32 = 500.0;
pub const PRINT_W: f32 = 860.0;
/// The space beside a page's content.
pub const PAD: f32 = 20.0;
/// The categories across the settings' first page.
pub const COLUMNS: usize = 4;

const TILE_H: f32 = 84.0;
const ICON: f32 = 34.0;
const TILE_GAP: f32 = 2.0;
const LINE_H: f32 = 17.0;

/// The pages walked through: where Back and Forward go. The first page is the empty string.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trail {
    here: String,
    back: Vec<String>,
    forward: Vec<String>,
}

impl Trail {
    /// The most pages remembered.
    const MOST: usize = 50;

    /// Start at `page`, with every category to go back to when it is another page.
    pub fn start(page: &str) -> Trail {
        let back = if page.is_empty() { Vec::new() } else { vec![String::new()] };
        Trail { here: page.to_string(), back, forward: Vec::new() }
    }

    /// The panel shows `page` now: a new one is remembered, and there is nothing to go forward to.
    pub fn visit(&mut self, page: &str) {
        if self.here == page {
            return;
        }
        self.back.push(std::mem::replace(&mut self.here, page.to_string()));
        if self.back.len() > Self::MOST {
            self.back.remove(0);
        }
        self.forward.clear();
    }

    pub fn here(&self) -> &str {
        &self.here
    }

    pub fn can_go(&self, forward: bool) -> bool {
        !if forward { &self.forward } else { &self.back }.is_empty()
    }

    /// The page before this one, or the one after it, which it shows from now on.
    pub fn go(&mut self, forward: bool) -> Option<&str> {
        let (from, to) = if forward { (&mut self.forward, &mut self.back) } else { (&mut self.back, &mut self.forward) };
        let page = from.pop()?;
        to.push(std::mem::replace(&mut self.here, page));
        Some(&self.here)
    }
}

/// A button of the header that was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Close,
    Back,
    Forward,
    /// Every category: the first page.
    All,
}

/// The header's words, translated, and which of its buttons do something.
pub struct Head<'a> {
    pub title: &'a str,
    /// In the empty search box.
    pub hint: &'a str,
    /// The names of the buttons: close, back, forward, all categories.
    pub names: [&'a str; 4],
    pub back: bool,
    pub forward: bool,
    /// Whether the first page shows.
    pub home: bool,
    pub font: FontId,
}

/// The id of the header's search box.
pub fn search_id() -> egui::Id {
    crate::pane_ui::id("krub_file_panel_search")
}

/// The header, across `ui` (a row of `krub_glass::HEADER_H`); `query` is what is
/// typed in its search box.
pub fn head(ui: &mut Ui, head: &Head, query: &mut String) -> Option<Press> {
    ui.spacing_mut().item_spacing.x = 9.0;
    let c = Colors::of(ui);
    let mut pressed = None;
    let mut press = |r: Response, what| {
        if r.clicked() {
            pressed = Some(what);
        }
    };
    press(round_close(ui, 14.0, head.names[0]), Press::Close);
    // Back and forward, joined in one pill.
    let (pill, _) = ui.allocate_exact_size(vec2(67.0, 32.0), Sense::hover());
    ui.painter().rect(pill, 16.0, c.surface, Stroke::new(1.0, c.border), StrokeKind::Inside);
    ui.painter().vline(pill.center().x, pill.shrink2(vec2(0.0, 8.0)).y_range(), Stroke::new(1.0, c.border));
    for (forward, live, icon, name, what) in
        [(false, head.back, "chevron-left", head.names[1], Press::Back), (true, head.forward, "chevron-right", head.names[2], Press::Forward)]
    {
        let mut half = pill;
        let mut corners = CornerRadius::same(16);
        if forward {
            half.min.x = pill.center().x + 0.5;
            (corners.nw, corners.sw) = (0, 0);
        } else {
            half.max.x = pill.center().x - 0.5;
            (corners.ne, corners.se) = (0, 0);
        }
        let resp = ui.interact(half, search_id().with(("step", forward)), if live { Sense::click() } else { Sense::hover() });
        if live && (resp.hovered() || resp.has_focus()) {
            ui.painter().rect(half, corners, c.gold, Stroke::new(1.0, c.gold_border), StrokeKind::Inside);
        }
        paint_icon(ui.painter(), half, icon, 17.0, if live { c.text } else { c.text.gamma_multiply(0.35) });
        named(&resp, live, name);
        press(if live { resp.on_hover_text(name) } else { resp }, what);
    }
    press(round(ui, "grid", 17.0, head.names[3], head.home), Press::All);

    let search_w = (ui.available_width() * 0.45).clamp(90.0, 176.0);
    let title_w = (ui.available_width() - search_w - 13.0).max(0.0);
    ui.add_space(4.0);
    name_title(&title(ui, head.title, &head.font, title_w), head.title);
    ui.scope(|ui| {
        ui.set_width(search_w);
        kit::search_box(ui, search_id(), head.hint, query);
    });
    pressed
}

/// The header of a window with one page: ✕ and its title. `true` when ✕ is pressed.
pub fn title_head(ui: &mut Ui, text: &str, close: &str, font: &FontId, named: bool) -> bool {
    ui.spacing_mut().item_spacing.x = 9.0;
    let closed = round_close(ui, 14.0, close).clicked();
    ui.add_space(4.0);
    let width = ui.available_width();
    let shown = title(ui, text, font, width);
    if named {
        name_title(&shown, text);
    }
    closed
}

/// Red close button used in every panel and dialog header.
fn round_close(ui: &mut Ui, size: f32, name: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(0xB9, 0x1C, 0x1C)
    } else if resp.hovered() {
        Color32::from_rgb(0xEF, 0x44, 0x44)
    } else {
        Color32::from_rgb(0xDC, 0x26, 0x26)
    };
    ui.painter().rect_filled(r, 16.0, fill);
    paint_icon(ui.painter(), r, "close", size, Color32::WHITE);
    named(&resp, true, name);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(name)
}

/// A round button of a header.
fn round(ui: &mut Ui, icon: &str, size: f32, name: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    kit::face(ui, r, 16, &resp, on);
    paint_icon(ui.painter(), r, icon, size, Colors::of(ui).text);
    named(&resp, true, name);
    resp.on_hover_text(name)
}

fn title(ui: &mut Ui, text: &str, font: &FontId, width: f32) -> Response {
    let ink = Colors::of(ui).text;
    let (r, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    let galley = egui::WidgetText::from(egui::RichText::new(text).font(font.clone()).color(ink)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        font.clone(),
    );
    ui.painter().galley(pos2(r.min.x, r.center().y - galley.size().y / 2.0), galley, ink);
    resp
}

fn name_title(shown: &Response, text: &str) {
    shown.widget_info(|| egui::WidgetInfo::labeled(Role::Label, true, text));
}

fn paint_icon(p: &Painter, r: Rect, icon: &str, size: f32, ink: Color32) {
    crate::tabler_colour::with_colour(p.ctx(), false, || {
        crate::paint_named(p, Rect::from_center_size(r.center(), vec2(size, size)), icon, ink, false, false)
    });
}

fn named(resp: &Response, live: bool, name: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, name));
}

/// A tile: a picture over its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub id: String,
    /// The icon's name, for the app's `paint`.
    pub icon: String,
    /// Translated.
    pub label: String,
    pub live: bool,
}

/// The icon of the page or action `id` of File, the same in every app; `None` for one of an app's own.
pub fn tile_icon(id: &str) -> Option<&'static str> {
    Some(match id {
        "new" => "fileNew",
        "template" => "documentTemplate",
        "open" => "open",
        "recent" => "recent",
        "save" => "save",
        "saveAs" => "draft",
        "print" => "print",
        "export" => "saveAs",
        "close" => "del_cell",
        "info" => "info",
        "protect" => "lock",
        "recover" => "recover",
        "commands" => "fileCommands",
        "update" => "checkUpdates",
        "settings" => "options",
        "options/save" => "fileSaving",
        _ => return id.strip_prefix("options/").map(crate::options::icon),
    })
}

/// Draws the icon of a name.
pub type Paint<'a> = &'a dyn Fn(&Painter, Rect, &str, Color32);

/// Tiles, `columns` across. Returns the one clicked.
pub fn tiles(ui: &mut Ui, tiles: &[Tile], columns: usize, paint: Paint, font: &FontId) -> Option<String> {
    let columns = columns.max(1);
    let w = (ui.available_width() / columns as f32).max(1.0);
    let mut picked = None;
    for row in tiles.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for t in row {
                if tile(ui, t, w, paint, font).clicked() {
                    picked = Some(t.id.clone());
                }
            }
        });
        ui.add_space(TILE_GAP);
    }
    picked
}

fn tile(ui: &mut Ui, tile: &Tile, width: f32, paint: Paint, font: &FontId) -> Response {
    let c = Colors::of(ui);
    let ink = if tile.live { c.text } else { c.text.gamma_multiply(0.4) };
    let room = (width - TILE_GAP - 6.0).max(1.0);
    let lines = crate::word_wrap::lines(ui, &tile.label, font, room).into_owned();
    let mut job = egui::text::LayoutJob::simple(lines, font.clone(), ink, room);
    job.halign = egui::Align::Center;
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(LINE_H));
    let name = ui.painter().layout_job(job);
    let height = (8.0 + ICON + 5.0 + name.size().y + 6.0).max(TILE_H);
    let (cell, resp) = ui.allocate_exact_size(vec2(width, height), if tile.live { Sense::click() } else { Sense::hover() });
    named(&resp, tile.live, &tile.label);
    let r = cell.shrink2(vec2(TILE_GAP / 2.0, 0.0));
    if tile.live && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect(r, 13.0, c.gold, Stroke::new(1.0, c.gold_border), StrokeKind::Inside);
    }
    let icon = Rect::from_center_size(pos2(r.center().x, r.min.y + 8.0 + ICON / 2.0), vec2(ICON, ICON));
    paint(ui.painter(), icon, &tile.icon, if tile.live { c.icon } else { ink });
    ui.painter().galley(pos2(r.center().x, icon.max.y + 5.0), name, ink);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_walk_the_pages() {
        let mut t = Trail::start("");
        assert!(!t.can_go(false) && !t.can_go(true));
        t.visit("new");
        t.visit("new");
        t.visit("open");
        assert_eq!(t.go(false), Some("new"));
        assert_eq!(t.go(false), Some(""));
        assert_eq!(t.go(false), None);
        assert_eq!(t.go(true), Some("new"));
        assert!(t.can_go(true));
        t.visit("print");
        assert!(!t.can_go(true), "a new page ends the way forward");
        assert_eq!(t.go(false), Some("new"));
        assert_eq!(t.here(), "new");
        // Opened straight on a page, Back leads to every category.
        assert_eq!(Trail::start("print").go(false), Some(""));
        for i in 0..200 {
            t.visit(&i.to_string());
        }
        assert_eq!(t.back.len(), Trail::MOST);
    }

    #[test]
    fn no_two_tiles_share_a_picture() {
        let ids =
            ["new", "template", "open", "recent", "save", "saveAs", "print", "export", "close", "info", "protect", "recover", "commands", "update"];
        let settings = crate::options::CATEGORIES.map(|id| format!("options/{id}"));
        let mut seen = std::collections::HashSet::new();
        for id in ids.into_iter().chain(settings.iter().map(String::as_str)) {
            assert!(tile_icon(id).is_some_and(|icon| seen.insert(icon)), "{id}");
        }
        assert_eq!(tile_icon("about"), None);
    }
}
