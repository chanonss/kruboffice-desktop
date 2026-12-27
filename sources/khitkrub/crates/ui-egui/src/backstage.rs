//! What the File button opens (owner, 2026-12-24): a menu ([`menu`]), and over the sheet the
//! windows its rows ask for. Settings… is a floating panel with a tile for each category, back,
//! forward and a search; New from Template, Open, Info, Recover, Save As, Print, Export and About
//! have a window each. Nothing covers the sheet, which can be worked on while a window is open.
//! The menu and the windows are `krub_icons::file_menu` and `krub_icons::file_windows`, shared by
//! the KrubOffice apps.
//!
//! Every action runs an existing command through [`SheetApp::run`] or an existing dialog through
//! [`SheetApp::open_dialog`]; the state here is UI-only and never saved. Recent workbooks are
//! listed by path, with when each was last changed: that is asked of the file system on a thread
//! of its own, never while drawing, and only the files' metadata is read. No workbook is opened
//! until the user picks one.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use egui::{Align2, Color32, Key, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use krub_icons::file_panel as parts;
use krub_icons::file_windows::{self, Go, Look, Windows, Words};
use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::i18n::Language;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

mod drive;
pub(crate) mod menu;
mod options;
mod print;
mod web_home;

pub(crate) use menu::{menu, save_as as save_as_or_ask};
pub(crate) use web_home::web_home;

use options::platform;
use print::print;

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
    SaveAs,
    Print,
    Export,
    Options,
    Account,
}

impl Page {
    pub const ALL: [Page; 10] =
        [Page::Home, Page::New, Page::Open, Page::Info, Page::Recover, Page::SaveAs, Page::Print, Page::Export, Page::Options, Page::Account];

    /// The id `ui.backstage` and `ui.dialog {"name": "backstage", "page": …}` take.
    pub fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::New => "new",
            Page::Open => "open",
            Page::Info => "info",
            Page::Recover => "recover",
            Page::SaveAs => "saveAs",
            Page::Print => "print",
            Page::Export => "export",
            Page::Options => "options",
            Page::Account => "account",
        }
    }

    pub fn parse(id: &str) -> Option<Page> {
        let id = id.trim();
        Page::ALL.into_iter().find(|p| p.id().eq_ignore_ascii_case(id))
    }

    /// English label (the window's title); translated when drawn.
    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::New => "New from Template",
            Page::Open => "Open",
            Page::Info => "Info",
            Page::Recover => "Recover",
            Page::SaveAs => "Save As",
            Page::Print => "Print",
            Page::Export => "Export",
            Page::Options => "Options",
            Page::Account => "About",
        }
    }

    fn width(self) -> f32 {
        match self {
            Page::Print => parts::PRINT_W,
            Page::Recover | Page::Account => parts::SHORT_W,
            _ => parts::PAGE_W,
        }
    }
}

/// Document properties shown on the Info page: (`file.properties` key, label).
const PROPERTIES: [(&str, &str); 6] = [
    ("title", "Title"),
    ("subject", "Subject"),
    ("author", "Author"),
    ("company", "Company"),
    ("keywords", "Keywords"),
    ("description", "Description"),
];

/// What a cached print preview was made for: (document, revision, what, fit to page, selected range).
type PreviewKey = (u64, u64, PrintWhat, bool, String);

/// What File › Print prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintWhat {
    /// The active sheet (its print area, else its used range).
    #[default]
    ActiveSheets,
    /// Every sheet.
    EntireWorkbook,
    /// The selected cells of the active sheet only (its print area is ignored).
    Selection,
}

impl PrintWhat {
    pub const ALL: [PrintWhat; 3] = [PrintWhat::ActiveSheets, PrintWhat::EntireWorkbook, PrintWhat::Selection];

    /// The English label (translated with `Language::tr`).
    pub fn label(self) -> &'static str {
        match self {
            PrintWhat::ActiveSheets => "Print Active Sheets",
            PrintWhat::EntireWorkbook => "Print Entire Workbook",
            PrintWhat::Selection => "Print Selection",
        }
    }
}

/// The selected range of the active sheet in A1 form, for printing or exporting only it. With
/// several selected areas, the active (last) one: a print range is one rectangle.
pub fn selected_print_range(app: &SheetApp) -> Option<String> {
    app.session.active().and_then(|d| d.selection.ranges.last().map(gridcraft_engine::core::RangeRef::a1))
}

/// The page of File that shows in a window.
#[derive(Clone, Debug)]
pub struct Backstage {
    pub page: Page,
    /// Info: property drafts while a field is being edited (committed when it loses focus).
    props: [String; 6],
    /// Focus at the end of the previous frame, before egui clears it on Esc.
    text_edit_focused: bool,
    /// Print: what to print (the active sheet, the whole workbook or the selected cells).
    pub print_what: PrintWhat,
    /// Print: fit each sheet on one page.
    pub fit_to_page: bool,
    /// Print: the previewed page (0-based).
    preview_page: usize,
    /// Print: the preview for (document, revision, what, fit to page, selected range).
    preview: Option<(PreviewKey, Json)>,
    /// Save As: the chosen file type (an extension from [`SAVE_TYPES`]).
    pub save_format: &'static str,
    /// Options: the category shown (`krub_icons::options::CATEGORIES`); empty: every category.
    pub options_pane: String,
    /// Open: when the recent workbooks were last changed.
    recent: RecentFiles,
    /// Recovery listing is loaded once per visit to avoid disk reads every frame.
    recovery: Option<Result<Vec<Json>, String>>,
    recovery_discard: Option<String>,
}

