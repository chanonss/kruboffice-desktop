//! The File button drops a menu, which holds the file operations without a native menu; Settings…
//! and the other pages open in windows over the sheet.

use std::sync::{Arc, Mutex};

use egui_kittest::kittest::{NodeT as _, Queryable as _};
use gridcraft_engine::{Session, core::CellRef, core::Value};
use gridcraft_ui_egui::i18n::Language;
use gridcraft_ui_egui::{Services, SheetApp};
use krub_icons::file_windows::{PAGE, SETTINGS};

fn harness(services: Services) -> egui_kittest::Harness<'static, SheetApp> {
    crate::support::services_harness(services, 4)
}

/// Opens the File menu and clicks one of its rows.
fn choose(h: &mut egui_kittest::Harness<'static, SheetApp>, label: &str) {
    h.get_by_label("File").click();
    h.run_steps(3);
    click(h, label);
}

fn click(h: &mut egui_kittest::Harness<'static, SheetApp>, label: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label).click();
    h.run_steps(3);
}

fn has(h: &egui_kittest::Harness<'static, SheetApp>, label: &str) -> bool {
    h.query_by_role_and_label(egui::accesskit::Role::Button, label).is_some()
}

fn window(h: &egui_kittest::Harness<'static, SheetApp>, name: &'static str) -> Option<egui::Rect> {
    krub_glass::pane_rect(&h.ctx, name)
}

fn page(h: &egui_kittest::Harness<'static, SheetApp>) -> Option<&'static str> {
    h.state().backstage.as_ref().map(|b| b.page.id())
}

#[test]
fn new_and_open_from_the_file_tab_keep_the_ribbon_as_it_was() {
    let opened = Arc::new(Mutex::new(0));
    let capture = opened.clone();
    let mut h = harness(Services {
        pick_open: Some(Box::new(move || {
            *capture.lock().unwrap() += 1;
            None
        })),
        ..Default::default()
    });
    h.state_mut().ui.ribbon_tab = "Data".into();
    h.state_mut().ui.ribbon_collapsed = true;
    h.run_steps(2);
    h.get_by_label("File").click();
    h.run_steps(3);
    assert_eq!(page(&h), None, "File drops a menu and opens no page");
    for row in ["New Blank Workbook", "New from Template…", "Open…", "Save", "Save As…", "Print…", "Settings…", "Close File"] {
        assert!(has(&h, row), "{row}");
    }
    assert!(h.state().grid.rect.is_some_and(|r| r.height() > 300.0), "the sheet is still drawn");
    click(&mut h, "New Blank Workbook");
    assert_eq!(h.state().session.documents().len(), 2);
    choose(&mut h, "New from Template…");
    assert_eq!(page(&h), Some("new"));
    assert!(window(&h, PAGE).is_some_and(|r| r.width() < 700.0), "in a window of its own");
    click(&mut h, "Blank workbook");
    assert_eq!(h.state().session.documents().len(), 3);
    assert!(h.state().backstage.is_none() && window(&h, PAGE).is_none(), "creating a workbook closes it");
    choose(&mut h, "Open…");
    assert_eq!(*opened.lock().unwrap(), 1, "Open… is the platform's file picker");
    assert_eq!(page(&h), None);
    h.state_mut().open_backstage(gridcraft_ui_egui::backstage::Page::Open);
    h.run_steps(3);
    click(&mut h, "Browse…");
    assert_eq!(*opened.lock().unwrap(), 2);
    assert_eq!(page(&h), Some("open"), "a cancelled pick keeps the window");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().backstage.is_none(), "Esc closes it");
    assert_eq!(h.state().ui.ribbon_tab, "Data");
    assert!(h.state().ui.ribbon_collapsed);
}

