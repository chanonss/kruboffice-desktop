//! KaeKrub: what the bar's File button opens (owner, 2026-12-24), as in the other KrubOffice apps: a menu, and over the
//! document the floating windows two of its rows ask for. Settings… is a panel with a tile for each category, back,
//! forward and a search; Document information… is a small window. Nothing covers the document, which can be worked on
//! while a window is open. The menu and the windows are `krub_icons::file_menu` and `krub_icons::file_windows`, shared by
//! the apps. Every row runs a registered command or opens a tool group, so File adds no behaviour of its own.

use craft::menu::{Builtin, CommandRef, ItemKind, Node};
use craft::ui::contract::overlay::on_own_layer;
use craft::ui::runtime::commands::{FireSource, fire, resolve};
use craft::ui::runtime::overlay::{OpenFilter, any_open};
use egui::accesskit::Role;
use egui::{Align2, Color32, Context, Event, FontFamily, FontId, Key, Painter, Rect, Ui, ViewportCommand};
use krub_icons::file_windows::{self, Look, Windows};
use krub_icons::{file_menu as rows, file_panel as parts};

use crate::PdfCraftApp;
use crate::panels::human_size;

pub(crate) const CONTEXT: &str = "KaeKrub ribbon";

/// The windows of File.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    /// The document's name, pages, size and place.
    Info,
    /// The settings; `PdfCraftApp::preferences` holds what they show.
    Settings,
}

/// What File keeps between frames.
#[derive(Default)]
pub(crate) struct FileUi {
    page: Option<Page>,
    pub(crate) windows: Windows,
    /// The File button as the bar drew it in this frame: the menu under it is drawn with File's windows, once a frame,
    /// while the bar is drawn again to be measured.
    button: Option<egui::Response>,
    /// Open the menu when the File button is drawn next.
    ask_menu: bool,
    /// The menu was open in the last frame.
    menu: bool,
    /// The keyboard is the window's, not the document's: until the document is clicked.
    keys: bool,
}

impl FileUi {
    /// Whether the keyboard belongs to a window of File rather than to the document.
    pub(crate) fn has_keys(&self) -> bool {
        self.page.is_some() && self.keys
    }

    pub(crate) fn menu_open(&self) -> bool {
        self.ask_menu || self.menu
    }

    pub(crate) fn set_button(&mut self, button: egui::Response) {
        self.button = Some(button);
    }

    /// Opens the menu with the next frame.
    pub(crate) fn ask_menu(&mut self) {
        self.ask_menu = true;
    }
}

