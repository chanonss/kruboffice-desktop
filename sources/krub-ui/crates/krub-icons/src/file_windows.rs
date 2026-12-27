//! File's floating windows (owner, 2026-12-24), the same in every KrubOffice app: the settings'
//! panel, with a tile for each category, back, forward and a search, and one window for the other
//! pages, each with its title and ✕. Only one shows at a time. The app says which page shows,
//! draws what is in it, and does what the header's buttons ask.

use egui::{Context, FontId, Ui};
use krub_glass::{Glass, Window};

use crate::file_panel::{self as parts, Head, Press, Trail};
use crate::kit;

/// The settings panel's name and the other pages' window's, also their layers' ids
/// (`krub_glass::pane_id`).
pub const SETTINGS: &str = "settings_panel";
pub const PAGE: &str = "file_page";
/// Print's height, where the window has room for it.
pub const PRINT_H: f32 = 640.0;

/// How the windows look in this frame.
pub struct Look {
    pub glass: Glass,
    /// The transparency setting.
    pub opacity: f32,
    pub animate: bool,
    /// Their top, from the application window's: a little under the ribbon.
    pub top: f32,
    pub title: FontId,
}

#[cfg(test)]
impl Look {
    /// Nothing moves and nothing blurs.
    pub(crate) fn still() -> Look {
        Look { glass: Glass::new(None), opacity: 0.5, animate: false, top: 100.0, title: FontId::proportional(17.0) }
    }
}

/// The settings header's words, translated.
pub struct Words<'a> {
    pub search: &'a str,
    /// The title while something is searched for.
    pub results: &'a str,
    /// The names of the buttons: close, back, forward, all categories.
    pub buttons: [&'a str; 4],
}

/// What the settings show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View<'a> {
    /// Every category, as tiles.
    All,
    /// What matches a search.
    Search(&'a str),
    /// One category.
    Category(&'a str),
}

/// What was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    Close,
    /// Show this category; empty: every category.
    Category(String),
}

/// A page in a window of its own.
pub struct Page<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub close: &'a str,
    pub width: f32,
    /// The height of a page that fills the window by itself (Print).
    pub fill: Option<f32>,
    /// The space over what is in it.
    pub space: i8,
}

/// What the windows remember.
#[derive(Clone, Debug, Default)]
pub struct Windows {
    /// The categories walked through; `None` while the settings are closed.
    trail: Option<Trail>,
    /// The window that showed in the last frame.
    showing: Option<&'static str>,
    /// What is typed in the settings' search box.
    pub query: String,
    /// A window opened in this frame: the click that opened it is not one on the document.
    fresh: bool,
}

impl Windows {
    /// Whether a window opened in this frame.
    pub fn is_fresh(&self) -> bool {
        self.fresh
    }

    /// At the start of a frame; `open` is whether a page shows.
    pub fn begin(&mut self, ctx: &Context, open: bool) {
        self.fresh = false;
        if !open {
            self.trail = None;
            self.query.clear();
            if let Some(name) = self.showing.take() {
                Glass::window_closed(ctx, name);
            }
        }
    }

    /// Escape: clears the search first. `true` when there was none, so the window closes.
    pub fn escape(&mut self) -> bool {
        let close = self.query.is_empty();
        self.query.clear();
        close
    }

    /// Whether `name` opens a window where none was: the keyboard leaves the document then.
    fn shows(&mut self, ctx: &Context, name: &'static str) {
        match self.showing.replace(name) {
            Some(before) if before == name => {}
            Some(before) => Glass::window_closed(ctx, before),
            None => {
                self.fresh = true;
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
            }
        }
    }

