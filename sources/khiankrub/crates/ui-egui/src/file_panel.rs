//! File's windows (owner, 2026-12-24): the File button opens a menu ([`crate::file_menu`]), and
//! nothing covers the document. The menu's Settings open a glass panel floating over it, with a tile for each category, back,
//! forward and a search; New from Template, Print, Info, Protect, Recover and About open in a
//! window of their own with the same frame. The windows are `krub_icons::file_windows`, shared by
//! the KrubOffice apps; what the pages hold is in
//! [`crate::backstage`], [`crate::print_page`] and [`crate::options`].
//!
//! The page showing is `UiState::backstage_page`, while `UiState::backstage` is on: `settings`
//! (every category), `options` (the category in `UiState::options_pane`) or another page's id.
//! `home` is the web's start screen, while no document is open.

use egui::{Color32, Painter, Popup, Rect, Ui};
use krub_icons::file_panel::{self as parts, Tile};
use krub_icons::file_windows::{Go, Look, PRINT_H, Page, View, Windows, Words};
pub use krub_icons::file_windows::{PAGE, SETTINGS, is_at as is_panel_point};
use wordcraft_engine::cmd::options::PANES;

use crate::WordApp;
use crate::theme::{Tokens, regular};

/// What File remembers.
#[derive(Default)]
pub struct State {
    pub(crate) windows: Windows,
    /// Open the menu when the File button is drawn next (Alt, F; `ui.tab`).
    open_menu: bool,
    about_tab: u8,
}

impl State {
    pub fn is_fresh(&self) -> bool {
        self.windows.is_fresh()
    }

    /// Open the menu under the File button in the next frame.
    pub(crate) fn ask_for_menu(&mut self) {
        self.open_menu = true;
    }

    /// Whether the menu was asked for and hasn't opened yet; it is asked for once.
    pub(crate) fn take_menu_asked(&mut self) -> bool {
        std::mem::take(&mut self.open_menu)
    }
}

/// Whether the page `id` can show with no document open.
fn works_without_document(page: &str) -> bool {
    matches!(page, "home" | "settings" | "new" | "open" | "options" | "about")
}

/// The page showing, as the trail and the tiles name it: empty for every category of the
/// settings, `options/<category>` for one of them.
fn page_key(app: &WordApp) -> String {
    match app.ui.backstage_page.as_str() {
        "settings" => String::new(),
        "options" => format!("options/{}", app.ui.options_pane),
        other => other.to_string(),
    }
}

/// Whether `key` ([`page_key`]) is a page of the settings panel.
fn is_settings(key: &str) -> bool {
    key.is_empty() || key.starts_with("options/")
}

/// Show the page named by `key` ([`page_key`]).
pub(crate) fn show_page(app: &mut WordApp, key: &str) {
    if let Some(pane) = key.strip_prefix("options/") {
        app.ui.options_pane = pane.into();
        app.ui.backstage_page = "options".into();
    } else {
        app.ui.backstage_page = if key.is_empty() { "settings" } else { key }.into();
    }
    app.ui.backstage = true;
}

/// Close the window: back to the document, or to the start screen under it.
pub fn close(app: &mut WordApp) {
    if app.has_document() {
        app.ui.backstage = false;
        app.canvas.want_focus = true;
    } else {
        app.ui.backstage_page = "home".into();
    }
}

/// Whether a window floats now (one is open, not Print Preview nor the bare start screen).
pub fn is_open(app: &WordApp) -> bool {
    app.ui.backstage && !matches!(app.ui.backstage_page.as_str(), "printPreview" | "home")
}

/// Read before the document sees the keys: Escape clears the search, then closes the window. It
/// is left to an open dialog, menu or file browser first.
pub fn keys(app: &mut WordApp, ctx: &egui::Context) {
    // No page to show over a document: `home` is the start screen.
    if app.has_document() && app.ui.backstage && app.ui.backstage_page == "home" {
        app.ui.backstage = false;
    }
    app.file_panel.windows.begin(ctx, is_open(app));
    if !is_open(app) {
        return;
    }
    let busy = app.dialog.is_some() || app.colors.is_some() || app.file_dialog_open() || Popup::is_any_open(ctx);
    if !busy && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) && app.file_panel.windows.escape() {
        close(app);
    }
}

