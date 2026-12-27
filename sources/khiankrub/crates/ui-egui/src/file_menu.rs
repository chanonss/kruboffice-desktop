//! The menu the File button drops (owner, 2026-12-24): new, open and recent documents, save, export
//! and print, the document's own pages, the settings and Close. What opens a page opens it in a
//! window of [`crate::file_panel`]. How the rows look is `krub_icons::file_menu`, shared by the
//! KrubOffice apps.

use egui::Ui;
use krub_icons::{file_menu as shared, file_panel as parts};
use serde_json::json;

use crate::WordApp;
use crate::file_panel::{paint_icon, show_page};
use crate::theme::medium;

/// The most recent documents in the menu; the Open page lists them all.
const RECENT: usize = 10;

/// The menu under the File button `button`. Returns whether it is open.
pub fn menu(app: &mut WordApp, button: &egui::Response) -> bool {
    let asked = app.file_panel.take_menu_asked();
    let (open, picked) = shared::show(button, asked, |ui| items(app, ui));
    if let Some(id) = picked.flatten() {
        act(app, id);
        button.ctx.request_repaint();
    }
    open
}

/// The menu's rows, group by group. In the browser one Save page offers both places, there are no
/// recent files to reopen, and no window to close.
pub(crate) fn groups(web: bool, updates: bool) -> Vec<Vec<&'static str>> {
    let mut groups = if web {
        vec![vec!["blank", "new", "open"], vec!["saveAs", "export", "print"]]
    } else {
        vec![vec!["blank", "new", "open", "recent"], vec!["save", "saveAs", "export", "print"]]
    };
    groups.push(vec!["info", "protect", "recover"]);
    groups.push(if updates { vec!["settings", "commands", "update", "about"] } else { vec!["settings", "commands", "about"] });
    if !web {
        groups.push(vec!["close"]);
    }
    groups
}

/// A row's icon, words and the command whose shortcut it shows.
pub(crate) fn item(id: &str, web: bool) -> (&'static str, &'static str, &'static str) {
    let icon = match id {
        "blank" => "new",
        "new" => "template",
        // On the web the Save page is the only save entry, so it shows Save's icon.
        "saveAs" if web => "save",
        id => id,
    };
    let icon = parts::tile_icon(icon).unwrap_or("about");
    let (label, command) = match id {
        "blank" => (tl!("New Blank Document"), "file.new"),
        "new" => (tl!("New from Template…"), ""),
        "open" => (tl!("Open…"), "file.open"),
        "recent" => (tl!("Open Recent"), ""),
        "save" => (tl!("Save"), "file.save"),
        "saveAs" if web => (tl!("Save"), "file.save"),
        "saveAs" => (tl!("Save As…"), "file.saveAs"),
        "export" => (tl!("Export"), ""),
        "print" => (tl!("Print…"), "file.print"),
        "info" => (tl!("Document information…"), ""),
        "protect" => (tl!("Protect Document…"), ""),
        "recover" => (tl!("Recover drafts…"), ""),
        "settings" => (tl!("Settings…"), "file.options"),
        "commands" => (tl!("Search commands…"), ""),
        "update" => (tl!("Check for Updates"), ""),
        "close" => (tl!("Close File"), "file.close"),
        _ => (tl!("About KhianKrub"), ""),
    };
    (icon, label, command)
}

fn items(app: &mut WordApp, ui: &mut Ui) -> Option<&'static str> {
    let web = cfg!(target_arch = "wasm32");
    let mut picked = None;
    for (i, group) in groups(web, app.services.latest_release.is_some()).into_iter().enumerate() {
        if i > 0 {
            ui.separator();
        }
        for id in group {
            let (icon, label, command) = item(id, web);
            match id {
                "recent" => shared::submenu(ui, true, &paint_icon, icon, label, |ui| recent_items(app, ui)),
                "export" => shared::submenu(ui, true, &paint_icon, icon, label, |ui| export_items(app, ui)),
                _ => {
                    let shortcut = if command.is_empty() { String::new() } else { crate::widgets::shortcut_text(app, command) };
                    if shared::row(ui, &paint_icon, icon, label, &shortcut) {
                        picked = Some(id);
                    }
                }
            }
        }
    }
    picked
}

