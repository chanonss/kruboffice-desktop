//! The menu the File button drops (owner, 2026-12-24): new, open and recent presentations, save,
//! export and print, the presentation's own pages, the settings and Close. What opens a page opens
//! it in a window over the slide ([`super::show`]).

use egui::{Color32, Painter, Rect, Ui};
use krub_icons::file_menu as rows;
use serde_json::json;

use super::{ExportTask, Page, split_path};
use crate::SlideApp;

/// The most recent presentations in the menu; the Open page lists them all.
pub(crate) const RECENT: usize = 10;

/// The menu under the File button `button`.
pub(crate) fn menu(app: &mut SlideApp, button: &egui::Response) {
    let ask = std::mem::take(&mut app.file.ask_menu);
    let (shown, picked) = rows::show(button, ask, |ui| items(app, ui));
    app.file.menu = shown;
    if let Some(id) = picked.flatten() {
        act(app, id);
        button.ctx.request_repaint();
    }
}

/// Whether this is the browser's version, or a window set up as one.
pub(super) fn web(app: &SlideApp) -> bool {
    cfg!(target_arch = "wasm32") || app.services.browser_recovery.is_some() || app.services.google_drive.is_some()
}

/// The menu's rows, group by group. In the browser one Save page offers both places, there are no
/// recent files to reopen, and no window to close.
pub(crate) fn groups(web: bool) -> [Vec<&'static str>; 5] {
    let own = |browser: &[&'static str], desktop: &[&'static str]| if web { browser.to_vec() } else { desktop.to_vec() };
    [
        own(&["blank", "new", "open"], &["blank", "new", "open", "recent"]),
        own(&["saveAs", "export", "print"], &["save", "saveAs", "export", "print"]),
        vec!["info", "recover"],
        own(&["settings", "commands", "about"], &["settings", "commands", "update", "about"]),
        own(&[], &["close"]),
    ]
}

/// A row's English words, for the macOS menu bar.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn label(id: &str) -> &'static str {
    item(id, false).1
}