/// The settings open on every category; Back, Forward and the grid walk between them, and the
/// search finds settings. Escape clears the search first, then closes.
#[test]
fn settings_float_over_the_sheet_with_a_tile_for_each_category() {
    let mut h = harness(Services::default());
    let pane = |h: &egui_kittest::Harness<'static, SheetApp>| h.state().backstage.as_ref().map(|b| b.options_pane.clone());
    choose(&mut h, "Settings…");
    let r = window(&h, SETTINGS).unwrap();
    assert!(r.width() < 700.0 && r.height() < 500.0, "a window, not the whole page: {r:?}");
    assert!(!has(&h, "Close File"), "the menu closed");
    let sheet = h.state().grid.rect.unwrap();
    click(&mut h, "Display");
    assert_eq!(pane(&h).as_deref(), Some("display"));
    assert_eq!(h.state().grid.rect, Some(sheet), "the sheet stays where it was");
    click(&mut h, "All categories");
    click(&mut h, "Language");
    click(&mut h, "Back");
    click(&mut h, "Back");
    assert_eq!(pane(&h).as_deref(), Some("display"));
    click(&mut h, "Forward");
    assert_eq!(pane(&h).as_deref(), Some(""));
    h.ctx.memory_mut(|m| m.request_focus(krub_icons::file_panel::search_id()));
    h.run_steps(2);
    h.event(egui::Event::Text("animations".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Search results").is_some() && h.query_by_label("Animations").is_some());
    assert!(h.state().editor.is_none(), "nothing is typed into the sheet");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(page(&h), Some("options"), "Escape clears the search first");
    assert!(has(&h, "Display"));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(page(&h), None);
}

/// Keys go to File's window until the sheet is clicked, then to the sheet; the window stays.
#[test]
fn the_sheet_can_be_worked_on_while_a_window_is_open() {
    let mut h = harness(Services::default());
    choose(&mut h, "Settings…");
    h.event(egui::Event::Text("5".into()));
    h.run_steps(2);
    assert!(h.state().editor.is_none(), "the window has the keyboard");
    let sheet = h.state().grid.rect.unwrap();
    let at = egui::pos2(sheet.left() + 120.0, sheet.bottom() - 40.0);
    assert!(!krub_icons::file_windows::is_at(&h.ctx, at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(2);
    h.event(egui::Event::Text("5".into()));
    h.run_steps(2);
    assert!(h.state().editor.is_some(), "typing starts in the clicked cell");
    assert_eq!(page(&h), Some("options"), "the window stays open");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().editor.is_none() && page(&h) == Some("options"), "Escape is the cell's first");
}

/// Open Recent lists the last ten workbooks, or says there are none.
#[test]
fn open_recent_lists_the_last_workbooks() {
    let mut h = harness(Services::default());
    h.state_mut().ui.recent = (1..=12).map(|n| format!("/khitkrub-tests/book-{n}.xlsx")).collect();
    choose(&mut h, "Open Recent");
    assert!(has(&h, "book-1.xlsx") && has(&h, "book-10.xlsx") && !has(&h, "book-11.xlsx"));
    click(&mut h, "Clear all");
    assert!(h.state().ui.recent.is_empty());
    choose(&mut h, "Open Recent");
    assert!(h.query_by_label("No recent workbooks yet.").is_some());
}

/// Esc first cancels the focused File-page field, then closes File on the next press.
#[test]
fn escape_leaves_file_fields_before_closing_the_view() {
    use egui::accesskit::Role;

    for (page_id, label) in [
        ("info", "Title"),
        ("info", "Subject"),
        ("info", "Author"),
        ("info", "Company"),
        ("info", "Keywords"),
        ("info", "Description"),
        ("options", "Maximum Iterations"),
        ("options", "Maximum Change"),
        ("print", "Copies"),
    ] {
        let services = Services {
            printers: Some(Box::new(|| {
                let (tx, rx) = std::sync::mpsc::channel();
                tx.send(Vec::new()).unwrap();
                rx
            })),
            ..Default::default()
        };
        let mut session = Session::new();
        session.new_workbook();
        let mut h = crate::common::harness_with(
            crate::common::builder().with_size(egui::vec2(1200.0, 1400.0)),
            crate::common::prepare(SheetApp::new(session, services)),
            4,
        );
        h.state_mut().run("formulas.calculationOptions", serde_json::json!({"iterative": true})).unwrap();
        h.state_mut().run("ui.backstage", serde_json::json!({"page": page_id, "pane": "formulas"})).unwrap();
        h.run_steps(3);
        let role = if page_id == "print" { Role::SpinButton } else { Role::TextInput };
        h.get_by_role_and_label(role, label).click();
        h.run_steps(2);
        assert!(h.ctx.text_edit_focused(), "{label} has the caret");
        let original = h.get_by_role_and_label(role, label).value();
        let revision = h.state().session.active().unwrap().revision;
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        h.input_mut().events.push(egui::Event::Text("7".into()));
        h.run_steps(2);
        if page_id == "print" {
            assert_eq!(h.state().printing.settings.copies, 7, "Copies applies the entered value while editing");
        } else {
            assert_eq!(h.get_by_role_and_label(Role::TextInput, label).value().as_deref(), Some("7"));
        }
        let copies = h.state().printing.settings.copies;

        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert_eq!(page(&h), Some(page_id), "Esc in {label} keeps File open");
        assert!(!h.ctx.text_edit_focused(), "Esc leaves {label}");
        assert_eq!(h.state().session.active().unwrap().revision, revision, "Esc does not commit {label}");
        if page_id == "print" {
            assert_eq!(h.state().printing.settings.copies, copies, "leaving Copies preserves its existing live value");
        } else {
            assert_eq!(h.get_by_role_and_label(Role::TextInput, label).value(), original, "Esc discards the {label} draft");
        }

        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert_eq!(page(&h), None, "the next Esc returns to the sheet");
    }
}

#[test]
fn save_actions_include_the_cell_draft_and_close_keeps_the_unsaved_prompt() {
    let downloads = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
    let capture = downloads.clone();
    let mut h = harness(Services {
        download: Some(Box::new(move |name, bytes| capture.lock().unwrap().push((name.to_string(), bytes.to_vec())))),
        ..Default::default()
    });
    h.input_mut().events.push(egui::Event::Text("123".into()));
    h.run_steps(2);
    assert!(h.state().editor.is_some());
    choose(&mut h, "Save");
    assert!(h.state().editor.is_none(), "opening File commits the cell draft");
    assert_eq!(page(&h), Some("saveAs"), "a workbook without a file saves through Save As");
    click(&mut h, "Download (.xlsx)");
    assert!(h.state().backstage.is_none());
    choose(&mut h, "Save As…");
    click(&mut h, "Download (.xlsx)");
    choose(&mut h, "Export");
    click(&mut h, "CSV (Comma delimited)");
    let saved = downloads.lock().unwrap();
    assert_eq!(saved.len(), 3);
    for (_, bytes) in saved.iter().take(2) {
        let (wb, _) = gridcraft_engine::io::open_bytes("saved.xlsx", bytes).unwrap();
        assert_eq!(wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(123.0));
    }
    assert!(saved[2].0.ends_with(".csv"));
    assert!(String::from_utf8_lossy(&saved[2].1).contains("123"));
    drop(saved);
    choose(&mut h, "Close File");
    assert_eq!(h.state().session.documents().len(), 1);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("saveChanges"));
    assert_eq!(h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(123.0));
}

#[test]
/// Options opens, the named pages are reachable and accessible, an invalid page errors, and both `close` and ✕ close the window.
fn file_options_opens_the_options_page_and_pages_are_reachable_by_command() {
    let mut h = harness(Services::default());
    let r = h.state_mut().run("file.options", serde_json::json!({})).unwrap();
    assert_eq!(r["calculation"]["mode"], "automatic");
    h.run_steps(3);
    h.check_accessibility();
    assert_eq!(page(&h), Some("options"));
    assert!(window(&h, SETTINGS).is_some());
    for id in ["info", "recover", "print", "export", "saveAs", "new", "open", "account"] {
        h.state_mut().run("ui.backstage", serde_json::json!({"page": id})).unwrap();
        h.run_steps(2);
        h.check_accessibility();
        assert_eq!(page(&h), Some(id));
        assert!(window(&h, PAGE).is_some() && window(&h, SETTINGS).is_none(), "{id}: one window at a time");
    }
    assert!(h.state_mut().run("ui.backstage", serde_json::json!({"page": "feedback"})).is_err());
    h.state_mut().run("ui.backstage", serde_json::json!({"page": "close"})).unwrap();
    assert!(h.state().backstage.is_none());
    // Without a page it drops the menu.
    let r = h.state_mut().run("ui.backstage", serde_json::json!({})).unwrap();
    assert_eq!(r, serde_json::json!({"page": null, "menu": true}));
    h.run_steps(2);
    h.check_accessibility();
    click(&mut h, "Settings…");
    click(&mut h, "Close panel");
    assert!(h.state().backstage.is_none() && window(&h, SETTINGS).is_none());
}

#[test]
fn translated_options_headings_show_no_context_prefix() {
    for language in [Language::Fr, Language::Sr, Language::Nl, Language::Ro] {
        let mut h = harness(Services::default());
        h.state_mut().run("app.language.set", serde_json::json!({"language": language.code()})).unwrap();
        h.state_mut().run("file.options", serde_json::json!({})).unwrap();
        h.run_steps(3);
        assert_eq!(page(&h), Some("options"));
        // Every category has a tile, named as its own page is.
        for key in ["Options|General", "Options|Save"] {
            let heading = language.tr(key);
            assert!(!heading.contains('|'), "{language:?}: {key} shows its context: {heading}");
            assert!(h.query_all_by_label(heading).next().is_some(), "{language:?}: no {heading} heading");
        }
        // Page Layout › Sheet Options: the Gridlines and Headings "View" checkboxes had the same
        // prefix. The View tab may share the word, so count at least the two checkboxes.
        h.state_mut().run("ui.backstage", serde_json::json!({"page": "close"})).unwrap();
        h.state_mut().ui.ribbon_tab = "Page Layout".into();
        h.run_steps(3);
        let view = language.tr("Sheet Options|View");
        assert!(!view.contains('|'), "{language:?}: Sheet Options|View shows its context: {view}");
        assert!(h.query_all_by_label(view).count() >= 2, "{language:?}: the Sheet Options checkboxes don't read {view}");
    }
}

#[test]
fn file_about_shows_the_version_and_opens_about() {
    // About opens from the menu, as in the other KrubOffice apps.
    let mut h = harness(Services::default());
    choose(&mut h, "About KhitKrub");
    assert_eq!(page(&h), None);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("about"));
    let contains = |needle: &str| {
        h.query_all_by(|n| n.label().is_some_and(|s| s.contains(needle)) || n.value().is_some_and(|s| s.contains(needle))).next().is_some()
    };
    assert!(contains(gridcraft_ui_egui::APP_VERSION));
    // The shared About (owner, 2026-11-18) writes the licence as "MIT or Apache-2.0".
    assert!(contains("Apache-2.0"));
}

#[test]
fn export_as_pdf_is_delivered_as_a_download() {
    let files = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
    let capture = files.clone();
    let mut h = harness(Services {
        download: Some(Box::new(move |name, bytes| capture.lock().unwrap().push((name.to_string(), bytes.to_vec())))),
        ..Default::default()
    });
    h.state_mut().run("file.exportPdf", serde_json::json!({})).unwrap();
    let got = files.lock().unwrap();
    assert_eq!(got.len(), 1, "Export as PDF hands a file to the browser");
    assert!(got[0].0.ends_with(".pdf"));
    assert!(got[0].1.starts_with(b"%PDF-"));
}

/// Regression: Thai exported from the desktop app showed as Chinese characters, because the
/// release build has no Thai face of its own and the PDF writer fell back to its Chinese CID font.
/// Export now embeds a Thai face found on the computer (or KrubOffice's Sarabun) and never sends
/// Thai to the Chinese font; English stays in the standard font.
#[test]
fn thai_and_english_export_to_pdf_without_the_chinese_font() {
    let files = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
    let capture = files.clone();
    let mut h = harness(Services {
        download: Some(Box::new(move |name, bytes| capture.lock().unwrap().push((name.to_string(), bytes.to_vec())))),
        ..Default::default()
    });
    for (cell, text) in [("A1", "สวัสดีครับ"), ("B1", "Hello"), ("A2", "ภาษาไทย English")] {
        h.state_mut().run("cell.set", serde_json::json!({"cell": cell, "input": text})).unwrap();
    }
    h.state_mut().run("file.exportPdf", serde_json::json!({})).unwrap();
    let got = files.lock().unwrap();
    let pdf = &got[0].1;
    let has = |needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);
    assert!(!has(b"STSong-Light"), "Thai was set in the Chinese CID font");
    assert!(has(b"Hello") && has(b"English"), "English is written as text");
    if gridcraft_pdf::has_fallback_faces() {
        // A Thai face was found: it is embedded, and ส (U+0E2A) maps back for copy and search.
        assert!(has(b"/FontFile2"));
        assert!(has(b"<0E2A>"));
    }
}