/// What a row asked for, run once the menu is drawn.
enum Asked {
    Command(&'static str),
    Group(&'static str),
    Recent(String),
    /// A row of All menus.
    Fire(CommandRef),
    Info,
    Start,
}

/// A row of Export: its picture, its English name, and what it runs.
type ExportRow = (Picture, &'static str, Run);

enum Picture {
    /// A page in the format's colour with its tag.
    Format(Color32, &'static str),
    Icon(&'static str),
}

enum Run {
    Command(&'static str),
    Group(&'static str),
}

const BLUE: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
const ORANGE: Color32 = Color32::from_rgb(0xC2, 0x41, 0x0C);
const GREEN: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
const SLATE: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);
const RED: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);

/// Export's rows: office documents, pictures and the web, PDF for special jobs.
const EXPORT: [&[ExportRow]; 3] = [
    &[
        (Picture::Format(BLUE, "DOC"), "Microsoft Word (.docx)", Run::Command("export.docx")),
        (Picture::Format(ORANGE, "PPT"), "Presentation (.pptx)", Run::Command("export.pptx")),
        (Picture::Format(SLATE, "RTF"), "Rich Text Format (.rtf)", Run::Command("export.rtf")),
    ],
    &[
        (Picture::Format(GREEN, "PNG"), "Image (PNG)", Run::Command("export.image")),
        (Picture::Icon("picture"), "Export all images", Run::Command("export.all_images")),
        (Picture::Format(ORANGE, "WEB"), "HTML web page", Run::Command("export.html")),
        (Picture::Format(SLATE, "TXT"), "Text (plain)", Run::Command("export.text")),
    ],
    &[
        (Picture::Format(RED, "PDF"), "PDF/A", Run::Group("standards")),
        (Picture::Icon("compress-pictures"), "Smaller PDF", Run::Group("compress")),
        (Picture::Icon("lock"), "PDF with a password", Run::Group("protect")),
        (Picture::Icon("printPreview"), "Searchable PDF", Run::Command("ocr.recognize")),
    ],
];

pub(crate) fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Draws the icon `name`; `about` is KaeKrub's own mark.
pub(crate) fn paint_icon(p: &Painter, r: Rect, name: &str, ink: Color32) {
    if name == "about" {
        let side = r.width().min(r.height());
        let tile = Rect::from_center_size(r.center(), egui::Vec2::splat(side));
        p.rect_filled(tile, side * 0.24, super::ribbon::CINNABAR_INK);
        p.text(tile.center(), Align2::CENTER_CENTER, "ก", semibold(side * 0.72), Color32::WHITE);
    } else {
        krub_icons::paint_named(p, r, name, ink, false, false);
    }
}

/// The icon of the menu's row `id`, the same in every KrubOffice app.
fn row_icon(id: &str) -> &'static str {
    parts::tile_icon(id).unwrap_or("about")
}

impl PdfCraftApp {
    /// Shows `page`'s window in place of the one that shows. The keyboard goes with it.
    pub(crate) fn open_file_page(&mut self, page: Page) {
        if page != Page::Settings {
            self.preferences = None;
        }
        self.file.page = Some(page);
        self.file.keys = true;
    }

    /// Closes File's window.
    pub(crate) fn close_file_page(&mut self) {
        self.file.page = None;
        self.file.keys = false;
        self.preferences = None;
    }

    /// A command that runs takes the place of the document's information; the settings stay while the document is
    /// worked on.
    pub(crate) fn command_leaves_file(&mut self) {
        if self.file.page == Some(Page::Info) {
            self.close_file_page();
        }
    }

    /// Escape, when nothing in the document takes it: clears the settings' search, else closes the window. Returns
    /// whether a window was open.
    pub(crate) fn escape_file_page(&mut self) -> bool {
        if self.file.page.is_none() {
            return false;
        }
        if self.file.windows.escape() {
            self.close_file_page();
        }
        true
    }

    /// Before the frame's keys reach the commands: a press says whether the keyboard is the window's or the document's,
    /// and keys pressed in a window leave the document under it alone (⌘W closes the window, not the file).
    pub(crate) fn file_page_keys(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if self.file.menu_open() {
            // What is selected in the document is not the menu's to delete, and nothing is typed into it.
            raw.events.retain(|event| match event {
                Event::Key { key, modifiers, .. } => modifiers.command || menu_takes(*key),
                Event::Text(_) => false,
                _ => true,
            });
            return;
        }
        if self.file.page.is_none() {
            return;
        }
        // An open menu or list has the press, and its keys.
        if egui::Popup::is_any_open(ctx) || any_open(ctx, OpenFilter::Keys) {
            return;
        }
        for event in &raw.events {
            if let Event::PointerButton { pos, pressed: true, .. } = event {
                self.file.keys = file_windows::is_at(ctx, *pos);
            }
        }
        if !self.file.keys || self.modal_open() || self.palette_open {
            return;
        }
        let typing = ctx.text_edit_focused() || crate::menus::text_editing(ctx);
        let focused = ctx.memory(|m| m.focused());
        let (mut escape, mut close) = (false, false);
        raw.events.retain(|event| match event {
            Event::Key { key: Key::Escape, pressed, .. } => {
                escape |= *pressed;
                false
            }
            Event::Key { key: Key::W, pressed, modifiers, .. } if modifiers.command => {
                close |= *pressed;
                false
            }
            Event::Key { key, modifiers, .. } => window_takes(*key, modifiers.command, typing, focused.is_some()),
            Event::Copy | Event::Cut | Event::Paste(_) => typing,
            _ => true,
        });
        if close {
            self.close_file_page();
        } else if escape {
            // Escape leaves a field with what was typed in it; from anywhere else it closes the window.
            match focused.filter(|id| typing && *id != parts::search_id()) {
                Some(field) => ctx.memory_mut(|m| m.surrender_focus(field)),
                None => _ = self.escape_file_page(),
            }
        }
    }
}

/// Whether `key` walks an open menu, picks its row or closes it.
fn menu_takes(key: Key) -> bool {
    use Key::*;
    matches!(key, ArrowLeft | ArrowRight | ArrowUp | ArrowDown | Tab | Enter | Space | Escape | F10)
}

/// Whether `key` does something while a window of File has the keyboard: it edits the field with the keyboard, walks the
/// window's controls, or is a command that is not about the document's content.
fn window_takes(key: Key, command: bool, typing: bool, focused: bool) -> bool {
    use Key::*;
    if command {
        let edits = matches!(key, A | C | V | X | Y | Z | Backspace | Delete | Home | End | ArrowLeft | ArrowRight | ArrowUp | ArrowDown);
        typing && edits || matches!(key, Comma | K | O | P | Q | S)
    } else {
        typing || key == Key::Tab || focused && !matches!(key, Key::Delete | Key::Backspace)
    }
}

/// The menu under the File button `button`.
fn menu(app: &mut PdfCraftApp, button: &egui::Response) {
    let ask = std::mem::take(&mut app.file.ask_menu);
    let ctx = button.ctx.clone();
    let (shown, asked) = rows::show(button, ask, |ui| items(app, ui));
    app.file.menu = shown;
    match asked.flatten() {
        None => return,
        Some(Asked::Command(id)) => app.run_command(&ctx, id),
        Some(Asked::Group(id)) => {
            app.command_leaves_file();
            app.select_tool(&ctx, id);
        }
        Some(Asked::Recent(path)) => app.open_recent(&path),
        Some(Asked::Fire(command)) => fire_row(&ctx, command),
        Some(Asked::Info) => app.open_file_page(Page::Info),
        Some(Asked::Start) => {
            app.command_leaves_file();
            app.active = None;
        }
    }
    ctx.request_repaint();
}

/// Whether the command `id` can run now.
fn live(app: &PdfCraftApp, id: &str) -> bool {
    pdfcraft_engine::commands::command(id).is_some_and(|spec| app.command_enabled(spec))
}

fn items(app: &mut PdfCraftApp, ui: &mut Ui) -> Option<Asked> {
    let ctx = ui.ctx().clone();
    let has_doc = app.active_ids().is_some();
    let mut asked = None;
    // A row for a registered command, with the name and shortcut every other menu gives it.
    let command = |app: &PdfCraftApp, ui: &mut Ui, icon: &str, id: &'static str, asked: &mut Option<Asked>| {
        let shortcut = crate::commands::chord_label(&ctx, id).unwrap_or_default();
        if rows::row_if(ui, live(app, id), &paint_icon, row_icon(icon), &crate::commands::control_label(id), &shortcut) {
            *asked = Some(Asked::Command(id));
        }
    };
    rows::submenu(ui, true, &paint_icon, row_icon("new"), tl_ctx!(CONTEXT, "New"), |ui| {
        for ((id, _, label), icon) in crate::home::start::CREATE.iter().zip(["fileNew", "picture", "sideToSide", "paste"]) {
            if rows::row(ui, &paint_icon, icon, tl_ctx!(CONTEXT, label), "") {
                asked = Some(Asked::Command(id));
            }
        }
    });
    command(app, ui, "open", "file.open", &mut asked);
    rows::submenu(ui, !app.recent.is_empty(), &paint_icon, row_icon("recent"), tl!("Open Recent"), |ui| {
        for file in &app.recent {
            let row = ui.push_id(&file.path, |ui| rows::row(ui, &paint_icon, "file", &rows::shorten(&file.name, 44), ""));
            if row.inner {
                asked = Some(Asked::Recent(file.path.clone()));
            }
        }
        ui.separator();
        if rows::row(ui, &paint_icon, "delete", tl!("Clear Recent Files"), "") {
            asked = Some(Asked::Command("file.clear_recent"));
        }
    });
    ui.separator();
    command(app, ui, "save", "file.save", &mut asked);
    command(app, ui, "saveAs", "file.save_as", &mut asked);
    rows::submenu(ui, has_doc, &paint_icon, row_icon("export"), tl_ctx!(CONTEXT, "Export"), |ui| export_items(app, ui, &mut asked));
    command(app, ui, "print", "print.dialog", &mut asked);
    ui.separator();
    if rows::row_if(ui, has_doc, &paint_icon, row_icon("info"), tl_ctx!(CONTEXT, "Document information…"), "") {
        asked = Some(Asked::Info);
    }
    if rows::row_if(ui, has_doc, &paint_icon, row_icon("protect"), tl_ctx!(CONTEXT, "Protect…"), "") {
        asked = Some(Asked::Group("protect"));
    }
    ui.separator();
    let shortcut = |id| crate::commands::chord_label(&ctx, id).unwrap_or_default();
    if rows::row(ui, &paint_icon, row_icon("settings"), tl!("Settings…"), &shortcut("app.preferences")) {
        asked = Some(Asked::Command("app.preferences"));
    }
    if rows::row(ui, &paint_icon, row_icon("commands"), tl_ctx!(CONTEXT, "Search commands…"), &shortcut("view.palette")) {
        asked = Some(Asked::Command("view.palette"));
    }
    // Every menu the bar had, so each command they reach is still a click away.
    let menus = app.all_menus(&ctx);
    rows::submenu(ui, true, &paint_icon, "list", tl_ctx!(CONTEXT, "All menus"), |ui| {
        if let Some(command) = menu_rows(ui, &menus) {
            asked = Some(Asked::Fire(command));
        }
    });
    if rows::row(ui, &paint_icon, row_icon("about"), tl_ctx!(CONTEXT, "About KaeKrub"), "") {
        asked = Some(Asked::Command("help.about"));
    }
    ui.separator();
    if rows::row_if(ui, app.active.is_some(), &paint_icon, "home", tl_ctx!(CONTEXT, "Start page"), "") {
        asked = Some(Asked::Start);
    }
    command(app, ui, "close", "file.close", &mut asked);
    asked
}

/// The rows of a menu of the bar, drawn as File's own: a check where the row is on, and its keys. Returns the command of
/// the row picked. The library's rows open their submenus in its own menus, which this menu would take for clicks
/// outside it.
fn menu_rows(ui: &mut Ui, nodes: &[Node]) -> Option<CommandRef> {
    let mut picked = None;
    for node in nodes {
        match node {
            Node::Item(item) => {
                let state = resolve(ui.ctx(), item.command.clone());
                // The window's own commands (Quit) are none of the app's: only the model knows their state.
                let live = item.enabled && (state.enabled || Builtin::of(&item.command).is_some());
                let on = state.checked.unwrap_or(matches!(item.kind, ItemKind::Check(true) | ItemKind::Radio(true)));
                let row = rows::entry(ui, live, &item.label, state.chord_text.as_deref().unwrap_or_default(), |ui, r| {
                    if on {
                        paint_icon(ui.painter(), r, "check", ui.visuals().text_color());
                    }
                });
                let row = match &item.tooltip {
                    Some(tip) => row.on_hover_text(tip),
                    None => row,
                };
                let checkable = state.checked.is_some() || !matches!(item.kind, ItemKind::Plain);
                ui.ctx().accesskit_node_builder(row.id, |node| {
                    node.set_role(match item.kind {
                        ItemKind::Check(_) => Role::MenuItemCheckBox,
                        ItemKind::Radio(_) => Role::MenuItemRadio,
                        _ => Role::MenuItem,
                    });
                    if checkable {
                        node.set_toggled(on.into());
                    }
                });
                if row.clicked() {
                    picked = Some(item.command.clone());
                }
            }
            Node::Separator => {
                ui.separator();
            }
            Node::Submenu { label, children, enabled, .. } => {
                let row = rows::submenu_entry(ui, *enabled, &paint_icon, "", label, |ui| {
                    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                        node.set_role(Role::Menu);
                        node.set_label(label.as_str());
                    });
                    picked = menu_rows(ui, children).or(picked.take());
                });
                ui.ctx().accesskit_node_builder(row.id, |node| node.set_role(Role::MenuItem));
            }
            _ => {}
        }
    }
    picked
}

/// Runs a row of All menus: the app's command, or what the menus do to the window themselves.
fn fire_row(ctx: &Context, command: CommandRef) {
    match Builtin::of(&command) {
        Some(Builtin::Quit) => ctx.send_viewport_cmd(ViewportCommand::Close),
        Some(Builtin::Minimize) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
        _ => _ = fire(ctx, command, FireSource::Menu),
    }
}

fn export_items(app: &PdfCraftApp, ui: &mut Ui, asked: &mut Option<Asked>) {
    for (at, group) in EXPORT.iter().enumerate() {
        if at > 0 {
            ui.separator();
        }
        for (picture, label, run) in *group {
            let on = match run {
                Run::Command(id) => live(app, id),
                Run::Group(_) => true,
            };
            let label = tl_ctx!(CONTEXT, label);
            let clicked = match picture {
                Picture::Icon(icon) => rows::row_if(ui, on, &paint_icon, icon, label, ""),
                Picture::Format(colour, tag) => rows::row_with(ui, on, label, "", |ui, r| {
                    let page = Rect::from_center_size(r.center(), egui::vec2(16.0, 20.0));
                    rows::file_type(ui.painter(), page, *colour, tag, semibold);
                }),
            };
            if clicked {
                *asked = Some(match run {
                    Run::Command(id) => Asked::Command(id),
                    Run::Group(id) => Asked::Group(id),
                });
            }
        }
    }
}

/// Draws File's window over the document.
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut Ui) {
    if ui.is_sizing_pass() {
        return;
    }
    let ctx = ui.ctx().clone();
    match app.file.button.take() {
        Some(button) => menu(app, &button),
        None => app.file.menu = false,
    }
    if app.file.page == Some(Page::Info) && app.active_ids().is_none() {
        app.close_file_page();
    }
    app.file.windows.begin(&ctx, app.file.page.is_some());
    let Some(page) = app.file.page else { return };
    let look = Look {
        glass: app.glass.clone(),
        opacity: app.glass_opacity,
        animate: !app.animation_effects.reduced(None),
        top: super::TITLE_H + super::RIBBON_H + 16.0,
        title: semibold(17.0),
    };
    on_own_layer(&ctx, || match page {
        Page::Settings => app.show_settings(&ctx, &look),
        Page::Info => {
            let window = file_windows::Page {
                id: "info",
                title: tl_ctx!(CONTEXT, "Info"),
                close: tl_ctx!(CONTEXT, "Close panel"),
                width: parts::SHORT_W,
                fill: None,
                space: 8,
            };
            let mut windows = std::mem::take(&mut app.file.windows);
            let mut properties = false;
            let closed = windows.page(&ctx, &look, &window, |ui| properties = info(app, ui));
            app.file.windows = windows;
            if properties {
                app.run_command(&ctx, "file.properties");
            } else if closed {
                app.close_file_page();
            }
        }
    });
}