/// Draw the window that is open, over what is already drawn. Call it before the glass's `finish`.
pub fn show(app: &mut WordApp, ctx: &egui::Context) {
    if !is_open(app) {
        return;
    }
    // No document open (#1129): only the pages that open or create one, and the settings.
    if !app.has_document() && !works_without_document(&app.ui.backstage_page) {
        app.ui.backstage_page = "home".into();
        return;
    }
    let key = page_key(app);
    let look = crate::dialogs::look(app);
    // The pages draw with the whole app: the windows are out of it meanwhile.
    let mut windows = std::mem::take(&mut app.file_panel.windows);
    let go = if is_settings(&key) { settings(app, ctx, &mut windows, &look, &key) } else { single(app, ctx, &mut windows, &look, &key) };
    if windows.is_fresh() {
        // The keyboard left the document: what is typed now is not for it.
        app.canvas.focused = false;
        app.canvas.want_focus = false;
    }
    app.file_panel.windows = windows;
    match go {
        Some(Go::Close) => close(app),
        Some(Go::Category(category)) => show_page(app, &category),
        None => {}
    }
}

/// The settings panel, on every category or on one.
fn settings(app: &mut WordApp, ctx: &egui::Context, windows: &mut Windows, look: &Look, key: &str) -> Option<Go> {
    let words = Words {
        search: tl!("Search"),
        results: tl!("Search results"),
        buttons: [tl!("Close panel"), tl!("Back"), tl!("Forward"), tl!("All categories")],
    };
    windows.settings(ctx, look, &words, key, &settings_title(key), |ui, view| match view {
        View::All => parts::tiles(ui, &categories(), parts::COLUMNS, &paint_icon, &regular(13.0)),
        View::Search(typed) => results(app, ui, typed),
        View::Category(key) => {
            crate::options::pane(app, ui, key.strip_prefix("options/").unwrap_or(key));
            None
        }
    })
}

/// A page in a window of its own.
fn single(app: &mut WordApp, ctx: &egui::Context, windows: &mut Windows, look: &Look, key: &str) -> Option<Go> {
    let page = Page {
        id: key,
        title: page_title(key),
        close: tl!("Close panel"),
        width: match key {
            "print" => parts::PRINT_W,
            "protect" | "about" => parts::SHORT_W,
            _ => parts::PAGE_W,
        },
        fill: (key == "print").then_some(PRINT_H),
        space: if key == "info" { 2 } else { 16 },
    };
    let closed = windows.page(ctx, look, &page, |ui| {
        if key == "about" {
            crate::dialogs::about_page(ui, &mut app.file_panel.about_tab);
        } else {
            crate::backstage::page(app, ui, key);
        }
    });
    closed.then_some(Go::Close)
}

fn settings_title(key: &str) -> String {
    match key.strip_prefix("options/") {
        Some("agents") => tl!("Agents").into(),
        Some(pane) => crate::options::pane_label(krub_icons::options::name(pane)),
        None => crate::i18n::tc("file panel", "Settings").into(),
    }
}

fn page_title(key: &str) -> &'static str {
    match key {
        "new" => tl!("New from Template"),
        "open" => tl!("Open"),
        // In the browser one Save page offers both places, this device and Google Drive.
        "saveAs" if cfg!(target_arch = "wasm32") => tl!("Save"),
        "saveAs" => tl!("Save As"),
        "print" => tl!("Print"),
        "export" => tl!("Export"),
        "info" => tl!("Document information"),
        "protect" => tl!("Protect Document"),
        "recover" => tl!("Recover documents"),
        _ => tl!("About KhianKrub"),
    }
}