/// Save As file types: (extension, label). The first is the workbook itself; the others are
/// exports that leave the workbook's own file and unsaved state alone.
pub const SAVE_TYPES: [(&str, &str); 4] =
    [("xlsx", "Excel Workbook (*.xlsx)"), ("csv", "CSV UTF-8 (Comma delimited) (*.csv)"), ("html", "Web Page (*.html)"), ("pdf", "PDF (*.pdf)")];

impl Backstage {
    pub fn go(&mut self, page: Page) {
        if page != self.page {
            self.recovery = None;
            self.recovery_discard = None;
        }
        self.page = page;
    }

    pub fn new(page: Page) -> Backstage {
        Backstage {
            page,
            props: Default::default(),
            text_edit_focused: false,
            print_what: PrintWhat::ActiveSheets,
            fit_to_page: false,
            preview_page: 0,
            preview: None,
            save_format: "xlsx",
            options_pane: String::new(),
            recent: RecentFiles::default(),
            recovery: None,
            recovery_discard: None,
        }
    }
}

/// What a click asked for, applied after drawing.
#[derive(Default)]
struct Outcome {
    close: bool,
}

/// What File keeps for each window besides the page that shows.
#[derive(Default)]
pub struct FileUi {
    windows: Windows,
    /// Open the menu when the File button is drawn next (Alt, F; a script).
    ask_menu: bool,
    /// The menu was open in the last frame.
    menu: bool,
    /// What is typed goes to File's window, not to the sheet: until the sheet is clicked.
    keys: bool,
}

impl FileUi {
    /// The menu, or a window, is to open: the keyboard leaves the sheet for a window.
    pub(crate) fn opens(&mut self, menu: bool) {
        self.ask_menu = menu;
        self.keys = !menu;
    }

    /// Whether the menu under the File button is open, or about to be.
    pub fn menu_open(&self) -> bool {
        self.ask_menu || self.menu
    }

    /// Whether the keyboard belongs to File's window rather than the sheet.
    pub(crate) fn has_keys(&self) -> bool {
        self.keys
    }
}

/// Before the sheet is drawn: follow which of the sheet and File's window was clicked last, and
/// close the window on Escape. It is left to an open dialog, menu, cell edit or key tip first.
pub fn begin(app: &mut SheetApp, ctx: &egui::Context) {
    if !app.chrome.file_tab {
        app.backstage = None;
        app.file.ask_menu = false;
    }
    app.file.windows.begin(ctx, app.backstage.is_some());
    if app.backstage.is_none() {
        app.file.keys = false;
        return;
    }
    let popup = egui::Popup::is_any_open(ctx);
    if !popup && let Some(pos) = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
        app.file.keys = file_windows::is_at(ctx, pos);
    }
    let busy = popup
        || app.dialog.is_some()
        || app.message.is_some()
        || app.editor.is_some()
        || app.text_box_editor.is_some()
        || app.keytips.prefix().is_some()
        // Esc inside a text field leaves the field; it closes the window only from outside one.
        || app.backstage.as_ref().is_some_and(|b| b.text_edit_focused);
    if !busy && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && app.file.windows.escape() {
        app.backstage = None;
        app.file.keys = false;
    }
}

/// How File's windows and the dialogs look: the glass of the ribbon and the side panel.
pub(crate) fn look(app: &SheetApp, ctx: &egui::Context) -> Look {
    Look { glass: app.glass.clone(), opacity: app.ui.glass_opacity, animate: crate::floating::moves(app, ctx), top: TOP, title: theme::ui_bold(17.0) }
}

/// Draws the window of the page that shows, over what is already drawn.
pub fn show(app: &mut SheetApp, ctx: &egui::Context) {
    let Some(mut bs) = app.backstage.take() else { return };
    let mut windows = std::mem::take(&mut app.file.windows);
    let lang = app.ui.language;
    let look = look(app, ctx);
    let mut out = Outcome::default();
    if bs.page == Page::Options {
        out.close = settings(app, ctx, &mut windows, &look, &mut bs);
    } else {
        // In the browser one Save page offers both places, this device and Google Drive.
        let title = if menu::web(app) && bs.page == Page::SaveAs { "Save" } else { bs.page.label() };
        let page = file_windows::Page {
            id: bs.page.id(),
            title: lang.tr(title),
            close: lang.tr("Close panel"),
            width: bs.page.width(),
            fill: (bs.page == Page::Print).then_some(file_windows::PRINT_H),
            space: 16,
        };
        let closed = windows.page(ctx, &look, &page, |ui| match bs.page {
            Page::New => new_tiles(app, ui, &mut out),
            Page::Open => open_page(app, ui, &mut bs, &mut out),
            Page::Info => info(app, ui, &mut bs),
            Page::Recover => recovery_page(app, ui, &mut bs, &mut out),
            Page::SaveAs => save_as(app, ui, &mut bs, &mut out),
            Page::Print => print(app, ui, &mut bs, &mut out),
            Page::Export => export(app, ui, &mut out),
            Page::Account => account(app, ui),
            Page::Home | Page::Options => {}
        });
        out.close |= closed;
    }
    // The search box is no such field: Escape clears it, then closes.
    bs.text_edit_focused = ctx.text_edit_focused() && ctx.memory(|m| m.focused()) != Some(parts::search_id());
    app.file.windows = windows;
    // A command run from a page may itself have opened (or replaced) the page; keep that.
    if out.close {
        app.backstage = None;
        app.file.keys = false;
    } else if app.backstage.is_none() {
        app.backstage = Some(bs);
    }
}