/// Regression (user report, 2026-12-05): a cell set in Tahoma exported to PDF in Sarabun. Only TH
/// Sarabun New and Sarabun were registered with the PDF writer, so text in any other font went to
/// the Thai fallback (Sarabun) and Helvetica. Export now embeds the installed font the cell uses.
/// Uses DejaVu Sans, which this test machine has (skipped where it is not installed).
#[test]
fn a_cell_in_an_installed_font_exports_to_pdf_in_that_font() {
    let family = "DejaVu Sans";
    if !gridcraft_ui_egui::fonts::catalog().iter().any(|f| f.family == family && f.index == 0 && !f.italic) {
        return;
    }
    let files = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
    let capture = files.clone();
    let mut h = harness(Services {
        download: Some(Box::new(move |name, bytes| capture.lock().unwrap().push((name.to_string(), bytes.to_vec())))),
        ..Default::default()
    });
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "Hello"})).unwrap();
    h.state_mut().run("home.fontName", serde_json::json!({"range": "A1", "name": family})).unwrap();
    h.state_mut().run("file.exportPdf", serde_json::json!({})).unwrap();
    let got = files.lock().unwrap();
    let pdf = &got[0].1;
    let has = |needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);
    assert!(has(b"/BaseFont /DejaVuSans "), "the cell's own font is embedded");
}