/// The tiles of the settings' first page.
fn categories() -> Vec<Tile> {
    let shown = krub_icons::options::CATEGORIES.iter().filter(|id| PANES.contains(id));
    shown
        .map(|id| Tile {
            id: format!("options/{id}"),
            icon: parts::tile_icon(&format!("options/{id}")).unwrap_or("settings").into(),
            label: crate::options::pane_label(krub_icons::options::name(id)),
            live: true,
        })
        .collect()
}

pub(crate) fn paint_icon(p: &Painter, r: Rect, icon: &str, ink: Color32) {
    if icon == "about" {
        krub_icons::logo::paint(p, r, krub_icons::logo::App::KhianKrub, 1.0);
    } else {
        krub_icons::paint_named(p, r, icon, ink, false, false);
    }
}

/// The categories and the settings that match what is typed. Returns a tile clicked.
fn results(app: &mut WordApp, ui: &mut Ui, query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    let found: Vec<Tile> = categories().into_iter().filter(|t| t.label.to_lowercase().contains(&q)).collect();
    let picked = if found.is_empty() { None } else { parts::tiles(ui, &found, parts::COLUMNS, &paint_icon, &regular(13.0)) };
    if crate::options::search_results(app, ui, query) == 0 && found.is_empty() {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tl!("No settings match. Try another word.")).color(Tokens::get(ui.ctx()).text));
    }
    picked
}

#[cfg(test)]
pub(crate) mod tests {
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use serde_json::json;

    use super::{PAGE, SETTINGS};
    use crate::{Services, WordApp};