/// The settings panel, on every category or on one. `true` when its ✕ is pressed.
fn settings(app: &mut SheetApp, ctx: &egui::Context, windows: &mut Windows, look: &Look, bs: &mut Backstage) -> bool {
    let lang = app.ui.language;
    if !options::shown_panes(app).contains(&bs.options_pane.as_str()) {
        bs.options_pane.clear();
    }
    let words = Words {
        search: lang.tr("Search"),
        results: lang.tr("Search results"),
        buttons: [lang.tr("Close panel"), lang.tr("Back"), lang.tr("Forward"), lang.tr("All categories")],
    };
    let title = options::title(lang, &bs.options_pane).to_string();
    match windows.settings(ctx, look, &words, &bs.options_pane, &title, |ui, view| options::view(app, ui, view)) {
        Some(Go::Close) => return true,
        Some(Go::Category(id)) => bs.options_pane = id,
        None => {}
    }
    false
}

fn recovery_page(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    if app.services.browser_recovery.is_some() {
        web_home::drafts_list(app, ui);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let lang = app.ui.language;
        if app.session.recovery_dir.is_none() {
            ui.label(lang.tr("Local recovery is unavailable."));
            return;
        }
        ui.label(lang.tr("Restore opens an unsaved copy. Your original file stays unchanged."));
        if app.session.documents().iter().any(|d| !d.recovery_allowed) {
            ui.label(lang.tr("Password-protected workbooks are not saved for recovery."));
        }
        ui.add_space(16.0);
        if bs.recovery.is_none() {
            bs.recovery = Some(
                app.session
                    .run("file.recovery.list", json!({}))
                    .map_err(|e| e.to_string())
                    .and_then(|v| v.as_array().cloned().ok_or_else(|| "Invalid recovery listing".to_string())),
            );
        }
        let mut chosen = None;
        let mut discard = None;
        match &bs.recovery {
            Some(Ok(items)) if items.is_empty() => {
                ui.label(lang.tr("No recovery copies."));
            }
            Some(Ok(items)) => {
                for item in items {
                    let Some(id) = item.get("id").and_then(Json::as_str) else { continue };
                    let title = item.get("title").and_then(Json::as_str).unwrap_or("Workbook");
                    ui.push_id(id, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(title);
                            if ui.button(lang.tr("Restore")).clicked() {
                                chosen = Some(id.to_string());
                            }
                            if ui.button(lang.tr("Discard…")).clicked() {
                                bs.recovery_discard = Some(id.to_string());
                            }
                        });
                    });
                    if bs.recovery_discard.as_deref() == Some(id) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(lang.tr("Permanently discard this recovery copy?"));
                            if ui.button(lang.tr("Discard")).clicked() {
                                discard = Some(id.to_string());
                            }
                            if ui.button(lang.tr("Cancel")).clicked() {
                                bs.recovery_discard = None;
                            }
                        });
                    }
                }
            }
            Some(Err(e)) => {
                ui.label(e);
            }
            None => {}
        }
        if let Some(id) = discard {
            if let Err(e) = app.run("file.recovery.discard", json!({"id": id})) {
                app.message = Some((lang.tr("Recover").to_string(), e));
            }
            bs.recovery = None;
            bs.recovery_discard = None;
        }
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            if ui.button(lang.tr("Continue without restoring")).clicked() {
                out.close = true;
            }
            if ui.button(lang.tr("Refresh")).clicked() {
                bs.recovery = None;
            }
        });
        if let Some(id) = chosen {
            match app.run("file.recovery.restore", json!({"id": id})) {
                Ok(_) => out.close = true,
                Err(e) => {
                    app.message = Some((lang.tr("Recover").to_string(), e));
                    bs.recovery = None;
                }
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (bs, out);
        ui.label(app.ui.language.tr("Local recovery is unavailable."));
    }
}

// ---------------------------------------------------------------- shared pieces

fn section(ui: &mut Ui, lang: Language, title: &str) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(6.0);
    ui.label(RichText::new(lang.tr(title)).font(theme::ui_bold(15.0)).color(t.text));
    ui.add_space(8.0);
}

fn dim(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(text).font(theme::ui_font(12.5)).color(t.text_dim));
}