    /// The settings on `category` (empty: every category), called `title`. `add` draws what is
    /// under the header and returns the category of a tile that was clicked.
    pub fn settings(
        &mut self,
        ctx: &Context,
        look: &Look,
        words: &Words,
        category: &str,
        title: &str,
        add: impl FnOnce(&mut Ui, View) -> Option<String>,
    ) -> Option<Go> {
        self.shows(ctx, SETTINGS);
        let trail = match &mut self.trail {
            Some(trail) => {
                trail.visit(category);
                trail
            }
            None => {
                self.query.clear();
                self.trail.insert(Trail::start(category))
            }
        };
        let typed = self.query.clone();
        let searching = !typed.trim().is_empty();
        let view = if searching {
            View::Search(&typed)
        } else if category.is_empty() {
            View::All
        } else {
            View::Category(category)
        };
        let first = view == View::All;
        let head = Head {
            title: if searching { words.results } else { title },
            hint: words.search,
            names: words.buttons,
            back: trail.can_go(false),
            forward: trail.can_go(true),
            home: first,
            font: look.title.clone(),
        };
        let window = Window {
            name: SETTINGS,
            page: egui::Id::NULL.with(if searching { "search" } else { category }),
            width: if first { parts::SETTINGS_W } else { parts::PAGE_W },
            fill: None,
            top: look.top,
            opacity: look.opacity,
            animate: look.animate,
        };
        let (mut pressed, mut picked) = (None, None);
        let query = &mut self.query;
        look.glass.window(
            ctx,
            window,
            |ui| pressed = kit::draw_on_glass(ui, |ui| parts::head(ui, &head, query)),
            |ui| picked = body(ui, if first { 14 } else { 2 }, |ui| add(ui, view)),
        );
        let go = match pressed {
            Some(Press::Close) => return Some(Go::Close),
            Some(Press::All) => Some(String::new()),
            Some(step @ (Press::Back | Press::Forward)) => trail.go(step == Press::Forward).map(str::to_string),
            None => picked,
        }?;
        self.query.clear();
        Some(Go::Category(go))
    }

    /// `page` in its window. `true` when its ✕ is pressed.
    pub fn page(&mut self, ctx: &Context, look: &Look, page: &Page, add: impl FnOnce(&mut Ui)) -> bool {
        self.shows(ctx, PAGE);
        self.trail = None;
        self.query.clear();
        let window = Window {
            name: PAGE,
            page: egui::Id::NULL.with(page.id),
            width: page.width,
            fill: page.fill,
            top: look.top,
            opacity: look.opacity,
            animate: look.animate,
        };
        let mut closed = false;
        look.glass.window(
            ctx,
            window,
            |ui| closed = kit::draw_on_glass(ui, |ui| parts::title_head(ui, page.title, page.close, &look.title, true)),
            |ui| body(ui, page.space, add),
        );
        closed
    }
}

/// A window's content, set in from its edges, on the glass and with its icons in colour.
fn body<R>(ui: &mut Ui, space: i8, add: impl FnOnce(&mut Ui) -> R) -> R {
    let margin = egui::Margin { left: parts::PAD as i8, right: parts::PAD as i8, top: space, bottom: 20 };
    kit::draw_on_glass(ui, |ui| {
        crate::tabler_colour::with_colour(&ui.ctx().clone(), true, || {
            egui::Frame::NONE
                .inner_margin(margin)
                .show(ui, |ui| {
                    crate::dialog::field_style(ui.style_mut());
                    add(ui)
                })
                .inner
        })
    })
}

/// Whether `pos` is on a window of File.
pub fn is_at(ctx: &Context, pos: egui::Pos2) -> bool {
    krub_glass::is_panel_point(ctx, &[SETTINGS, PAGE], pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(windows: &mut Windows, ctx: &Context, draw: impl FnOnce(&mut Windows, &Look)) {
        ctx.begin_pass(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
            ..Default::default()
        });
        let look = Look::still();
        draw(windows, &look);
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn one_window_shows_at_a_time_and_escape_clears_the_search_first() {
        let ctx = Context::default();
        let mut w = Windows::default();
        let words = Words { search: "Search", results: "Results", buttons: ["Close", "Back", "Forward", "All"] };
        let page = Page { id: "print", title: "Print", close: "Close", width: parts::PRINT_W, fill: Some(PRINT_H), space: 16 };
        w.begin(&ctx, true);
        frame(&mut w, &ctx, |w, look| {
            let mut seen = None;
            let go = w.settings(&ctx, look, &words, "", "Settings", |_, view| {
                seen = Some(view == View::All);
                Some("display".into())
            });
            assert_eq!((go, seen), (Some(Go::Category("display".into())), Some(true)));
        });
        assert!(w.is_fresh());
        assert!(krub_glass::pane_rect(&ctx, SETTINGS).is_some());
        w.query = "ruler".into();
        assert!(!w.escape() && w.escape());
        w.begin(&ctx, true);
        frame(&mut w, &ctx, |w, look| assert!(!w.page(&ctx, look, &page, |_| {})));
        assert!(!w.is_fresh(), "it takes the place of the other");
        assert!(krub_glass::pane_rect(&ctx, SETTINGS).is_none() && krub_glass::pane_rect(&ctx, PAGE).is_some());
        w.begin(&ctx, false);
        assert!(krub_glass::pane_rect(&ctx, PAGE).is_none());
    }
}