    pub(crate) fn app() -> WordApp {
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Services::default());
        a.ui.animations = crate::theme::Animations::Off;
        a
    }

    fn harness_sized(a: WordApp, size: egui::Vec2) -> Harness<'static, WordApp> {
        let mut h = Harness::builder().with_size(size).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        h
    }

    pub(crate) fn harness(a: WordApp) -> Harness<'static, WordApp> {
        harness_sized(a, egui::vec2(1440.0, 900.0))
    }

    pub(crate) fn press(h: &mut Harness<'_, WordApp>, label: &str) {
        h.get_by_role_and_label(Role::Button, label).click();
        h.run_steps(5);
    }

    pub(crate) fn has(h: &Harness<'_, WordApp>, label: &str) -> bool {
        h.query_by_role_and_label(Role::Button, label).is_some()
    }

    fn body(h: &Harness<'_, WordApp>) -> String {
        h.state().session.doc.plain_text(wordcraft_doc::StoryRef::Body).trim().to_string()
    }

    pub(crate) fn window(h: &Harness<'_, WordApp>, name: &'static str) -> Option<egui::Rect> {
        krub_glass::pane_rect(&h.ctx, name)
    }

    /// Settings… opens the settings on every category; Back, Forward and the grid walk between
    /// the categories, and only categories of settings are offered.
    #[test]
    fn settings_opens_the_panel_and_back_and_forward_walk_it() {
        let mut h = harness(app());
        press(&mut h, "File");
        press(&mut h, "Settings…");
        assert!(!has(&h, "Close File"), "the menu closes");
        let r = window(&h, SETTINGS).unwrap();
        assert!(r.width() < 700.0 && r.height() < 600.0, "a window, not the whole page: {r:?}");
        assert!(!has(&h, "Export") && !has(&h, "Print"), "settings only");
        press(&mut h, "Display");
        assert_eq!((h.state().ui.backstage_page.as_str(), h.state().ui.options_pane.as_str()), ("options", "display"));
        press(&mut h, "All categories");
        press(&mut h, "General");
        press(&mut h, "Back");
        assert_eq!(h.state().ui.backstage_page, "settings");
        press(&mut h, "Back");
        assert_eq!((h.state().ui.backstage_page.as_str(), h.state().ui.options_pane.as_str()), ("options", "display"));
        press(&mut h, "Forward");
        assert_eq!(h.state().ui.backstage_page, "settings");
        press(&mut h, "Close panel");
        assert!(!h.state().ui.backstage && window(&h, SETTINGS).is_none());
        assert!(h.state().canvas.focused, "back in the document");
    }

    /// The other pages open in a window of their own, which takes the settings' place.
    #[test]
    fn a_page_opens_in_a_window_of_its_own() {
        let mut h = harness(app());
        h.state_mut().run("file.options", json!({})).unwrap();
        h.run_steps(4);
        assert!(window(&h, SETTINGS).is_some());
        for (row, page) in [("Print…", "print"), ("New from Template…", "new"), ("Document information…", "info"), ("Protect Document…", "protect")]
        {
            press(&mut h, "File");
            press(&mut h, row);
            assert_eq!(h.state().ui.backstage_page, page);
            assert!(window(&h, PAGE).is_some() && window(&h, SETTINGS).is_none(), "{row}: one window");
            assert!(!has(&h, "All categories") && !has(&h, "Back"), "{row}: nothing of the settings");
        }
        press(&mut h, "Close panel");
        assert!(!h.state().ui.backstage && window(&h, PAGE).is_none());
    }

    /// The search finds settings; Escape clears it first, then closes.
    #[test]
    fn search_finds_settings_and_escape_clears_it_first() {
        let mut h = harness(app());
        h.state_mut().run("file.options", json!({})).unwrap();
        h.run_steps(4);
        h.ctx.memory_mut(|m| m.request_focus(krub_icons::file_panel::search_id()));
        h.run_steps(2);
        h.event(egui::Event::Text("ruler".into()));
        h.run_steps(5);
        assert!(h.query_by_label("Search results").is_some());
        assert!(h.query_by_label_contains("Display ›").is_some(), "under its category's name");
        assert_eq!(body(&h), "", "nothing typed into the document");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        assert!(h.state().ui.backstage && h.state().file_panel.windows.query.is_empty());
        assert!(has(&h, "Display"), "every category again");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        assert!(!h.state().ui.backstage);
        assert!(h.state().canvas.focused, "back in the document");
    }

    /// The document stays usable beside the panel: a click on it takes the keyboard back.
    #[test]
    fn a_click_on_the_document_types_there_and_the_panel_stays() {
        let mut h = harness(app());
        h.state_mut().run("file.options", json!({})).unwrap();
        h.run_steps(4);
        h.event(egui::Event::Text("lost".into()));
        h.run_steps(2);
        assert_eq!(body(&h), "", "the panel has the keyboard");
        let at = egui::pos2(300.0, 700.0);
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            h.run_steps(1);
        }
        h.run_steps(3);
        h.event(egui::Event::Text("kept".into()));
        h.run_steps(3);
        assert_eq!(body(&h), "kept");
        assert!(h.state().ui.backstage, "the panel stays open");
    }

    /// The menu fits a small window (it scrolls), and every page and category draws inside one.
    #[test]
    fn everything_draws_in_a_small_window() {
        for size in [egui::vec2(1440.0, 900.0), egui::vec2(560.0, 420.0)] {
            let mut h = harness_sized(app(), size);
            h.state_mut().file_panel.ask_for_menu();
            h.run_steps(4);
            let first = h.get_by_role_and_label(Role::Button, "New Blank Document").rect();
            assert!(h.ctx.content_rect().contains_rect(first), "the menu at {size:?}: {first:?}");
            h.key_press(egui::Key::Escape);
            h.run_steps(2);
            let pages = ["", "new", "open", "saveAs", "print", "export", "info", "protect", "recover", "about"].map(String::from);
            let panes = krub_icons::options::CATEGORIES.map(|c| format!("options/{c}"));
            for page in pages.iter().chain(&panes) {
                super::show_page(h.state_mut(), page);
                h.run_steps(4);
                assert!(h.state().ui.backstage, "{page}");
                let r = window(&h, if super::is_settings(page) { SETTINGS } else { PAGE }).unwrap();
                assert!(h.ctx.content_rect().contains_rect(r), "{page} at {size:?}: {r:?}");
            }
        }
    }
}