/// A new-workbook tile: a small sheet drawn in code over its name.
fn tile(ui: &mut Ui, label: &str, sample: Option<usize>) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 140.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let p = ui.painter();
    let thumb = Rect::from_min_size(rect.min, vec2(rect.width(), 104.0));
    p.rect_filled(thumb, 4.0, t.grid_bg);
    let edge = if resp.hovered() { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, t.ribbon_border) };
    let inner = thumb.shrink(10.0);
    let (rows, cols) = (7, 4);
    let (rh, cw) = (inner.height() / rows as f32, inner.width() / cols as f32);
    if let Some(i) = sample {
        // A header band and a few "values" so each sample reads differently from a blank book.
        p.rect_filled(Rect::from_min_size(inner.min, vec2(inner.width(), rh)), 0.0, t.accent_soft);
        for r in 1..rows {
            let len = ((r * (i + 2) * 7 + i * 3) % 10) as f32 / 10.0;
            let bar = Rect::from_min_size(
                pos2(inner.left() + cw + 3.0, inner.top() + r as f32 * rh + 3.0),
                vec2((cw * 3.0 - 6.0) * (0.25 + 0.75 * len), rh - 6.0),
            );
            p.rect_filled(bar, 1.0, t.accent.gamma_multiply(0.75));
        }
    }
    for r in 0..=rows {
        let y = inner.top() + r as f32 * rh;
        p.line_segment([pos2(inner.left(), y), pos2(inner.right(), y)], Stroke::new(1.0, t.gridline));
    }
    for c in 0..=cols {
        let x = inner.left() + c as f32 * cw;
        p.line_segment([pos2(x, inner.top()), pos2(x, inner.bottom())], Stroke::new(1.0, t.gridline));
    }
    p.rect_stroke(thumb, 4.0, edge, StrokeKind::Inside);
    let galley = p.layout(label.to_string(), theme::ui_font(12.5), t.text, rect.width());
    p.galley(pos2(rect.left(), thumb.bottom() + 6.0), galley, t.text);
    resp
}

/// Blank workbook and the built-in samples.
fn new_tiles(app: &mut SheetApp, ui: &mut Ui, out: &mut Outcome) {
    let lang = app.ui.language;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(18.0, 14.0);
        if tile(ui, lang.tr("Blank workbook"), None).clicked() {
            app.run_or_alert("file.new", json!({}));
            out.close = true;
        }
        for (i, (name, title)) in gridcraft_engine::sample::SAMPLES.iter().enumerate() {
            if tile(ui, lang.tr(title), Some(i)).clicked() {
                app.run_or_alert("file.new", json!({"sample": name}));
                out.close = true;
            }
        }
    });
}

/// File name and folder of a recent path, split as text.
pub(crate) fn split_path(path: &str) -> (String, String) {
    let p = std::path::Path::new(path);
    let name = p.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or(path).to_string();
    let folder = p.parent().and_then(std::path::Path::to_str).unwrap_or("").to_string();
    (name, folder)
}

/// Width of the column that tells when a recent workbook was last changed.
const MODIFIED_W: f32 = 150.0;

/// The Recent heading, with Clear all at its end while the list has workbooks (as KhianKrub's and
/// PhutKrub's).
fn recent_heading(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    let width = ui.available_width().min(CONTENT_W);
    ui.add_space(6.0);
    ui.allocate_ui_with_layout(vec2(width, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.label(RichText::new(lang.tr("Recent")).font(theme::ui_bold(15.0)).color(t.text));
        if !app.ui.recent.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(lang.tr("Clear all"))
                    .on_hover_text(lang.tr("Take every workbook off this list. The files stay where they are."))
                    .clicked()
                {
                    app.clear_recent();
                }
            });
        }
    });
    ui.add_space(8.0);
}

/// Recent workbooks, newest first, each with when it was last changed. Opening one is the user's
/// explicit choice. Each row has an ✕ (shown while pointed at) and a right-click menu to take it
/// off the list; neither touches the file itself.
fn recent_list(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    if app.ui.recent.is_empty() {
        dim(ui, lang.tr("No recent workbooks yet."));
        return;
    }
    let width = ui.available_width().min(CONTENT_W);
    // What the file system has said so far; the rest arrives in later frames (see `RecentFiles`).
    let known = bs.recent.known(ui.ctx(), &app.ui.recent);
    // The web build has no files to ask about, and a narrow window leaves the names their room.
    let modified_w = if cfg!(target_arch = "wasm32") || width < 420.0 { 0.0 } else { MODIFIED_W };
    if modified_w > 0.0 {
        let (head, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
        ui.painter().text(
            pos2(head.right() - modified_w, head.center().y),
            Align2::LEFT_CENTER,
            lang.tr("Modified"),
            theme::ui_font(11.5),
            t.text_dim,
        );
    }
    let now = crate::now_ms() / 1000.0;
    for path in app.ui.recent.clone() {
        let (name, folder) = split_path(&path);
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect, 4.0, t.hover);
        }
        icons::paint(p, Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(20.0, 20.0)), Icon::Book, t.text);
        // A long name or folder stops short of the column instead of running under it.
        let room = if modified_w > 0.0 { rect.right() - modified_w - 14.0 } else { rect.right() };
        let text = p.with_clip_rect(Rect::from_min_max(rect.min, pos2(room, rect.bottom())).intersect(p.clip_rect()));
        text.text(pos2(rect.left() + 42.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &name, theme::ui_font(13.5), t.text);
        text.text(pos2(rect.left() + 42.0, rect.center().y + 9.0), Align2::LEFT_CENTER, &folder, theme::ui_font(11.5), t.text_dim);
        if modified_w > 0.0 {
            let (words, color) = match known.get(&path) {
                Some(Modified::At(seconds)) => (age(lang, now - seconds), t.text_dim),
                Some(Modified::Unknown) => (lang.tr("Not available").to_string(), t.text_disabled),
                None => (String::new(), t.text_dim),
            };
            p.text(pos2(rect.right() - modified_w, rect.center().y), Align2::LEFT_CENTER, words, theme::ui_font(12.0), color);
        }
        // The ✕ at the row's end, while the row is pointed at.
        let mut remove = false;
        if ui.rect_contains_pointer(rect) {
            let x_rect = Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), vec2(26.0, 26.0));
            let x = ui.interact(x_rect, resp.id.with("remove"), Sense::click());
            x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.tr("Remove from list")));
            if x.hovered() {
                ui.painter().rect_filled(x_rect, 4.0, t.pressed);
            }
            icons::paint(ui.painter(), Rect::from_center_size(x_rect.center(), vec2(14.0, 14.0)), Icon::Close, t.text_dim);
            remove = x.on_hover_text(lang.tr("Remove from list")).clicked();
        }
        let resp = resp.on_hover_text(&path);
        let mut open = !remove && resp.clicked();
        let mut clear = false;
        resp.context_menu(|ui| {
            if crate::widgets::named_icon_menu_item(ui, "open", lang.tr("Open"), 190.0).clicked() {
                open = true;
                ui.close();
            }
            if crate::widgets::named_icon_menu_item(ui, "close", lang.tr("Remove from list"), 190.0).clicked() {
                remove = true;
                ui.close();
            }
            ui.separator();
            if crate::widgets::named_icon_menu_item(ui, "delete", lang.tr("Clear all"), 190.0).clicked() {
                clear = true;
                ui.close();
            }
        });
        if remove {
            app.forget_recent(&path);
        } else if clear {
            app.clear_recent();
            return;
        } else if open {
            app.open_path(&path);
            if app.session.active().and_then(|d| d.path.as_deref()) == Some(path.as_str()) {
                out.close = true;
            }
        }
    }
}

