//! The menu the File button drops (owner, 2026-12-24): new, open and recent workbooks, save,
//! export and print, the workbook's own pages, the settings and Close. What opens a page opens it
//! in a window over the sheet ([`super::show`]).

use egui::{Color32, Painter, Rect, Ui};
use krub_icons::file_menu as rows;
use serde_json::json;

use super::{Page, export_as, export_selection_pdf, protect_workbook, split_path};
use crate::SheetApp;
use crate::i18n::Language;

/// The most recent workbooks in the menu; the Open page lists them all.
pub(crate) const RECENT: usize = 10;

/// The menu under the File button `button`.
pub(crate) fn menu(app: &mut SheetApp, button: &egui::Response) {
    let ask = std::mem::take(&mut app.file.ask_menu);
    let (shown, picked) = rows::show(button, ask, |ui| items(app, ui));
    app.file.menu = shown;
    if let Some(id) = picked.flatten() {
        act(app, id);
        button.ctx.request_repaint();
    }
}

/// Whether this is the browser's version, or a window set up as one.
pub(super) fn web(app: &SheetApp) -> bool {
    cfg!(target_arch = "wasm32") || app.services.browser_recovery.is_some() || app.services.google_drive.is_some()
}

/// The menu's rows, group by group. In the browser one Save page offers both places, there are no
/// recent files to reopen, and no window to close.
pub(crate) fn groups(web: bool) -> [Vec<&'static str>; 5] {
    let own = |browser: &[&'static str], desktop: &[&'static str]| if web { browser.to_vec() } else { desktop.to_vec() };
    [
        own(&["blank", "new", "open"], &["blank", "new", "open", "recent"]),
        own(&["saveAs", "export", "print"], &["save", "saveAs", "export", "print"]),
        vec!["info", "protect", "recover"],
        own(&["settings", "commands", "about"], &["settings", "commands", "update", "about"]),
        own(&[], &["close"]),
    ]
}

/// A row's words, for the macOS menu bar.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn label(id: &str, lang: Language) -> &'static str {
    item(id, lang, false).1
}

/// A row's icon, words and shortcut.
fn item(id: &str, lang: Language, web: bool) -> (&'static str, &'static str, String) {
    let icon = match id {
        "blank" => "new",
        "new" => "template",
        // In the browser the Save page is the only save entry, so it shows Save's icon.
        "saveAs" if web => "save",
        id => id,
    };
    let icon = krub_icons::file_panel::tile_icon(icon).unwrap_or("about");
    let (label, keys) = match id {
        "blank" => (lang.tr_or("New Blank Workbook", "New Workbook"), keys("N", false)),
        "new" => (lang.tr_or("New from Template…", "New"), String::new()),
        "open" => (lang.tr("Open…"), keys("O", false)),
        "recent" => (lang.tr_or("Open Recent", "Recent"), String::new()),
        "save" => (lang.tr("Save"), keys("S", false)),
        "saveAs" if web => (lang.tr("Save"), keys("S", false)),
        "saveAs" => (lang.tr("Save As…"), keys("S", true)),
        "export" => (lang.tr("Export"), String::new()),
        "print" => (lang.tr("Print…"), keys("P", false)),
        "info" => (lang.tr_or("Workbook information…", "Info"), String::new()),
        "protect" => (lang.tr("Protect Workbook…"), String::new()),
        "recover" => (lang.tr_or("Recover drafts…", "Recover"), String::new()),
        "settings" => (lang.tr_or("Settings…", "Options"), String::new()),
        "commands" => (lang.tr_or("Search commands…", "Search commands"), String::new()),
        "update" => (lang.tr("Check for Updates…"), String::new()),
        "close" => (lang.tr_or("Close File", "Close"), keys("W", false)),
        _ => (lang.tr("About KhitKrub"), String::new()),
    };
    (icon, label, keys)
}

/// ⌘N, or Ctrl+N where that is how shortcuts are written.
fn keys(letter: &str, shift: bool) -> String {
    match (cfg!(target_os = "macos"), shift) {
        (true, true) => format!("⇧⌘{letter}"),
        (true, false) => format!("⌘{letter}"),
        (false, true) => format!("Ctrl+Shift+{letter}"),
        (false, false) => format!("Ctrl+{letter}"),
    }
}

fn items(app: &mut SheetApp, ui: &mut Ui) -> Option<&'static str> {
    let (web, lang) = (web(app), app.ui.language);
    let has_workbook = app.session.active().is_some();
    let mut picked = None;
    for (i, group) in groups(web).into_iter().enumerate() {
        if i > 0 && !group.is_empty() {
            ui.separator();
        }
        for id in group {
            let (icon, label, shortcut) = item(id, lang, web);
            let live = has_workbook || !matches!(id, "save" | "saveAs" | "export" | "print" | "info" | "protect" | "close");
            match id {
                "recent" => rows::submenu(ui, live, &paint_icon, icon, label, |ui| recent_items(app, ui)),
                "export" => rows::submenu(ui, live, &paint_icon, icon, label, |ui| export_items(app, ui)),
                _ => {
                    if rows::row_if(ui, live, &paint_icon, icon, label, &shortcut) {
                        picked = Some(id);
                    }
                }
            }
        }
    }
    picked
}