#[test]
fn save_as_offers_pdf_and_leaves_the_workbook_file_alone() {
    let dir = std::env::temp_dir().join(format!("gridcraft-save-as-type-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let (capture, target) = (asked.clone(), dir.clone());
    let mut h = harness(Services {
        pick_save: Some(Box::new(move |suggested| {
            capture.lock().unwrap().push(suggested.to_string());
            Some(target.join("Report").to_string_lossy().into_owned())
        })),
        ..Default::default()
    });
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "42"})).unwrap();
    h.state_mut().open_backstage(gridcraft_ui_egui::backstage::Page::SaveAs);
    h.run_steps(3);
    h.state_mut().backstage.as_mut().unwrap().save_format = "pdf";
    h.run_steps(2);
    click(&mut h, "Browse…");
    assert!(asked.lock().unwrap().first().is_some_and(|s| s.ends_with(".pdf")), "the picker is offered a .pdf name");
    assert!(std::fs::read(dir.join("Report.pdf")).unwrap().starts_with(b"%PDF-"));
    let d = h.state().session.active().unwrap();
    assert!(d.path.is_none() && d.is_dirty(), "a PDF is a copy, not the workbook's file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The window's close button (or Alt+F4, or the OS quitting the app): steps until the request
/// has been handled and returns the viewport commands the app answered with.
fn request_window_close(h: &mut egui_kittest::Harness<'static, SheetApp>) -> Vec<egui::ViewportCommand> {
    h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    step_commands(h)
}

/// Runs a few frames and gathers the commands sent to the window.
fn step_commands(h: &mut egui_kittest::Harness<'static, SheetApp>) -> Vec<egui::ViewportCommand> {
    let mut out = Vec::new();
    for _ in 0..3 {
        h.step();
        out.extend(h.output().viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default());
    }
    out
}

fn click_commands(h: &mut egui_kittest::Harness<'static, SheetApp>, label: &str) -> Vec<egui::ViewportCommand> {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label).click();
    step_commands(h)
}

#[test]
fn closing_the_window_asks_about_every_unsaved_workbook() {
    let mut h = harness(Services::default());
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "42"})).unwrap();
    h.state_mut().run("file.new", serde_json::json!({})).unwrap();
    h.state_mut().run("cell.set", serde_json::json!({"cell": "B2", "input": "7"})).unwrap();
    h.run_steps(2);

    let sent = request_window_close(&mut h);
    assert!(sent.contains(&egui::ViewportCommand::CancelClose), "unsaved changes hold the window open: {sent:?}");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("saveChanges"));
    let sent = click_commands(&mut h, "Cancel");
    assert!(!sent.contains(&egui::ViewportCommand::Close), "Cancel keeps the app open");
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().session.documents().len(), 2, "Cancel keeps both workbooks");

    request_window_close(&mut h);
    let sent = click_commands(&mut h, "Don't Save");
    assert!(!sent.contains(&egui::ViewportCommand::Close), "the other workbook is still unsaved");
    assert_eq!(h.state().session.documents().len(), 1);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("saveChanges"), "then it asks about the next one");
    let sent = click_commands(&mut h, "Don't Save");
    assert!(sent.contains(&egui::ViewportCommand::Close), "once every workbook is answered the window closes: {sent:?}");
    let sent = request_window_close(&mut h);
    assert!(!sent.contains(&egui::ViewportCommand::CancelClose), "the close that follows is let through");
}

#[test]
fn closing_the_window_can_save_first_and_a_saved_workbook_closes_at_once() {
    let dir = std::env::temp_dir().join(format!("gridcraft-close-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Book.xlsx").to_string_lossy().into_owned();
    let mut h = harness(Services::default());
    h.state_mut().run("file.save", serde_json::json!({"path": &path})).unwrap();
    h.run_steps(2);
    let sent = request_window_close(&mut h);
    assert!(!sent.contains(&egui::ViewportCommand::CancelClose), "nothing unsaved: the window just closes");
    assert!(h.state().dialog.is_none());

    // A cell still being typed is an unsaved change too.
    h.input_mut().events.push(egui::Event::Text("123".into()));
    h.run_steps(2);
    assert!(h.state().editor.is_some());
    let sent = request_window_close(&mut h);
    assert!(sent.contains(&egui::ViewportCommand::CancelClose), "{sent:?}");
    let sent = click_commands(&mut h, "Save");
    assert!(sent.contains(&egui::ViewportCommand::Close), "{sent:?}");
    let (wb, _) = gridcraft_engine::io::open_bytes("Book.xlsx", &std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(123.0), "Save wrote the change before closing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quitting_with_one_of_two_workbooks_unsaved_asks_once() {
    let mut h = harness(Services::default());
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "42"})).unwrap();
    h.state_mut().run("file.new", serde_json::json!({})).unwrap();
    h.run_steps(2);

    let sent = request_window_close(&mut h);
    assert!(sent.contains(&egui::ViewportCommand::CancelClose), "{sent:?}");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("saveChanges"));
    assert_eq!(h.state().session.active_index(), 0, "the unsaved workbook comes forward");
    let sent = click_commands(&mut h, "Cancel");
    assert!(!sent.contains(&egui::ViewportCommand::Close), "Cancel stops the quit");
    assert_eq!(h.state().session.documents().len(), 2, "Cancel keeps both workbooks");

    request_window_close(&mut h);
    let sent = click_commands(&mut h, "Don't Save");
    assert!(sent.contains(&egui::ViewportCommand::Close), "the saved workbook isn't asked about: {sent:?}");
    assert!(h.state().dialog.is_none());
}