/// The documents Open Recent lists.
pub(crate) fn recent(app: &WordApp) -> Vec<String> {
    let most = app.ui.recent_shown().min(RECENT);
    if app.ui.remember_recent { app.ui.recent.iter().take(most).cloned().collect() } else { Vec::new() }
}

pub(crate) fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().to_string())
}

/// Open Recent: the last documents, then the page with the whole list, where one can be taken off
/// it, and Clear all.
fn recent_items(app: &mut WordApp, ui: &mut Ui) {
    let recent = recent(app);
    if recent.is_empty() {
        shared::nothing(ui, tl!("No recent documents"));
        return;
    }
    for path in &recent {
        if shared::row(ui, &paint_icon, "file", &shared::shorten(&file_name(path), 44), "") {
            let _ = app.run("file.open", json!({"path": path}));
        }
    }
    ui.separator();
    if shared::row(ui, &paint_icon, "recent", tl!("All recent documents…"), "") {
        show_page(app, "open");
    }
    if shared::row(ui, &paint_icon, "delete", tl!("Clear all"), "") {
        let _ = app.run("ui.recentClear", json!({}));
    }
}

/// Export: a copy in each format; the native dialog asks where.
fn export_items(app: &mut WordApp, ui: &mut Ui) {
    let mut group = None;
    for f in &crate::print_page::FORMATS {
        if group.replace(f.group).is_some_and(|before| before != f.group) {
            ui.separator();
        }
        if shared::format_row(ui, f.fill(), f.tag, medium, tl!(f.name), f.suffix) {
            app.export_dialog(f.ext);
        }
    }
}

/// Whether Open and Save As offer more than this computer: their pages then ask which place.
fn places(app: &WordApp) -> bool {
    cfg!(target_arch = "wasm32") || app.services.google_drive.is_some()
}