/// What the file system said about a recent workbook. The web has no file system to ask, so
/// nothing makes these there.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
enum Modified {
    /// When it was last changed, in seconds since 1970.
    At(f64),
    /// It can't be reached: moved, deleted, or on a drive that is away.
    Unknown,
}

/// One thread at a time asks about recent workbooks, so a drive that never answers holds up one
/// thread, not one for every time the view is opened.
static ASKING: AtomicBool = AtomicBool::new(false);

/// When the listed workbooks were last changed, as far as the file system has answered.
///
/// Asking can take long (a network drive that is asleep, a share that is away), so it is never
/// done while drawing: a thread asks, and the list shows each answer as it comes back. Only the
/// files' metadata is read. A view opened anew asks anew.
#[derive(Clone, Debug, Default)]
pub struct RecentFiles {
    /// The list the answers are for.
    asked: Vec<String>,
    found: Arc<Mutex<HashMap<String, Modified>>>,
}

impl RecentFiles {
    /// What is known this frame about the files in `recent`; starts asking when the list is new.
    fn known(&mut self, ctx: &egui::Context, recent: &[String]) -> HashMap<String, Modified> {
        if self.asked != recent && !ASKING.swap(true, Ordering::SeqCst) {
            self.asked = recent.to_vec();
            if !ask(ctx.clone(), recent.to_vec(), self.found.clone()) {
                ASKING.store(false, Ordering::SeqCst);
            }
        }
        self.found.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Starts the thread that asks. Returns whether it started.
#[cfg(not(target_arch = "wasm32"))]
fn ask(ctx: egui::Context, paths: Vec<String>, found: Arc<Mutex<HashMap<String, Modified>>>) -> bool {
    /// Lets the next list ask, however the thread ends.
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            ASKING.store(false, Ordering::SeqCst);
        }
    }
    let asking = std::thread::Builder::new().name("gridcraft-recent-files".into()).spawn(move || {
        let _done = Done;
        for path in paths {
            let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
            let answer = changed.map_or(Modified::Unknown, |since| Modified::At(since.as_secs_f64()));
            found.lock().unwrap_or_else(PoisonError::into_inner).insert(path, answer);
            ctx.request_repaint();
        }
    });
    asking.is_ok()
}

/// The web build has no file system to ask.
#[cfg(target_arch = "wasm32")]
fn ask(_ctx: egui::Context, _paths: Vec<String>, _found: Arc<Mutex<HashMap<String, Modified>>>) -> bool {
    false
}

/// How long ago, in words. The clock's time zone isn't known here, so the list tells ages rather
/// than dates, which could be a day out. From two days on the counts are never one, so each
/// language needs one form of "days", "weeks", "months" and "years".
fn age(lang: Language, seconds: f64) -> String {
    const DAY: f64 = 86_400.0;
    let s = if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
    let counted = |pattern: &str, n: f64| lang.tr(pattern).replace("{n}", &(n.floor() as u64).to_string());
    if s < 60.0 {
        lang.tr("Just now").to_string()
    } else if s < 3600.0 {
        counted("{n} min ago", s / 60.0)
    } else if s < DAY {
        counted("{n} h ago", s / 3600.0)
    } else if s < 2.0 * DAY {
        lang.tr("Yesterday").to_string()
    } else if s < 14.0 * DAY {
        counted("{n} days ago", s / DAY)
    } else if s < 61.0 * DAY {
        counted("{n} weeks ago", s / (7.0 * DAY))
    } else if s < 731.0 * DAY {
        counted("{n} months ago", s / (30.44 * DAY))
    } else {
        counted("{n} years ago", s / (365.25 * DAY))
    }
}

/// A large clickable row (icon, title, one-line description).
fn action_row(ui: &mut Ui, icon: Icon, title: &str, detail: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width().min(CONTENT_W);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 4.0, t.hover);
    }
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(24.0, 24.0)), icon, t.text);
    p.text(pos2(rect.left() + 52.0, rect.center().y - 9.0), Align2::LEFT_CENTER, title, theme::ui_bold(13.5), t.text);
    p.text(pos2(rect.left() + 52.0, rect.center().y + 10.0), Align2::LEFT_CENTER, detail, theme::ui_font(12.0), t.text_dim);
    resp
}