/// Book1 has a cell being typed when File › New runs (the macOS menu runs the command directly).
fn typing_in_book1_then_new(h: &mut egui_kittest::Harness<'static, SheetApp>) -> u64 {
    h.input_mut().events.push(egui::Event::Text("hello".into()));
    h.run_steps(2);
    assert!(h.state().editor.is_some());
    let book1 = h.state().session.doc().unwrap().uid;
    h.state_mut().run_or_alert("file.new", serde_json::json!({}));
    h.run_steps(3);
    book1
}

fn a1(h: &egui_kittest::Harness<'static, SheetApp>, doc: usize) -> Value {
    h.state().session.documents()[doc].wb.active().unwrap().value(CellRef::new(0, 0))
}

#[test]
fn new_workbook_keeps_the_typed_cell_in_the_first_and_switch_windows_brings_it_back() {
    let mut h = harness(Services::default());
    let book1 = typing_in_book1_then_new(&mut h);
    assert!(h.state().editor.is_none(), "the draft doesn't follow into Book2");
    assert_eq!(h.state().session.documents().len(), 2);
    assert_eq!(h.state().session.active_index(), 1);
    assert_eq!(a1(&h, 0), Value::text("hello"), "the draft is committed into Book1, as Enter would");
    assert!(h.state().session.documents()[0].is_dirty(), "so quitting asks about Book1");
    assert_eq!(a1(&h, 1), Value::Empty);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(a1(&h, 1), Value::Empty, "Enter in Book2 writes nothing left over");

    // The key tip or command search opens the View tab's list; Book1 shows its unsaved bullet.
    h.state_mut().run_or_alert("view.switchWindows", serde_json::json!({}));
    h.run_steps(3);
    assert_eq!(h.state().ui.ribbon_tab, "View");
    h.get_by_label_contains("Book1 •").click();
    h.run_steps(3);
    assert_eq!(h.state().session.doc().unwrap().uid, book1);
    assert_eq!(h.state().session.documents().len(), 2);
    assert!(h.state().message.is_none());
}

#[test]
fn a_draft_its_workbook_refuses_stops_the_switch_and_stays_open() {
    let mut h = harness(Services::default());
    let book1 = typing_in_book1_then_new(&mut h);
    let book2 = h.state().session.doc().unwrap().uid;
    h.state_mut().session.execute("data.validation", serde_json::json!({"range": "A1", "type": "list", "formula1": "\"Red,Green\""})).unwrap();
    h.input_mut().events.push(egui::Event::Text("Purple".into()));
    h.run_steps(2);
    h.state_mut().run_or_alert("view.switchWindows", serde_json::json!({"doc": book1}));
    h.run_steps(2);
    assert_eq!(h.state().session.doc().unwrap().uid, book2, "the switch doesn't happen");
    assert_eq!(h.state().editor.as_ref().map(|ed| ed.text.as_str()), Some("Purple"), "the draft stays open to fix");
    assert_eq!(a1(&h, 1), Value::Empty, "Book2 is unchanged");
    assert!(h.state().message.is_some(), "the refusal is reported");

    // Esc drops the draft; then the switch goes through.
    h.state_mut().message = None;
    h.state_mut().cancel_edit();
    h.state_mut().run_or_alert("view.switchWindows", serde_json::json!({"doc": book1}));
    h.run_steps(2);
    assert_eq!(h.state().session.doc().unwrap().uid, book1);
    assert!(h.state().message.is_none());
}

#[test]
fn an_untouched_f2_draft_leaves_the_workbook_clean_on_a_file_command() {
    let dir = std::env::temp_dir().join(format!("gridcraft-f2-draft-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Book.xlsx").to_string_lossy().into_owned();
    let mut h = harness(Services::default());
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "=1+2"})).unwrap();
    h.state_mut().run("file.save", serde_json::json!({"path": &path})).unwrap();
    h.run_steps(2);
    let undo = h.state().session.doc().unwrap().undo.len();
    h.key_press(egui::Key::F2);
    h.run_steps(2);
    assert_eq!(h.state().editor.as_ref().map(|ed| ed.text.as_str()), Some("=1+2"));
    h.state_mut().run_or_alert("file.new", serde_json::json!({}));
    h.run_steps(2);
    assert!(h.state().editor.is_none());
    let book1 = &h.state().session.documents()[0];
    assert!(!book1.is_dirty(), "nothing was typed, so nothing changed");
    assert_eq!(book1.undo.len(), undo, "and no undo step was added");
    let _ = std::fs::remove_dir_all(&dir);
}

fn pdf_picker_harness(dir: &std::path::Path) -> (Arc<Mutex<Vec<String>>>, egui_kittest::Harness<'static, SheetApp>) {
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let (capture, target) = (asked.clone(), dir.to_path_buf());
    let h = harness(Services {
        pick_save: Some(Box::new(move |suggested| {
            capture.lock().unwrap().push(suggested.to_string());
            Some(target.join("Report.xlsx").to_string_lossy().into_owned())
        })),
        ..Default::default()
    });
    (asked, h)
}