/// The document's name, pages, size and place. Returns whether its properties were asked for.
fn info(app: &PdfCraftApp, ui: &mut Ui) -> bool {
    let Some(doc) = app.active_ids().and_then(|(_, id)| app.session.get(id)) else { return false };
    let (pages, size) = (doc.info.pages.len().to_string(), human_size(doc.bytes.len()));
    let mut lines = vec![("Name", doc.name.as_str()), ("Pages", pages.as_str()), ("Size", size.as_str())];
    if let Some(path) = &doc.path {
        lines.push(("Location", path));
    }
    const NAME_W: f32 = 96.0;
    let colors = krub_icons::kit::Colors::of(ui);
    ui.spacing_mut().item_spacing.y = 10.0;
    for (name, value) in lines {
        ui.horizontal_top(|ui| {
            ui.allocate_ui(egui::vec2(NAME_W, 0.0), |ui| {
                ui.set_width(NAME_W);
                ui.add(egui::Label::new(egui::RichText::new(tl_ctx!(CONTEXT, name)).color(colors.text.gamma_multiply(0.75))).selectable(false));
            });
            ui.vertical(|ui| ui.add(egui::Label::new(egui::RichText::new(value).color(colors.text)).wrap()));
        });
    }
    ui.add_space(6.0);
    krub_icons::kit::Pill::new(&crate::commands::control_label("file.properties")).icon("info").centred().width(220.0).show(ui).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_keeps_the_documents_keys_from_it() {
        for key in [Key::Delete, Key::Backspace, Key::H] {
            assert!(!window_takes(key, false, false, false), "{key:?}");
            assert!(window_takes(key, false, true, true), "{key:?} edits a field");
        }
        for key in [Key::Z, Key::D, Key::F, Key::A] {
            assert!(!window_takes(key, true, false, true), "{key:?} is the document's");
        }
        assert!(window_takes(Key::Tab, false, false, false) && window_takes(Key::Comma, true, false, false));
    }

    #[test]
    fn every_row_of_export_runs_something_and_every_icon_is_drawn() {
        let ctx = Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let r = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(18.0, 18.0));
            let drawn = |name: &str| krub_icons::paint_named(ui.painter(), r, name, Color32::BLACK, false, false);
            for (picture, label, run) in EXPORT.iter().copied().flatten() {
                match run {
                    Run::Command(id) => assert!(pdfcraft_engine::commands::command(id).is_some(), "{label}: {id}"),
                    Run::Group(id) => assert!(pdfcraft_engine::catalog::group(id).is_some(), "{label}: {id}"),
                }
                if let Picture::Icon(name) = picture {
                    assert!(drawn(name), "{name}");
                }
            }
            for name in ["fileNew", "picture", "sideToSide", "paste", "file", "delete", "list", "home"] {
                assert!(drawn(name), "{name}");
            }
            for id in ["new", "open", "recent", "save", "saveAs", "export", "print", "info", "protect", "settings", "commands", "close"] {
                assert!(drawn(row_icon(id)), "{id}");
            }
        });
        out.textures_delta.clear();
    }
}