/// A bordered square command button (Browse…, Print, Protect Workbook).
fn square_button(ui: &mut Ui, icon: Icon, label: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 88.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let p = ui.painter();
    p.rect_filled(rect, 6.0, if resp.hovered() { t.hover } else { t.ribbon });
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if resp.hovered() { t.accent } else { t.ribbon_border }), StrokeKind::Inside);
    icons::paint(p, Rect::from_center_size(pos2(rect.center().x, rect.top() + 32.0), vec2(30.0, 30.0)), icon, t.text);
    let galley = p.layout(label.to_string(), theme::ui_font(12.0), t.text, rect.width() - 8.0);
    p.galley(pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 56.0), galley, t.text);
    resp
}

// ---------------------------------------------------------------- pages

fn open_page(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    let before = app.session.active().map(|d| d.uid);
    drive::open_places(app, ui);
    if app.session.active().map(|d| d.uid) != before {
        out.close = true;
    }
    ui.add_space(22.0);
    recent_heading(app, ui);
    recent_list(app, ui, bs, out);
}

/// Review › Protect Workbook and File › Info › Protect Workbook: the protect dialog (with an
/// optional password) when the structure is open; when it's locked, the password prompt if one
/// was set, else unprotect right away.
pub fn protect_workbook(app: &mut SheetApp) {
    let (on, password) = app.session.active().map(|d| (d.wb.protected_structure, d.wb.structure_password.is_some())).unwrap_or((false, false));
    if !on {
        app.open_dialog("protectWorkbook", json!({}));
    } else if password {
        app.open_dialog("unprotectWorkbook", json!({}));
    } else {
        app.run_or_alert("review.protectWorkbook", json!({"on": false}));
    }
}

/// Shows the workbook title, path, sheet count and structure protection, plus editable document properties. Committing a changed field after it loses focus runs `file.properties`.
fn info(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    let Some(d) = app.session.active() else {
        dim(ui, lang.tr("No workbook is open."));
        return;
    };
    let title = d.display_title();
    let path = d.path.clone();
    let sheets = d.wb.sheets.len();
    let protected = d.wb.protected_structure;
    let current: Vec<String> = {
        let pr = &d.wb.props;
        vec![pr.title.clone(), pr.subject.clone(), pr.author.clone(), pr.company.clone(), pr.keywords.clone(), pr.description.clone()]
    };
    ui.horizontal(|ui| {
        icons::paint(ui.painter(), Rect::from_min_size(ui.cursor().min, vec2(28.0, 28.0)), Icon::Book, t.text);
        ui.add_space(38.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(&title).font(theme::ui_bold(16.0)).color(t.text));
            match &path {
                Some(p) => dim(ui, p),
                None => dim(ui, lang.tr("Not saved yet")),
            }
        });
    });
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        if square_button(ui, Icon::Lock, lang.tr("Protect Workbook")).clicked() {
            protect_workbook(app);
        }
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.add_space(14.0);
            ui.label(RichText::new(lang.tr("Protect Workbook")).font(theme::ui_bold(13.5)).color(t.text));
            let text = if protected {
                "Sheet structure is locked: sheets can't be added, moved, renamed or deleted."
            } else {
                "Lock the sheet structure so sheets can't be added, moved, renamed or deleted."
            };
            dim(ui, lang.tr(text));
        });
    });
    ui.add_space(22.0);
    section(ui, lang, "Properties");
    egui::Grid::new("backstage_props").num_columns(2).spacing(vec2(18.0, 8.0)).show(ui, |ui| {
        ui.label(RichText::new(lang.tr("Location")).color(t.text_dim));
        ui.label(path.as_deref().unwrap_or(lang.tr("Not saved yet")));
        ui.end_row();
        ui.label(RichText::new(lang.tr("Sheets")).color(t.text_dim));
        ui.label(sheets.to_string());
        ui.end_row();
        for (i, (key, label)) in PROPERTIES.iter().enumerate() {
            let (Some(draft), Some(saved)) = (bs.props.get_mut(i), current.get(i)) else { continue };
            let label = ui.label(RichText::new(lang.tr(label)).color(t.text_dim));
            let id = ui.make_persistent_id(("backstage_prop", *key));
            // Show the workbook's value unless the field is being edited (undo, another window).
            if !ui.ctx().memory(|m| m.has_focus(id)) {
                draft.clone_from(saved);
            }
            let resp = ui.add(egui::TextEdit::singleline(draft).id(id).desired_width(360.0)).labelled_by(label.id);
            if resp.lost_focus() && draft != saved {
                let mut params = serde_json::Map::new();
                params.insert((*key).to_string(), json!(draft.clone()));
                app.run_or_alert("file.properties", Json::Object(params));
            }
            ui.end_row();
        }
    });
}

/// Draws the Save As type picker and action: xlsx opens the `saveAs` dialog, other types export, and the page closes when the save/export succeeds (or a web download handles it).
fn save_as(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    let lang = app.ui.language;
    dim(ui, lang.tr("Save the workbook under another name or in another folder."));
    ui.add_space(14.0);
    // Web with Google Drive: this device and Drive, side by side.
    drive::save_places(app, ui, bs, out, |app, ui, bs, out| save_controls(app, ui, bs, out, 240.0));
}