pub(super) fn paint_icon(p: &Painter, r: Rect, icon: &str, ink: Color32) {
    if icon == "about" {
        krub_icons::logo::paint(p, r, krub_icons::logo::App::KhitKrub, 1.0);
    } else {
        krub_icons::paint_named(p, r, icon, ink, false, false);
    }
}

/// Open Recent: the last workbooks, then the page with the whole list, where one can be taken off
/// it, and Clear all.
fn recent_items(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    if app.ui.recent.is_empty() {
        rows::nothing(ui, lang.tr("No recent workbooks yet."));
        return;
    }
    for path in app.ui.recent.iter().take(RECENT).cloned().collect::<Vec<_>>() {
        let name = rows::shorten(&split_path(&path).0, 44);
        if ui.push_id(&path, |ui| rows::row(ui, &paint_icon, "file", &name, "")).inner {
            app.open_path(&path);
        }
    }
    ui.separator();
    if rows::row(ui, &paint_icon, "recent", lang.tr_or("All recent workbooks…", "More workbooks"), "") {
        app.open_backstage(Page::Open);
    }
    if rows::row(ui, &paint_icon, "delete", lang.tr("Clear all"), "") {
        app.clear_recent();
    }
}

/// The formats of Export: id, English words and file ending.
pub(crate) const EXPORTS: [(&str, &str, &str); 4] = [
    ("pdf", "Create PDF", ".pdf"),
    ("selection", "Create PDF of Selected Cells", ".pdf"),
    ("csv", "CSV (Comma delimited)", ".csv"),
    ("html", "Web Page", ".html"),
];

pub(crate) fn export_label(lang: Language, format: &str, label: &'static str) -> &'static str {
    if format == "html" { lang.tr_or(label, "Web Page (.html)") } else { lang.tr(label) }
}

/// Exports a copy in `format`; the native dialog asks where.
pub(crate) fn export(app: &mut SheetApp, format: &str) {
    if format == "selection" {
        export_selection_pdf(app)
    } else {
        export_as(app, format)
    };
}

/// Export: a copy in each format.
fn export_items(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let (red, green, orange) = (Color32::from_rgb(0xDC, 0x26, 0x26), Color32::from_rgb(0x15, 0x80, 0x3D), Color32::from_rgb(0xEA, 0x58, 0x0C));
    for (format, label, ending) in EXPORTS {
        let (colour, tag) = match format {
            "csv" => (green, "CSV"),
            "html" => (orange, "HTM"),
            _ => (red, "PDF"),
        };
        let label = export_label(lang, format, label);
        if format == "csv" {
            ui.separator();
        }
        if rows::format_row(ui, colour, tag, crate::theme::ui_bold, label, ending) {
            export(app, format);
        }
    }
}

/// Whether Save As asks which place first: this device or Google Drive, and which type.
fn save_places(app: &SheetApp) -> bool {
    web(app) || app.services.pick_save.is_none()
}

/// Save As: the system's own dialog, or the page with the places to save to.
pub(crate) fn save_as(app: &mut SheetApp) {
    if save_places(app) {
        app.open_backstage(Page::SaveAs);
    } else if app.commit_edit(0, 0, false, false) {
        app.open_dialog("saveAs", json!({}));
    }
}

/// Carry out the menu's row `id`, or open its page.
pub(crate) fn act(app: &mut SheetApp, id: &str) {
    match id {
        "blank" => app.run_or_alert("file.new", json!({})),
        "new" => app.open_backstage(Page::New),
        "open" if web(app) || app.services.pick_open.is_none() => app.open_backstage(Page::Open),
        "open" => app.open_dialog("open", json!({})),
        "save" => {
            if !app.commit_edit(0, 0, false, false) {
                return;
            }
            if app.session.active().is_some_and(|d| d.path.is_some()) {
                app.run_or_alert("file.save", json!({}));
            } else {
                save_as(app);
            }
        }
        "saveAs" => save_as(app),
        "print" => app.open_backstage(Page::Print),
        "info" => app.open_backstage(Page::Info),
        "protect" => protect_workbook(app),
        "recover" => app.open_backstage(Page::Recover),
        "settings" => app.open_backstage(Page::Options),
        "commands" => app.open_dialog("commandSearch", json!({})),
        "update" => app.run_or_alert("app.checkForUpdates", json!({})),
        // Asks Save / Don't Save / Cancel first when there are unsaved changes.
        "close" => {
            if app.commit_edit(0, 0, false, false) {
                app.run_or_alert("file.close", json!({}));
            }
        }
        _ => app.open_dialog("about", json!({})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The browser's menu has one Save (both places) and no recent files or Close; the desktop
    /// has them all.
    #[test]
    fn the_browsers_menu_has_one_save_and_no_close() {
        let web = groups(true).concat();
        assert_eq!(web, ["blank", "new", "open", "saveAs", "export", "print", "info", "protect", "recover", "settings", "commands", "about"]);
        let desktop = groups(false).concat();
        for id in ["recent", "save", "saveAs", "update", "close"] {
            assert!(desktop.contains(&id), "{id}");
        }
        for id in desktop {
            let thai = item(id, Language::Th, false).1;
            assert!(thai.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c)), "{id}: {thai}");
        }
    }

    /// A language without the menu's newer words shows the ones it has.
    #[test]
    fn other_languages_fall_back_to_the_older_words() {
        assert_eq!(item("settings", Language::En, false).1, "Settings…");
        assert_eq!(item("settings", Language::De, false).1, Language::De.tr("Options"));
    }
}