/// A row's icon, English words and shortcut.
fn item(id: &str, web: bool) -> (&'static str, &'static str, String) {
    let icon = match id {
        "blank" => "new",
        "new" => "template",
        // In the browser the Save page is the only save entry, so it shows Save's icon.
        "saveAs" if web => "save",
        id => id,
    };
    let icon = krub_icons::file_panel::tile_icon(icon).unwrap_or("about");
    let (label, keys) = match id {
        "blank" => ("New Blank Presentation", keys("N", false)),
        "new" => ("New from Template…", String::new()),
        "open" => ("Open…", keys("O", false)),
        "recent" => ("Open Recent", String::new()),
        "save" => ("Save", keys("S", false)),
        "saveAs" if web => ("Save", keys("S", false)),
        "saveAs" => ("Save As…", keys("S", true)),
        "export" => ("Export", String::new()),
        "print" => ("Print…", keys("P", false)),
        "info" => ("Presentation information…", String::new()),
        "recover" => ("Recover drafts…", String::new()),
        "settings" => ("Settings…", keys(",", false)),
        "commands" => ("Search commands…", keys("P", true)),
        "update" => ("Check for Updates…", String::new()),
        "close" => ("Close File", keys("W", false)),
        _ => ("About PhutKrub", String::new()),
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

fn items(app: &mut SlideApp, ui: &mut Ui) -> Option<&'static str> {
    let web = web(app);
    let has_doc = app.session.active().is_some();
    let mut picked = None;
    for (i, group) in groups(web).into_iter().enumerate() {
        if i > 0 && !group.is_empty() {
            ui.separator();
        }
        for id in group {
            let (icon, label, shortcut) = item(id, web);
            let live = has_doc || !matches!(id, "save" | "saveAs" | "export" | "print" | "info" | "close");
            match id {
                "recent" => rows::submenu(ui, live, &paint_icon, icon, tl!(label), |ui| recent_items(app, ui)),
                "export" => rows::submenu(ui, live, &paint_icon, icon, tl!(label), |ui| export_items(app, ui)),
                _ => {
                    if rows::row_if(ui, live, &paint_icon, icon, tl!(label), &shortcut) {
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
        krub_icons::logo::paint(p, r, krub_icons::logo::App::PhutKrub, 1.0);
    } else {
        krub_icons::paint_named(p, r, icon, ink, false, false);
    }
}

/// Open Recent: the last presentations, then the page with the whole list, where one can be taken
/// off it, and Clear all.
fn recent_items(app: &mut SlideApp, ui: &mut Ui) {
    if app.ui.recent.is_empty() {
        rows::nothing(ui, tl!("No recent presentations"));
        return;
    }
    for path in app.ui.recent.iter().take(RECENT).cloned().collect::<Vec<_>>() {
        let name = rows::shorten(&split_path(&path).0, 44);
        if ui.push_id(&path, |ui| rows::row(ui, &paint_icon, "file", &name, "")).inner {
            app.open_path_in_background(&path);
        }
    }
    ui.separator();
    if rows::row(ui, &paint_icon, "recent", tl!("All recent presentations…"), "") {
        app.open_backstage(Page::Open);
    }
    if rows::row(ui, &paint_icon, "delete", tl!("Clear all"), "") {
        app.clear_recent();
    }
}

/// Export's formats: id, English words, file ending.
pub(crate) const EXPORTS: [(&str, &str, &str); 7] = [
    ("pdf", "Create PDF", ".pdf"),
    ("handouts", "Handouts…", ".pdf"),
    ("png", "Current slide as a picture", ".png"),
    ("jpeg", "Current slide as a picture", ".jpg"),
    ("pngAll", "Every slide as a picture", ".png"),
    ("outline", "Outline as text", ".txt"),
    ("rtf", "Outline as text", ".rtf"),
];

/// Export: a copy in each format; the native dialog asks where. The choices of each format
/// (hidden slides, handouts, a clear background) are on the Export page.
fn export_items(app: &mut SlideApp, ui: &mut Ui) {
    let (red, blue, grey) = (Color32::from_rgb(0xDC, 0x26, 0x26), Color32::from_rgb(0x25, 0x63, 0xEB), Color32::from_rgb(0x47, 0x55, 0x69));
    for (format, label, ending) in EXPORTS {
        let (colour, tag) = match ending {
            ".pdf" => (red, "PDF"),
            ".png" => (blue, "PNG"),
            ".jpg" => (blue, "JPG"),
            ".rtf" => (grey, "RTF"),
            _ => (grey, "TXT"),
        };
        if matches!(format, "png" | "outline") {
            ui.separator();
        }
        if ui.push_id(format, |ui| rows::format_row(ui, colour, tag, crate::theme::bold, tl!(label), ending)).inner {
            export(app, format);
        }
    }
    ui.separator();
    if rows::row(ui, &paint_icon, "export", tl!("Export options…"), "") {
        open_export(app, ExportTask::Pdf);
    }
}

/// Exports to `format`, one of [`EXPORTS`].
pub(crate) fn export(app: &mut SlideApp, format: &str) {
    if format == "handouts" {
        open_export(app, ExportTask::Handouts);
    } else {
        app.export_as(format, json!({}));
    }
}

pub(crate) fn open_export(app: &mut SlideApp, task: ExportTask) {
    app.open_backstage(Page::Export);
    if let Some(bs) = app.backstage.as_mut() {
        bs.export = task;
    }
}

/// Save As: the system's own dialog, or the page with the places to save to.
pub(crate) fn save_as(app: &mut SlideApp) {
    if web(app) || app.services.pick_save.is_none() {
        app.open_backstage(Page::SaveAs);
    } else {
        app.save_as_dialog("pptx");
    }
}

/// Carry out the menu's row `id`, or open its page.
pub(crate) fn act(app: &mut SlideApp, id: &str) {
    // What is still being typed on Info goes with the presentation first.
    if let Some(bs) = app.backstage.take() {
        super::commit_props(app, &bs);
        app.backstage = Some(bs);
    }
    match id {
        "blank" => {
            let _ = app.run("file.new", json!({}));
        }
        "new" => app.open_backstage(Page::New),
        "open" if web(app) || app.services.pick_open.is_none() => app.open_backstage(Page::Open),
        "open" => {
            let _ = app.run("app.openDialog", json!({}));
        }
        // A presentation that was never saved goes to Save As first.
        "save" if app.session.active().is_none_or(|d| d.path.is_none()) && app.services.host_save.is_none() => save_as(app),
        "save" => app.save(),
        "saveAs" => save_as(app),
        "print" => app.open_backstage(Page::Print),
        "info" => app.open_backstage(Page::Info),
        "recover" => app.open_backstage(Page::Recover),
        "settings" => app.open_settings(""),
        "commands" => app.palette = Some((String::new(), 0)),
        "update" => {
            let _ = app.run("app.checkUpdates", json!({}));
        }
        // Asks Save / Don't Save / Cancel first when there are unsaved changes.
        "close" => app.close_presentation(),
        _ => {
            let _ = app.run("app.about", json!({}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The browser's menu has one Save (both places) and no recent files or Close; the desktop
    /// has them all. Every row is in Thai.
    #[test]
    fn the_browsers_menu_has_one_save_and_no_close() {
        let web = groups(true).concat();
        assert_eq!(web, ["blank", "new", "open", "saveAs", "export", "print", "info", "recover", "settings", "commands", "about"]);
        let desktop = groups(false).concat();
        for id in ["recent", "save", "saveAs", "update", "close"] {
            assert!(desktop.contains(&id), "{id}");
        }
        let th = crate::i18n::Lang::from_code("th").expect("Thai");
        for id in desktop {
            let label = item(id, false).1;
            assert!(crate::i18n::has(th, label), "add to th.tsv: {label}");
        }
    }
}
