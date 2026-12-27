//! What the File button opens (owner, 2026-12-24): a menu ([`menu`]), and over the slide the
//! windows its rows ask for. Settings… is a floating panel with a tile for each category, back,
//! forward and a search; New from Template, Open, Info, Recover, Save As, Print, Export and About
//! have a window each. Nothing covers the slide, which can be worked on while a window is open.
//! The menu and the windows are `krub_icons::file_menu` and `krub_icons::file_windows`, shared by
//! the KrubOffice apps.
//!
//! Every action runs an existing command through [`SlideApp::run`] or one of the app's file
//! helpers ([`SlideApp::export_as`], [`SlideApp::print_pdf`], [`SlideApp::save_as_dialog`]); the
//! state here is UI-only and never saved. Recent presentations are listed by path: nothing on disk
//! is read until one is picked.

use egui::{Align2, Color32, CornerRadius, Key, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use krub_icons::file_panel as parts;
use krub_icons::file_windows::{self, Go, Look, Windows, Words};
use serde_json::{Value, json};

use crate::SlideApp;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

mod drive;
mod files;
mod info;
pub(crate) mod menu;
mod print;
mod web_home;

/// `text` as a URL query value (for tests of the start screen's addresses).
#[cfg(test)]
pub(crate) use web_home::url_component as web_home_url_component;

pub use files::split_path;
use files::{new_page, open_page};
use info::{PROPERTIES, about, commit_props, info, save_as};
pub use info::{SAVE_TYPES, format_bytes};
pub(crate) use menu::{menu, save_as as save_as_or_ask};
use print::{export, print};
pub use print::{print_page_size, print_params, print_slides};
pub(crate) use web_home::web_home;

/// The widest a page's rows get.
const CONTENT_W: f32 = 760.0;
/// The windows' top, from the application window's: a little under the ribbon.
const TOP: f32 = 110.0;

/// A page of File. `Home` is the menu itself; the others open a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    New,
    Open,
    Info,
    Recover,
    Options,
    SaveAs,
    Print,
    Export,
    About,
}

impl Page {
    pub const ALL: [Page; 10] =
        [Page::Home, Page::New, Page::Open, Page::Info, Page::Recover, Page::SaveAs, Page::Print, Page::Export, Page::Options, Page::About];

    /// The id `app.backstage {page}` takes.
    pub fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::New => "new",
            Page::Open => "open",
            Page::Info => "info",
            Page::Recover => "recover",
            Page::Options => "options",
            Page::SaveAs => "saveAs",
            Page::Print => "print",
            Page::Export => "export",
            Page::About => "about",
        }
    }

    pub fn parse(id: &str) -> Option<Page> {
        let id = id.trim();
        // Keep existing control-channel callers working after the visible page rename.
        if id.eq_ignore_ascii_case("account") {
            return Some(Page::About);
        }
        Page::ALL.into_iter().find(|p| p.id().eq_ignore_ascii_case(id))
    }

    /// The window's title, in English; translated when drawn.
    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::New => "New from Template",
            Page::Open => "Open",
            Page::Info => "Presentation information",
            Page::Recover => "Recover",
            Page::Options => "Settings",
            Page::SaveAs => "Save As",
            Page::Print => "Print",
            Page::Export => "Export",
            Page::About => "About",
        }
    }

    fn width(self) -> f32 {
        match self {
            Page::Print => parts::PRINT_W,
            Page::Recover => parts::SHORT_W,
            _ => parts::PAGE_W,
        }
    }

    /// Pages about the open presentation (there is none on the web's start screen).
    pub fn needs_doc(self) -> bool {
        matches!(self, Page::Info | Page::SaveAs | Page::Print | Page::Export)
    }
}

/// Print page: which slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintScope {
    All,
    Current,
    Custom,
}

/// Export page: the chosen task on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTask {
    Pdf,
    Handouts,
    FileType,
}

/// The page of File that shows in a window.
#[derive(Clone, Debug)]
pub struct Backstage {
    pub page: Page,
    /// The open presentations (count, active) when it opened: a change closes it.
    pub docs: (usize, Option<u64>),
    /// Search text on New and Open.
    pub query: String,
    /// Settings: the category shown (`krub_icons::options::CATEGORIES`); empty: every category.
    pub options_pane: String,
    /// Focus at the end of the previous frame, before egui clears it on Esc.
    text_edit_focused: bool,
    recovery: Option<Value>,
    /// Info: property drafts while a field is being edited.
    props: Vec<String>,
    /// Info: the field that had the keyboard last.
    editing: Option<usize>,
    pub print_scope: PrintScope,
    pub print_range: String,
    /// `slides`, `notes`, or `h1`…`h9` (handouts with that many slides a page).
    pub print_layout: &'static str,
    pub print_hidden: bool,
    pub print_frame: bool,
    /// Notes and handouts: a paper id from [`deckcraft_engine::cmd::file::PAPERS`] and its orientation.
    pub print_paper: &'static str,
    pub print_landscape: bool,
    pub preview_page: usize,
    pub export: ExportTask,
    /// Export › Change File Type / Save As: the chosen type (an [`SAVE_TYPES`] id).
    pub file_type: &'static str,
    pub handouts_per_page: u8,
    pub pdf_hidden: bool,
    /// Export › Change File Type › PNG: leave the slide background out (#784).
    pub png_transparent: bool,
}