#[test]
fn the_palette_export_as_pdf_asks_where_to_save() {
    let dir = std::env::temp_dir().join(format!("gridcraft-export-pdf-palette-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (asked, mut h) = pdf_picker_harness(&dir);
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "42"})).unwrap();
    // The palette and menus go through run_or_alert.
    h.state_mut().run_or_alert("file.exportPdf", serde_json::json!({}));
    assert!(asked.lock().unwrap().first().is_some_and(|s| s.ends_with(".pdf")), "the picker is offered a .pdf name");
    assert!(std::fs::read(dir.join("Report.pdf")).unwrap().starts_with(b"%PDF-"), "the PDF is written, whatever extension the picker returned");
    assert!(h.state().message.is_none());
    let d = h.state().session.active().unwrap();
    assert!(d.path.is_none(), "a PDF is a copy, not the workbook's file");
    // Other params survive the round trip through the picker.
    h.state_mut().run_or_alert("file.exportPdf", serde_json::json!({"range": "nope"}));
    assert!(h.state().message.is_some(), "a bad range is reported, not swallowed");
    // A path in the params skips the picker.
    let before = asked.lock().unwrap().len();
    let named = dir.join("Named.pdf");
    h.state_mut().run_or_alert("file.exportPdf", serde_json::json!({"path": named.to_string_lossy()}));
    assert_eq!(asked.lock().unwrap().len(), before);
    assert!(named.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cancelled_export_pdf_picker_writes_nothing() {
    let mut h = harness(Services { pick_save: Some(Box::new(|_| None)), ..Default::default() });
    h.state_mut().run_or_alert("file.exportPdf", serde_json::json!({}));
    assert!(h.state().message.is_none());
    assert!(h.state_mut().session.take_ui_requests().is_empty());
}

/// Options › Formulas (the category): Maximum Iterations and Maximum Change, with the checkbox that enables them.
#[test]
fn options_sets_maximum_iterations_and_change_only_while_iteration_is_on() {
    use egui::accesskit::Role;
    let mut session = Session::new();
    session.new_workbook();
    // Tall enough that the Formulas section is on screen without scrolling.
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 1400.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        crate::common::prepare(SheetApp::new(session, Services::default())),
    );
    h.run_steps(4);
    h.state_mut().run("file.options", serde_json::json!({})).unwrap();
    h.run_steps(3);
    // The calculation settings are in the Formulas category.
    h.query_all_by_role_and_label(Role::Button, "Formulas").last().unwrap().click();
    h.run_steps(3);
    let calc = |h: &egui_kittest::Harness<'static, SheetApp>| h.state().session.active().unwrap().wb.calc.clone();
    // Resolve the field by its accessible name in both the disabled and enabled states.
    let field = |h: &egui_kittest::Harness<'static, SheetApp>, label: &str| h.get_by_role_and_label(Role::TextInput, label).rect();
    let disabled = |h: &egui_kittest::Harness<'static, SheetApp>, rect: egui::Rect| {
        h.get_all_by_role(Role::TextInput).find(|n| n.rect() == rect).unwrap().accesskit_node().is_disabled()
    };
    let retype = |h: &mut egui_kittest::Harness<'static, SheetApp>, rect: egui::Rect, text: &str| {
        h.input_mut().events.push(egui::Event::PointerMoved(rect.center()));
        h.run_steps(1);
        h.get_all_by_role(Role::TextInput).find(|n| n.rect() == rect).unwrap().click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        for c in text.chars() {
            h.input_mut().events.push(egui::Event::Text(c.to_string()));
            h.run_steps(2);
        }
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    };

    // Iteration is off: the two fields show the defaults, greyed out.
    let (iterations, change) = (field(&h, "Maximum Iterations"), field(&h, "Maximum Change"));
    assert!(disabled(&h, iterations) && disabled(&h, change), "the fields are disabled while iteration is off");
    assert_eq!(h.get_all_by_role(Role::TextInput).find(|n| n.rect() == iterations).unwrap().value().as_deref(), Some("100"));
    assert_eq!(h.get_all_by_role(Role::TextInput).find(|n| n.rect() == change).unwrap().value().as_deref(), Some("0.001"));

    h.get_by_role_and_label(Role::CheckBox, "Enable iterative calculation").click();
    h.run_steps(3);
    assert!(calc(&h).iterative);
    let (iterations, change) = (field(&h, "Maximum Iterations"), field(&h, "Maximum Change"));
    assert!(!disabled(&h, iterations) && !disabled(&h, change));

    retype(&mut h, iterations, "500");
    assert_eq!(calc(&h).max_iterations, 500);
    retype(&mut h, change, "0.01");
    assert_eq!(calc(&h).max_change, 0.01);
    assert!(h.state().message.is_none());

    // Out-of-range entries are refused with a message and change nothing (the command alone would clamp them).
    for bad in ["0", "32768", "12.5", "lots"] {
        retype(&mut h, iterations, bad);
        assert_eq!(calc(&h).max_iterations, 500, "{bad}");
        assert!(h.state_mut().message.take().is_some(), "{bad} is reported");
        h.run_steps(2);
    }
    retype(&mut h, iterations, "32767");
    assert_eq!(calc(&h).max_iterations, 32767);
    for bad in ["-1", "x"] {
        retype(&mut h, change, bad);
        assert_eq!(calc(&h).max_change, 0.01, "{bad}");
        assert!(h.state_mut().message.take().is_some(), "{bad} is reported");
        h.run_steps(2);
    }
    retype(&mut h, change, "0");
    assert_eq!(calc(&h).max_change, 0.0);

    // Undo puts the old value back in the field.
    h.state_mut().run("edit.undo", serde_json::json!({})).unwrap();
    h.run_steps(3);
    assert_eq!(calc(&h).max_change, 0.01);
    let change = field(&h, "Maximum Change");
    assert_eq!(h.get_all_by_role(Role::TextInput).find(|n| n.rect() == change).unwrap().value().as_deref(), Some("0.01"));

    // A value typed but not confirmed with Enter is dropped when the checkbox switches iteration off.
    let iterations = field(&h, "Maximum Iterations");
    h.input_mut().events.push(egui::Event::PointerMoved(iterations.center()));
    h.run_steps(1);
    h.get_all_by_role(Role::TextInput).find(|n| n.rect() == iterations).unwrap().click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.input_mut().events.push(egui::Event::Text("777".into()));
    h.run_steps(2);
    h.get_by_role_and_label(Role::CheckBox, "Enable iterative calculation").click();
    h.run_steps(3);
    assert!(!calc(&h).iterative);
    assert_eq!(calc(&h).max_iterations, 32767, "an unconfirmed entry is not committed once iteration is off");
    assert!(h.state().message.is_none());

    // Spanish accepts a decimal comma in Maximum Change, and still a dot.
    h.get_by_role_and_label(Role::CheckBox, "Enable iterative calculation").click();
    h.run_steps(3);
    h.state_mut().run("app.language.set", serde_json::json!({"language": Language::Es.code()})).unwrap();
    h.state_mut().run("file.options", serde_json::json!({})).unwrap();
    h.run_steps(3);
    let change = field(&h, "Cambio máximo");
    retype(&mut h, change, "0,02");
    assert_eq!(calc(&h).max_change, 0.02);
    retype(&mut h, change, "0.5");
    assert_eq!(calc(&h).max_change, 0.5);
    assert!(h.state().message.is_none());
}