/// Carry out the menu's row `id`, or open its page.
pub(crate) fn act(app: &mut WordApp, id: &str) {
    match id {
        "blank" => {
            let _ = app.run("file.new", json!({}));
        }
        "open" if !places(app) => {
            let _ = app.run("ui.openFileDialog", json!({}));
        }
        "save" => {
            let _ = app.run("file.save", json!({}));
        }
        "saveAs" if !places(app) => app.save_as_dialog(),
        // `file.close` asks Save / Don't Save / Cancel first when there are unsaved changes.
        "close" => {
            let _ = app.run("file.close", json!({}));
        }
        "commands" => {
            let _ = app.run("ui.dialog", json!({"name": "commands"}));
        }
        // The answer comes in the bar under the ribbon.
        "update" => {
            let _ = app.run("ui.checkForUpdates", json!({}));
        }
        "settings" => show_page(app, ""),
        _ => show_page(app, id),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use egui_kittest::kittest::Queryable;

    use crate::file_panel::tests::{app, harness, has, press, window};
    use crate::file_panel::{PAGE, SETTINGS};

    /// The File button drops a menu and opens no window; the document stays on screen. The button
    /// or Escape closes it.
    #[test]
    fn file_drops_a_menu_and_no_window() {
        let mut h = harness(app());
        press(&mut h, "File");
        for row in ["New Blank Document", "New from Template…", "Open…", "Save", "Save As…", "Print…", "Settings…", "Close File"] {
            assert!(has(&h, row), "{row}");
        }
        assert!(!h.state().ui.backstage, "no page opens");
        assert!(window(&h, SETTINGS).is_none() && window(&h, PAGE).is_none());
        assert!(h.state().canvas.viewport.is_some(), "the document is still drawn");
        press(&mut h, "File");
        assert!(!has(&h, "Settings…"), "the button closes it");
        press(&mut h, "File");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        assert!(!has(&h, "Settings…"), "Escape closes it");
        // Alt, F and scripts open the same menu.
        let r = h.state_mut().run("ui.backstage", json!({"value": true})).unwrap();
        assert_eq!(r, json!({"backstage": false, "menu": true}));
        h.run_steps(4);
        assert!(has(&h, "Settings…"));
    }

    /// Open Recent lists the last documents, or says there are none.
    #[test]
    fn open_recent_lists_the_last_documents() {
        let mut a = app();
        a.ui.recent = (1..=12).map(|n| format!("/tmp/report-{n}.docx")).collect();
        let mut h = harness(a);
        press(&mut h, "File");
        press(&mut h, "Open Recent");
        assert!(has(&h, "report-1.docx") && has(&h, "report-10.docx"));
        assert!(!has(&h, "report-11.docx"), "ten at most");
        press(&mut h, "All recent documents…");
        assert_eq!(h.state().ui.backstage_page, "open");
        let mut a = app();
        a.ui.recent.clear();
        let mut h = harness(a);
        press(&mut h, "File");
        press(&mut h, "Open Recent");
        assert!(h.query_by_label("No recent documents").is_some());
    }

    /// The web's menu has one Save (both places) and no recent files or Close; the desktop keeps
    /// them all.
    #[test]
    fn the_web_menu_has_one_save_and_no_close() {
        let web = super::groups(true, false).concat();
        assert_eq!(web, ["blank", "new", "open", "saveAs", "export", "print", "info", "protect", "recover", "settings", "commands", "about"]);
        let desktop = super::groups(false, true).concat();
        for id in ["recent", "save", "saveAs", "update", "close"] {
            assert!(desktop.contains(&id), "{id}");
        }
        for id in web.iter().chain(&desktop) {
            assert!(!super::item(id, false).1.is_empty(), "{id}");
        }
    }

    /// Save on a document without a file, and Save As, ask where with the computer's own dialog.
    #[test]
    fn save_and_save_as_ask_with_the_native_dialog() {
        for row in ["Save", "Save As…", "Open…"] {
            let shown = std::rc::Rc::new(std::cell::Cell::new(0));
            let count = shown.clone();
            let mut a = app();
            a.services.file_dialog = Some(Box::new(move |_| {
                count.set(count.get() + 1);
                std::sync::mpsc::channel::<crate::FileDialogAnswer>().1
            }));
            let mut h = harness(a);
            press(&mut h, "File");
            press(&mut h, row);
            assert_eq!(shown.get(), 1, "{row}: one native dialog");
            assert!(!h.state().ui.backstage, "{row}: no page");
        }
    }

    /// #1124: Close File closes the document, asking first when there are unsaved changes; Cancel
    /// keeps it open.
    #[test]
    fn close_file_asks_then_closes() {
        let mut h = harness(app());
        press(&mut h, "File");
        press(&mut h, "Close File");
        assert!(h.state().dialog.is_none() && h.state().quit_requested, "nothing to save: no question");

        let mut a = app();
        a.run("text.insert", json!({"text": "Draft"})).unwrap();
        let mut h = harness(a);
        press(&mut h, "File");
        press(&mut h, "Close File");
        assert!(matches!(h.state().dialog, Some(crate::dialogs::Dialog::SaveChanges { .. })), "unsaved changes ask first");
        assert!(!h.state().quit_requested);
        h.state_mut().run("ui.saveChanges", json!({"answer": "cancel"})).unwrap();
        h.run_steps(4);
        assert!(!h.state().quit_requested && h.state().has_document(), "Cancel keeps the document open");
        press(&mut h, "File");
        press(&mut h, "Close File");
        h.state_mut().run("ui.saveChanges", json!({"answer": "dontSave"})).unwrap();
        assert!(h.state().quit_requested, "Don't Save closes");
    }
}