impl Backstage {
    /// A window on `page`, with the current document identity, so a replaced deck can be detected.
    pub fn new(page: Page, docs: (usize, Option<u64>)) -> Backstage {
        Backstage {
            page,
            docs,
            query: String::new(),
            options_pane: String::new(),
            text_edit_focused: false,
            recovery: None,
            props: vec![String::new(); PROPERTIES.len()],
            editing: None,
            print_scope: PrintScope::All,
            print_range: String::new(),
            print_layout: "slides",
            print_hidden: false,
            print_frame: true,
            print_paper: "letter",
            print_landscape: false,
            preview_page: 0,
            export: ExportTask::Pdf,
            file_type: "pptx",
            handouts_per_page: 3,
            pdf_hidden: false,
            png_transparent: false,
        }
    }

    /// Show `page` in place of the one that shows.
    pub fn go(&mut self, page: Page) {
        if self.page != page {
            self.query.clear();
            self.preview_page = 0;
            self.recovery = None;
        }
        self.page = page;
    }
}

/// What a click asked for, applied after drawing.
#[derive(Default)]
struct Outcome {
    close: bool,
}

/// What File keeps besides the page that shows.
#[derive(Default)]
pub struct FileUi {
    windows: Windows,
    /// Open the menu when the File button is drawn next (Alt+F; a script).
    ask_menu: bool,
    /// The menu was open in the last frame.
    menu: bool,
    /// What is typed goes to File's window, not to the slide: until the slide is clicked.
    keys: bool,
}

impl FileUi {
    /// The menu, or a window, is to open: the keyboard leaves the slide for a window.
    pub(crate) fn opens(&mut self, menu: bool) {
        self.ask_menu = menu;
        self.keys = !menu;
    }

    /// The window closed: the keyboard is the slide's again.
    pub(crate) fn closes(&mut self) {
        self.ask_menu = false;
        self.keys = false;
    }

    /// Whether the menu under the File button is open, or about to be.
    pub fn menu_open(&self) -> bool {
        self.ask_menu || self.menu
    }

    /// Whether the keyboard belongs to File's window rather than the slide.
    pub(crate) fn has_keys(&self) -> bool {
        self.keys
    }
}

/// Before the slide takes its keys: follow which of the slide and File's window was clicked last,
/// and close the window on Escape. It is left to an open dialog, menu, text field or, once the
/// slide has the keyboard, what is selected there first.
pub fn begin(app: &mut SlideApp, ctx: &egui::Context) {
    app.file.windows.begin(ctx, app.backstage.is_some());
    let Some(bs) = &app.backstage else {
        app.file.keys = false;
        return;
    };
    let popup = egui::Popup::is_any_open(ctx);
    if !popup && let Some(pos) = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
        app.file.keys = file_windows::is_at(ctx, pos);
    }
    let on_slide = !app.file.keys && app.session.active().is_some_and(|d| d.selection.text.is_some() || !d.selection.shapes.is_empty());
    let busy = popup
        || on_slide
        || app.dialog.is_some()
        || app.palette.is_some()
        || app.opening.is_some()
        // Esc inside a text field leaves the field; it closes the window only from outside one.
        || bs.text_edit_focused;
    if !busy && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && app.file.windows.escape() {
        app.close_backstage();
    }
}

/// How File's windows and the dialogs look: the glass of the ribbon and the side panels.
pub(crate) fn look(app: &SlideApp) -> Look {
    Look { glass: app.glass.clone(), opacity: app.ui.glass_opacity, animate: app.animations_on(), top: TOP, title: theme::bold(17.0) }
}