/// The type to save as and the button that saves it (desktop) or downloads it (web).
fn save_controls(app: &mut SheetApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome, width: f32) {
    let lang = app.ui.language;
    let fmt = bs.save_format;
    let current = SAVE_TYPES.iter().find(|(ext, _)| *ext == fmt).map_or("Excel Workbook (*.xlsx)", |(_, label)| *label);
    ui.horizontal(|ui| {
        let label = ui.label(lang.tr("Save as type"));
        craft_ui::ComboBox::from_id_salt("backstage_save_type")
            .width(width)
            .selected_text(lang.tr(current))
            .show_ui(ui, |ui| {
                for (ext, label) in SAVE_TYPES {
                    if ui.selectable_label(fmt == ext, lang.tr(label)).clicked() {
                        bs.save_format = ext;
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.add_space(14.0);
    // Desktop: the system Save dialog. Web: the file downloads.
    let web = app.services.pick_save.is_none() && app.services.download.is_some();
    let label = if web { format!("{} (.{fmt})", lang.tr("Download")) } else { lang.tr("Browse…").to_string() };
    if square_button(ui, Icon::OpenFolder, &label).clicked() && app.commit_edit(0, 0, false, false) {
        if fmt == "xlsx" {
            let before = app.session.active().map(|d| (d.path.clone(), d.is_dirty()));
            app.open_dialog("saveAs", json!({}));
            let after = app.session.active().map(|d| (d.path.clone(), d.is_dirty()));
            if after != before || app.services.pick_save.is_none() {
                out.close = true;
            }
        } else if export_as(app, fmt) {
            out.close = true;
        }
    }
    ui.add_space(18.0);
    dim(ui, lang.tr("A CSV file, web page or PDF is a copy: the workbook keeps its own file."));
}

fn export(app: &mut SheetApp, ui: &mut Ui, out: &mut Outcome) {
    let lang = app.ui.language;
    if action_row(ui, Icon::Paper, lang.tr("Create PDF"), lang.tr("Save the sheet as a PDF document that keeps its page layout.")).clicked()
        && export_as(app, "pdf")
    {
        out.close = true;
    }
    ui.add_space(6.0);
    if action_row(ui, Icon::Paper, lang.tr("Create PDF of Selected Cells"), lang.tr("Save only the selected cells as a PDF document.")).clicked()
        && export_selection_pdf(app)
    {
        out.close = true;
    }
    ui.add_space(14.0);
    section(ui, lang, "Change File Type");
    for (fmt, icon, title, detail) in [
        ("csv", Icon::TextColumns, "CSV (Comma delimited)", "Save the active sheet as comma-separated text."),
        ("html", Icon::Link, "Web Page (.html)", "Save the workbook as a web page."),
    ] {
        if action_row(ui, icon, lang.tr(title), lang.tr(detail)).clicked() && export_as(app, fmt) {
            out.close = true;
        }
    }
}

/// Exports only the selected cells of the active sheet as a PDF (the print area is ignored):
/// through the save picker on the desktop, as a browser download on the web.
pub fn export_selection_pdf(app: &mut SheetApp) -> bool {
    if !app.commit_edit(0, 0, false, false) {
        return false;
    }
    let Some(range) = selected_print_range(app) else { return false };
    let params = json!({"sheets": "active", "range": range});
    if app.services.pick_save.is_some() {
        app.export_pdf_with_picker(params);
        return true;
    }
    match app.run("file.exportPdf", params) {
        Ok(_) => true,
        Err(e) => {
            app.message = Some(("KhitKrub".into(), crate::clean_error(&e)));
            false
        }
    }
}

/// Exports the active workbook as `pdf`, `csv` or `html`: through the save picker on the desktop,
/// as a browser download on the web. Returns whether a file was written or handed over.
pub fn export_as(app: &mut SheetApp, fmt: &str) -> bool {
    if !app.commit_edit(0, 0, false, false) {
        return false;
    }
    let id = match fmt {
        "pdf" => "file.exportPdf",
        "csv" => "file.exportCsv",
        "html" => "file.exportHtml",
        _ => return false,
    };
    let title = app.session.active().map(|d| d.display_title()).unwrap_or_else(|| "Book1".into());
    let stem = std::path::Path::new(&title).file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Book1").to_string();
    if let Some(pick) = &app.services.pick_save {
        let Some(path) = pick(&app.save_suggestion(&format!("{stem}.{fmt}"))) else { return false };
        // The picker may suggest a workbook extension; the export writes the chosen format.
        let path = std::path::Path::new(&path).with_extension(fmt).to_string_lossy().into_owned();
        return match app.run(id, json!({"path": path})) {
            Ok(_) => true,
            Err(e) => {
                app.message = Some(("KhitKrub".into(), crate::clean_error(&e)));
                false
            }
        };
    }
    if app.services.download.is_none() {
        app.message = Some(("KhitKrub".into(), "Exporting needs a file picker, which this window doesn't have.".into()));
        return false;
    }
    if fmt == "pdf" {
        // Without a path the PDF comes back as bytes, which `SheetApp::run` hands to the browser.
        return match app.run(id, json!({})) {
            Ok(_) => true,
            Err(e) => {
                app.message = Some(("KhitKrub".into(), crate::clean_error(&e)));
                false
            }
        };
    }
    app.store_view_state();
    match app.session.run("file.saveBytes", json!({"format": fmt})) {
        Ok(r) => {
            let bytes = r.get("base64").and_then(Json::as_str).and_then(gridcraft_engine::io::base64_decode);
            let name = r.get("name").and_then(Json::as_str).map_or_else(|| format!("{stem}.{fmt}"), str::to_string);
            match (bytes, &app.services.download) {
                (Some(b), Some(dl)) => {
                    dl(&name, &b);
                    true
                }
                _ => false,
            }
        }
        Err(e) => {
            app.message = Some(("KhitKrub".into(), crate::clean_error(&e)));
            false
        }
    }
}

/// File › About (the page Excel calls Account): product information and the About window, like KhianKrub's.
fn account(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    section(ui, lang, "Product Information");
    ui.label(RichText::new(lang.tr("KhitKrub")).font(theme::ui_bold(16.0)).color(t.text));
    ui.add_space(8.0);
    egui::Grid::new("backstage_account").num_columns(2).spacing(vec2(18.0, 8.0)).show(ui, |ui| {
        for (label, value) in
            [("Version", crate::APP_VERSION.to_string()), ("Platform", platform()), ("Licence", env!("CARGO_PKG_LICENSE").to_string())]
        {
            ui.label(RichText::new(lang.tr(label)).color(t.text_dim));
            ui.label(value);
            ui.end_row();
        }
    });
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        if square_button(ui, Icon::Info, lang.tr("About KhitKrub")).clicked() {
            app.open_dialog("about", json!({}));
        }
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.add_space(14.0);
            ui.label(RichText::new(lang.tr("About KhitKrub")).font(theme::ui_bold(13.5)).color(t.text));
            dim(ui, lang.tr("Version, contributors and the AI models that helped"));
        });
    });
}

#[cfg(test)]
mod drive_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_are_told_in_words() {
        const DAY: f64 = 86_400.0;
        for (seconds, words) in [
            (0.0, "Just now"),
            (59.9, "Just now"),
            (60.0, "1 min ago"),
            (150.0, "2 min ago"),
            (3600.0, "1 h ago"),
            (23.9 * 3600.0, "23 h ago"),
            (DAY, "Yesterday"),
            (1.99 * DAY, "Yesterday"),
            // From here on a count is never one.
            (2.0 * DAY, "2 days ago"),
            (13.9 * DAY, "13 days ago"),
            (14.0 * DAY, "2 weeks ago"),
            (60.9 * DAY, "8 weeks ago"),
            (61.0 * DAY, "2 months ago"),
            (730.9 * DAY, "24 months ago"),
            (731.0 * DAY, "2 years ago"),
            (4000.0 * DAY, "10 years ago"),
            // A clock that is behind the file's, or a number that isn't one.
            (-5.0, "Just now"),
            (f64::NAN, "Just now"),
            (f64::NEG_INFINITY, "Just now"),
            (f64::INFINITY, "Just now"),
        ] {
            assert_eq!(age(Language::En, seconds), words, "{seconds}");
        }
        assert!(age(Language::En, f64::MAX).ends_with(" years ago"));
        // Other languages put the count where their own words want it.
        for lang in Language::ALL {
            assert!(age(lang, 3.0 * DAY).contains('3'), "{lang:?}: {}", age(lang, 3.0 * DAY));
            for seconds in [10.0, 600.0, 7200.0, 1.5 * DAY, 5.0 * DAY, 30.0 * DAY, 200.0 * DAY, 2000.0 * DAY] {
                let words = age(lang, seconds);
                assert!(!words.is_empty() && !words.contains('{'), "{lang:?} {seconds}: {words}");
            }
        }
    }

    #[test]
    fn the_recent_list_learns_when_its_files_were_last_changed() {
        let dir = std::env::temp_dir().join(format!("gridcraft-recent-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let there = dir.join("There.xlsx").to_string_lossy().into_owned();
        let gone = dir.join("Gone.xlsx").to_string_lossy().into_owned();
        std::fs::write(&there, b"a file, if not a workbook").unwrap();
        let ctx = egui::Context::default();
        let recent = vec![there.clone(), gone.clone()];
        let mut files = RecentFiles::default();
        // Nothing is read while drawing: the answers arrive from a thread, in later frames.
        let mut known = HashMap::new();
        for _ in 0..2_000 {
            known = files.known(&ctx, &recent);
            if known.len() == recent.len() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(known.get(&there), Some(Modified::At(seconds)) if *seconds > 1.0e9), "{known:?}");
        assert_eq!(known.get(&gone), Some(&Modified::Unknown));
        // The same list is not asked about twice; an empty one is never asked about.
        assert_eq!(files.known(&ctx, &recent), known);
        assert!(RecentFiles::default().known(&ctx, &[]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_ids_round_trip_and_unknown_ids_are_refused() {
        for page in Page::ALL {
            assert_eq!(Page::parse(page.id()), Some(page));
        }
        assert_eq!(Page::parse(" SAVEAS "), Some(Page::SaveAs));
        assert_eq!(Page::parse("feedback"), None);
        assert_eq!(Page::parse(""), None);
    }

    #[test]
    fn recent_paths_split_without_touching_the_disk() {
        assert_eq!(split_path("/home/me/Budget.xlsx"), ("Budget.xlsx".into(), "/home/me".into()));
        assert_eq!(split_path("Budget.xlsx"), ("Budget.xlsx".into(), "".into()));
    }
}