/// Share › Export as Web Page (and the native File menu's Save as Web Page) asks for a name in its
/// own dialog. A bare name has no folder: written as typed it lands in the process's working
/// directory, where nobody looks for it (#1212). The save picker chooses the folder instead.
#[test]
fn save_a_copy_with_a_bare_name_asks_where_to_save_it() {
    let dir = std::env::temp_dir().join(format!("gridcraft-save-copy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let (capture, target) = (asked.clone(), dir.clone());
    let mut h = harness(Services {
        pick_save: Some(Box::new(move |suggested| {
            capture.lock().unwrap().push(suggested.to_string());
            Some(target.join("Chosen.html").to_string_lossy().into_owned())
        })),
        ..Default::default()
    });
    h.state_mut().run("cell.set", serde_json::json!({"cell": "A1", "input": "42"})).unwrap();
    let save_copy = |h: &mut egui_kittest::Harness<'static, SheetApp>, path: &str| {
        h.state_mut().open_dialog("saveCopy", serde_json::json!({"format": "html"}));
        h.run_steps(3);
        h.state_mut().dialog.as_mut().unwrap().values.insert("path".into(), serde_json::json!(path));
        h.run_steps(2);
        h.get_by_label("   OK   ").click();
        h.run_steps(3);
    };
    let name = format!("gridcraft-save-copy-{}", std::process::id());
    save_copy(&mut h, &name);
    let stray = std::path::PathBuf::from(format!("{name}.html"));
    let written_in_cwd = stray.exists();
    let _ = std::fs::remove_file(&stray);
    assert!(!written_in_cwd, "a bare name is not written to the working directory");
    assert_eq!(*asked.lock().unwrap(), vec![format!("{name}.html")], "the picker is offered the typed name");
    assert!(std::fs::read_to_string(dir.join("Chosen.html")).unwrap().contains("42"), "the page is written where the picker says");
    assert!(h.state().message.is_none());
    // A full path skips the picker; a write that fails is reported, not swallowed.
    save_copy(&mut h, &dir.join("Named.html").to_string_lossy());
    assert!(dir.join("Named.html").exists());
    save_copy(&mut h, &dir.join("missing").join("Lost.html").to_string_lossy());
    assert!(h.state().message.is_some(), "a failed write is reported");
    assert_eq!(asked.lock().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_window_shows_the_same_workbook_and_a_draft_settles_in_its_own_window() {
    let mut h = harness(Services::default());
    h.state_mut().run("selection.set", serde_json::json!({"range": "B2"})).unwrap();
    let first = h.state().session.active_window().unwrap();
    h.state_mut().run_or_alert("view.newWindow", serde_json::json!({}));
    h.run_steps(2);
    let second = h.state().session.active_window().unwrap();
    let book = h.state().session.doc().unwrap().uid;
    assert_ne!(first, second);
    assert_eq!(h.state().session.documents().len(), 1, "one workbook, two windows");
    let titles: Vec<String> = h.state().open_windows().iter().map(|w| w.title.clone()).collect();
    assert_eq!(titles, ["Book1:1", "Book1:2"]);

    // A draft typed in window 2 is entered in window 2's cell before window 1 comes forward.
    h.state_mut().run("selection.set", serde_json::json!({"range": "D4"})).unwrap();
    h.input_mut().events.push(egui::Event::Text("typed".into()));
    h.run_steps(2);
    h.state_mut().run_or_alert("view.switchWindows", serde_json::json!({"window": first}));
    h.run_steps(2);
    assert!(h.state().editor.is_none(), "the draft doesn't follow into window 1");
    assert_eq!(h.state().session.active_window(), Some(first));
    let d = h.state().session.doc().unwrap();
    assert_eq!(d.wb.active().unwrap().value(CellRef::parse("D4").unwrap()), Value::text("typed"));
    assert_eq!(d.selection.active, CellRef::parse("B2").unwrap(), "window 1 keeps its own selection");

    // Quitting asks once about the workbook, whichever window shows it.
    request_window_close(&mut h);
    let sent = click_commands(&mut h, "Don't Save");
    assert!(sent.contains(&egui::ViewportCommand::Close), "{sent:?}");
    assert!(h.state().session.document_index(book).is_none(), "both windows closed with the workbook");
}

#[test]
fn control_requests_route_to_a_window_and_list_windows() {
    use gridcraft_ui_egui::control::{Outcome, handle};
    let mut h = harness(Services::default());
    let first = h.state().session.active_window().unwrap();
    h.state_mut().run_or_alert("file.new", serde_json::json!({}));
    h.run_steps(2);
    let ctx = h.ctx.clone();
    let call = |h: &mut egui_kittest::Harness<'static, SheetApp>, method: &str, p: serde_json::Value| match handle(h.state_mut(), &ctx, method, &p) {
        Outcome::Done(v) => v,
        Outcome::Screenshot { .. } => serde_json::Value::Null,
    };
    let r = call(&mut h, "engine.execute", serde_json::json!({"command": "cell.set", "params": {"cell": "A1", "input": "one"}, "window": first}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(a1(&h, 0), Value::text("one"));
    assert_eq!(a1(&h, 1), Value::Empty);
    assert_eq!(h.state().session.active_index(), 1, "Book2 stays in front");
    let r = call(&mut h, "cell.get", serde_json::json!({"cell": "A1", "window": first}));
    assert!(r["result"].to_string().contains("one"), "{r}");

    let r = call(&mut h, "window.list", serde_json::json!({}));
    let rows = r["result"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{r}");
    assert_eq!((rows[0]["window"].as_u64(), rows[0]["title"].as_str(), rows[0]["dirty"].as_bool()), (Some(first), Some("Book1"), Some(true)));
    assert_eq!(rows[1]["active"].as_bool(), Some(true));
    let r = call(&mut h, "engine.execute", serde_json::json!({"command": "cell.get", "params": {"cell": "A1"}, "window": 999}));
    assert_eq!(r["ok"], false, "{r}");
}

/// A user's report on macOS: Save As started in some other folder and they had to find the
/// workbook's folder again every time. Once the workbook has a file, the picker is offered a path
/// in its folder (the desktop host opens the dialog there); a new workbook gets a bare name.
#[test]
fn save_as_offers_the_workbooks_own_folder() {
    let dir = std::env::temp_dir().join(format!("gridcraft-save-folder-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let capture = asked.clone();
    let mut h = harness(Services {
        pick_save: Some(Box::new(move |suggested| {
            capture.lock().unwrap().push(suggested.to_string());
            None
        })),
        ..Default::default()
    });
    h.state_mut().open_dialog("saveAs", serde_json::json!({}));
    let book = dir.join("Budget.xlsx");
    h.state_mut().run("file.save", serde_json::json!({"path": book.to_string_lossy()})).unwrap();
    h.state_mut().open_dialog("saveAs", serde_json::json!({}));
    let asked = asked.lock().unwrap().clone();
    assert!(!asked[0].contains(std::path::MAIN_SEPARATOR), "a new workbook: a bare name ({})", asked[0]);
    assert_eq!(asked[1], book.to_string_lossy(), "a saved workbook: its own path");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SAVEDIR.2: the folder chosen in File ▸ Options ▸ Save is where a new workbook's Save As opens;
/// a saved workbook still opens in its own folder; `auto` forgets the choice.
#[test]
fn a_chosen_save_folder_is_offered_for_new_workbooks() {
    let dir = std::env::temp_dir().join(format!("gridcraft-chosen-folder-{}", std::process::id()));
    let (chosen, other) = (dir.join("chosen"), dir.join("other"));
    std::fs::create_dir_all(&chosen).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let capture = asked.clone();
    let mut h = harness(Services {
        pick_save: Some(Box::new(move |suggested| {
            capture.lock().unwrap().push(suggested.to_string());
            None
        })),
        ..Default::default()
    });
    assert!(h.state_mut().run("options.saveFolder", serde_json::json!({"folder": "relative/folder"})).is_err());
    assert!(h.state_mut().run("options.saveFolder", serde_json::json!({"folder": dir.join("missing").to_string_lossy()})).is_err());
    h.state_mut().run("options.saveFolder", serde_json::json!({"folder": chosen.to_string_lossy()})).unwrap();
    assert_eq!(h.state().ui.save_folder.as_deref(), Some(chosen.to_string_lossy().as_ref()));
    h.state_mut().open_dialog("saveAs", serde_json::json!({}));
    let book = other.join("Budget.xlsx");
    h.state_mut().run("file.save", serde_json::json!({"path": book.to_string_lossy()})).unwrap();
    h.state_mut().open_dialog("saveAs", serde_json::json!({}));
    h.state_mut().run("options.saveFolder", serde_json::json!({"folder": "auto"})).unwrap();
    assert_eq!(h.state().ui.save_folder, None);
    let asked = asked.lock().unwrap().clone();
    assert!(asked[0].starts_with(&*chosen.to_string_lossy()), "a new workbook: the chosen folder ({})", asked[0]);
    assert_eq!(asked[1], book.to_string_lossy(), "a saved workbook: its own folder");
    let _ = std::fs::remove_dir_all(&dir);
}

/// RECENT.1: a recent workbook comes off File › Home's list with its ✕ (shown while the row is
/// pointed at; the right-click menu has the same items), and Clear all empties it, as in KhianKrub and PhutKrub.
/// The files themselves are never touched.
#[test]
fn recent_workbooks_come_off_the_list_one_or_all() {
    let mut h = harness(Services::default());
    h.state_mut().ui.language = Language::En;
    h.state_mut().ui.recent = vec!["/khitkrub-tests/a.xlsx".into(), "/khitkrub-tests/b.xlsx".into(), "/khitkrub-tests/c.xlsx".into()];
    h.run_steps(2);
    choose(&mut h, "Open Recent");
    click(&mut h, "All recent workbooks…");
    assert!(h.query_by_label("Remove from list").is_none(), "the ✕ shows only while a row is pointed at");
    h.get_by_label("b.xlsx").hover();
    h.run_steps(2);
    h.get_by_label("Remove from list").click();
    h.run_steps(2);
    assert_eq!(h.state().ui.recent, ["/khitkrub-tests/a.xlsx", "/khitkrub-tests/c.xlsx"]);
    h.get_by_label("Clear all").click();
    h.run_steps(2);
    assert!(h.state().ui.recent.is_empty());
}

/// SAMEFILE.1: a workbook that is open is shown, not opened a second time: here, or by the other
/// running copy of the app that has it.
#[test]
fn a_workbook_that_is_open_is_shown_and_not_opened_again() {
    let dir = std::env::temp_dir().join(format!("khitkrub-same-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<String> = ["a.csv", "b.csv", "elsewhere.csv"].iter().map(|n| dir.join(n).to_string_lossy().into_owned()).collect();
    for p in &paths {
        std::fs::write(p, "1,2\n").unwrap();
    }
    let elsewhere = paths[2].clone();
    let mut h = harness(Services { show_open_file: Some(Box::new(move |p| p == elsewhere)), ..Default::default() });
    let app = h.state_mut();
    app.open_path(&paths[0]);
    app.open_path(&paths[1]);
    let open = app.session.documents().len();
    let active = |app: &SheetApp| app.session.active().and_then(|d| d.path.clone());
    app.open_path(&paths[2]);
    assert_eq!((app.session.documents().len(), active(app)), (open, Some(paths[1].clone())), "the other copy shows it");
    app.show_requested(&paths[0]);
    assert_eq!((app.session.documents().len(), active(app)), (open, Some(paths[0].clone())), "asked for by another copy");
    assert!(app.bring_forward);
    let _ = std::fs::remove_dir_all(&dir);
}