/// Draws the window of the page that shows, over what is already drawn.
pub fn show(app: &mut SlideApp, ctx: &egui::Context) {
    let Some(mut bs) = app.backstage.take() else { return };
    if app.session.active().is_none() && bs.page.needs_doc() {
        app.file.closes();
        return;
    }
    let mut windows = std::mem::take(&mut app.file.windows);
    let look = look(app);
    let mut out = Outcome::default();
    if bs.page == Page::Options {
        out.close = settings(app, ctx, &mut windows, &look, &mut bs);
    } else {
        // In the browser one Save page offers both places, this device and Google Drive.
        let title = if menu::web(app) && bs.page == Page::SaveAs { "Save" } else { bs.page.label() };
        let page = file_windows::Page {
            id: bs.page.id(),
            title: tl!(title),
            close: tl!("Close panel"),
            width: bs.page.width(),
            fill: (bs.page == Page::Print).then_some(file_windows::PRINT_H),
            space: 16,
        };
        let closed = windows.page(ctx, &look, &page, |ui| match bs.page {
            Page::New => new_page(app, ui, &mut bs),
            Page::Open => open_page(app, ui, &mut bs),
            Page::Info => info(app, ui, &mut bs),
            Page::Recover => recovery_page(app, ui, &mut bs),
            Page::SaveAs => save_as(app, ui, &mut bs, &mut out),
            Page::Print => print(app, ui, &mut bs),
            Page::Export => export(app, ui, &mut bs),
            Page::About => about(app, ui),
            Page::Home | Page::Options => {}
        });
        out.close |= closed;
    }
    // The search box is no such field: Escape clears it, then closes.
    bs.text_edit_focused = ctx.text_edit_focused() && ctx.memory(|m| m.focused()) != Some(parts::search_id());
    app.file.windows = windows;
    // A command run from a page may itself have opened another one; keep that.
    if out.close {
        commit_props(app, &bs);
        app.backstage = None;
        app.file.closes();
    } else if app.backstage.is_none() {
        app.backstage = Some(bs);
    }
}

/// The settings panel, on every category or on one. `true` when its ✕ is pressed.
fn settings(app: &mut SlideApp, ctx: &egui::Context, windows: &mut Windows, look: &Look, bs: &mut Backstage) -> bool {
    use crate::dialogs::options;
    if !options::PANES.contains(&bs.options_pane.as_str()) {
        bs.options_pane.clear();
    }
    let words = Words {
        search: tl!("Search"),
        results: tl!("Search results"),
        buttons: [tl!("Close panel"), tl!("Back"), tl!("Forward"), tl!("All categories")],
    };
    let title = options::title(&bs.options_pane);
    match windows.settings(ctx, look, &words, &bs.options_pane, title, |ui, view| options::view(app, ui, view, &menu::paint_icon)) {
        Some(Go::Close) => return true,
        Some(Go::Category(id)) => bs.options_pane = id,
        None => {}
    }
    false
}

fn recovery_page(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage) {
    if app.services.browser_recovery.is_some() {
        web_home::drafts_list(app, ui);
    } else if app.session.recovery_dir.is_some() {
        ui.label(tl!("Restore opens the available recovery copies."));
        if bs.recovery.is_none() {
            match app.run("file.recovery.list", json!({})) {
                Ok(v) => bs.recovery = Some(v),
                Err(e) => {
                    app.set_status(e);
                    bs.recovery = Some(json!([]));
                }
            }
        }
        let entries = bs.recovery.as_ref().and_then(Value::as_array);
        if entries.is_none_or(|v| v.is_empty()) {
            ui.label(tl!("No recovery copies."));
        }
        if let Some(entries) = entries {
            for entry in entries {
                let title = entry.get("title").and_then(Value::as_str).unwrap_or("Presentation");
                let saved = entry.get("saved").and_then(Value::as_str).unwrap_or("");
                ui.label(format!("{title}   {saved}"));
            }
        }
        if ui.add_enabled(entries.is_some_and(|v| !v.is_empty()), egui::Button::new(tl!("Recover Unsaved Presentations"))).clicked() {
            match app.run("file.recovery.open", json!({})) {
                Ok(v) if v.get("opened").and_then(Value::as_array).is_some_and(|a| a.is_empty()) => {
                    app.set_status("There are no unsaved presentations to recover")
                }
                Err(e) => app.set_status(e),
                _ => {}
            }
            bs.recovery = None;
        }
    } else {
        ui.label(tl!("Local recovery is unavailable."));
    }
}

// ---------------------------------------------------------------- shared pieces

fn heading(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(text).font(theme::bold(16.0)).color(t.text));
    ui.add_space(8.0);
}

fn dim(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    krub_icons::word_wrap::label(ui, text, theme::font(12.5), t.text_dim);
}

/// A search box; true when its text changed.
fn search(ui: &mut Ui, query: &mut String, hint: &str, width: f32) -> bool {
    ui.add(egui::TextEdit::singleline(query).hint_text(hint).desired_width(width)).changed()
}

/// Draw a labelled icon button and return whether it was clicked while enabled.
fn icon_button(ui: &mut Ui, icon: Icon, label: &str, enabled: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if resp.hovered() && enabled {
        ui.painter().rect_filled(r, CornerRadius::same(3), t.hover);
    }
    icons::paint(ui.painter(), r.shrink(3.0), icon, t.text, !enabled);
    resp.on_hover_text(label).clicked()
}

fn bullets(ui: &mut Ui, items: &[&str]) {
    ui.add_space(4.0);
    for b in items {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("•  {}", tl!(b))).font(theme::font(12.5)));
        });
    }
    ui.add_space(10.0);
}

#[cfg(test)]
mod drive_tests;
#[cfg(test)]
mod tests;
