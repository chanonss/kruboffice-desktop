//! File through real egui input (owner, 2026-12-24): its menu, Alt+F and Esc, the settings and every
//! page in its window over the slide, and the commands they run.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use deckcraft_engine::Session;
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::backstage::{Backstage, Page, PrintScope, format_bytes, print_page_size, print_params, print_slides, split_path};
use crate::{Services, SlideApp};

fn harness(app: SlideApp) -> Harness<'static, SlideApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    // The app keeps asking for frames, so step instead of run().
    h.run_steps(3);
    h
}

fn new_app() -> SlideApp {
    SlideApp::new(Session::with_new(), Services::default())
}

/// A folder of its own for one test's files.
fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("deckcraft-backstage-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Desktop services whose Save dialog answers with `dir`/<suggested name> and records the names.
fn saving_into(dir: &std::path::Path) -> (Services, Rc<RefCell<Vec<String>>>) {
    let asked: Rc<RefCell<Vec<String>>> = Default::default();
    let log = asked.clone();
    let dir = dir.to_path_buf();
    let services = Services {
        pick_save: Some(Box::new(move |suggested: &str| {
            log.borrow_mut().push(suggested.to_string());
            Some(dir.join(suggested).to_string_lossy().to_string())
        })),
        ..Default::default()
    };
    (services, asked)
}

/// Is `r` in File's window?
fn in_window(h: &Harness<'_, SlideApp>, r: egui::Rect) -> bool {
    use krub_icons::file_windows::{PAGE, SETTINGS};
    [PAGE, SETTINGS].iter().any(|name| krub_glass::pane_rect(&h.ctx, name).is_some_and(|w| w.contains(r.center())))
}

/// Clicks the button called `label` in File's window.
fn click_on_page(h: &Harness<'_, SlideApp>, label: &str) {
    let node = h
        .query_all_by_role_and_label(Role::Button, label)
        .find(|n| in_window(h, n.rect()))
        .or_else(|| h.query_all_by_label(label).find(|n| in_window(h, n.rect())));
    node.unwrap_or_else(|| panic!("no “{label}” button in the window")).click();
}

/// Opens the File menu with a click on File.
fn open_menu(h: &mut Harness<'_, SlideApp>) {
    h.get_by_label("File").click();
    h.run_steps(3);
    assert!(h.state().file.menu_open(), "the menu dropped");
}

/// Clicks `label` in the File menu.
fn click_menu(h: &mut Harness<'_, SlideApp>, label: &str) {
    open_menu(h);
    h.query_all_by_label(label).last().unwrap_or_else(|| panic!("no “{label}” in the File menu")).click();
    h.run_steps(3);
}

fn page(h: &Harness<'_, SlideApp>) -> Option<Page> {
    h.state().backstage.as_ref().map(|b| b.page)
}

#[test]
fn page_ids_round_trip_and_unknown_ids_are_refused() {
    for p in Page::ALL {
        assert_eq!(Page::parse(p.id()), Some(p));
    }
    assert_eq!(Page::parse(" SAVEAS "), Some(Page::SaveAs));
    assert_eq!(Page::parse("account"), Some(Page::About));
    assert_eq!(Page::parse("about"), Some(Page::About));
    assert_eq!(Page::parse("share"), None);
    assert_eq!(Page::parse(""), None);
    assert_eq!(split_path("/home/me/Talk.pptx"), ("Talk.pptx".into(), "/home/me".into()));
    assert_eq!(format_bytes(512), "512 bytes");
    assert_eq!(format_bytes(33_485), "32.7 KB");
}

/// File drops a menu under it; the ribbon and the slide stay. Esc closes it.
#[test]
fn file_drops_a_menu_over_the_slide() {
    let mut h = harness(new_app());
    assert!(h.query_by_label("Settings…").is_none());
    open_menu(&mut h);
    for row in ["New Blank Presentation", "Open Recent", "Export", "Print…", "Settings…", "Close File"] {
        assert!(h.query_by_label(row).is_some(), "{row}");
    }
    assert!(h.query_by_label("File").is_some() && h.state().canvas_rect.is_some(), "the ribbon and the slide stay");
    assert!(!h.state().backstage_open(), "no page opens by itself");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!h.state().file.menu_open());
    assert_eq!(h.state().session.documents().len(), 1, "nothing was created or closed");
}

/// Alt+F drops the menu; a row opens its window; Esc closes that, and the keys never reach the slide
/// while the window has them.
#[test]
fn alt_f_and_esc_drive_the_menu_and_its_windows() {
    let mut h = harness(new_app());
    h.key_press_modifiers(Modifiers::ALT, Key::F);
    h.run_steps(3);
    assert!(h.state().file.menu_open());
    h.get_by_label("Presentation information…").click();
    h.run_steps(3);
    assert_eq!(page(&h), Some(Page::Info));
    assert!(h.state().file.has_keys() && !h.state().file.menu_open());
    h.input_mut().events.push(egui::Event::Text("x".into()));
    h.key_press(Key::Delete);
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!h.state().backstage_open() && !h.state().file.has_keys());
    assert!(!h.state().session.active().unwrap().is_dirty(), "the keys never reached the slide");
}

/// The slide can be worked on while a window is open: a click on it takes the keyboard back, and
/// Esc is then the slide's while something is selected there.
#[test]
fn the_slide_can_be_edited_while_a_window_is_open() {
    let mut app = new_app();
    let id = app.run("shape.insert", json!({"preset": "rect", "rect": [20, 300, 200, 100]})).unwrap()["id"].clone();
    app.run("edit.select", json!({"ids": []})).unwrap();
    let mut h = harness(app);
    h.state_mut().run("app.backstage", json!({"page": "recover"})).unwrap();
    h.run_steps(3);
    let slide = h.state().slide_rect.unwrap();
    let scale = slide.width() / 960.0;
    let at = slide.min + egui::vec2(120.0, 350.0) * scale;
    assert!(!in_window(&h, egui::Rect::from_center_size(at, egui::Vec2::ZERO)), "the shape is beside the window");
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::default() });
        h.run_steps(2);
    }
    assert_eq!(h.state().session.active().unwrap().selection.shapes.len(), 1, "{id} is selected");
    assert!(h.state().backstage_open() && !h.state().file.has_keys());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().backstage_open(), "the first Esc is the slide's");
    assert!(h.state().session.active().unwrap().selection.shapes.is_empty());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(!h.state().backstage_open());
}

/// Every page draws its own content.
#[test]
fn every_page_renders() {
    let mut h = harness(new_app());
    let last_theme = deckcraft_model::theme::builtin_themes().last().map(|t| t.name.clone()).unwrap();
    let checks: [(Page, &str); 9] = [
        (Page::New, &last_theme),
        (Page::Open, "Browse…"),
        (Page::Info, "Hidden slides"),
        (Page::Recover, "Local recovery is unavailable"),
        (Page::Options, "Language and Region"),
        (Page::SaveAs, "Not saved yet"),
        (Page::Print, "Print Hidden Slides"),
        (Page::Export, "Create PDF Document"),
        (Page::About, "Credits"),
    ];
    for (p, marker) in checks {
        h.state_mut().run("app.backstage", json!({"page": p.id()})).unwrap();
        h.run_steps(3);
        assert_eq!(page(&h), Some(p));
        assert!(h.query_all_by_label_contains(marker).next().is_some(), "{} shows “{marker}”", p.label());
        let shown = h.query_all_by_label_contains(marker).any(|n| in_window(&h, n.rect()));
        assert!(shown, "{} is in its window", p.label());
    }
    assert!(h.state_mut().run("app.backstage", json!({"page": "share"})).is_err(), "Share (cloud) isn't offered");
}

/// The New tiles stay inside their window, in a narrow application window too (#1421).
#[test]
fn new_tiles_stay_inside_their_window() {
    for width in [1400.0, 560.0] {
        let mut h = harness(new_app());
        h.set_size(egui::vec2(width, 900.0));
        h.state_mut().run("app.backstage", json!({"page": "new"})).unwrap();
        h.run_steps(4);
        let window = krub_glass::pane_rect(&h.ctx, krub_icons::file_windows::PAGE).unwrap();
        assert!(window.right() <= width, "{window:?}");
        for label in ["Harbor", "Ember", "Meadow", "Nocturne", "Paper", "Briefing"] {
            let r = h.get_by_label(label).rect();
            assert!(r.right() <= window.right() - 12.0, "{label} ends at {}, {window:?}", r.right());
        }
    }
}

/// A starter template from File › New opens its deck and closes the window.
#[test]
fn new_template_opens_a_starter_deck() {
    let mut h = harness(new_app());
    h.state_mut().run("app.backstage", json!({"page": "new"})).unwrap();
    h.run_steps(3);
    h.get_by_label("Briefing").click_accesskit();
    h.run_steps(3);
    let doc = &h.state().session.active().unwrap().doc;
    assert_eq!(doc.masters[0].theme.name, "Harbor");
    assert_eq!(doc.slides[0].title(), "Weekly briefing");
    assert_eq!(doc.slides.len(), 5);
    assert!(h.state().backstage.is_none(), "the starter deck shows");
}

/// The menu and New create presentations, which closes the window.
#[test]
fn new_creates_a_presentation() {
    let mut h = harness(new_app());
    h.state_mut().run("app.backstage", json!({"page": "new"})).unwrap();
    h.run_steps(3);
    h.get_by_label("Blank Presentation").click();
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 2);
    assert!(h.state().backstage.is_none(), "the new presentation shows");

    let theme = deckcraft_model::theme::builtin_themes().into_iter().nth(1).unwrap();
    h.state_mut().run("app.backstage", json!({"page": "new"})).unwrap();
    h.run_steps(3);
    h.get_by_label(&theme.name).click();
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 3);
    assert_eq!(h.state().session.active().unwrap().doc.masters[0].theme.name, theme.name);
    assert!(h.state().backstage.is_none());
    click_menu(&mut h, "New Blank Presentation");
    assert_eq!(h.state().session.documents().len(), 4);
}

/// Open lists recent presentations by name (filtered by the search box) and opens one.
#[test]
fn open_lists_recent_files_and_opens_one() {
    let dir = temp_dir("open");
    let path = dir.join("Quarterly review.pptx").to_string_lossy().to_string();
    let mut s = Session::with_new();
    s.execute("file.saveAs", &json!({"path": path})).unwrap();
    let mut app = SlideApp::new(Session::with_new(), Services::default());
    app.ui.recent = vec![path.clone(), dir.join("Other.pptx").to_string_lossy().to_string()];
    let mut h = harness(app);
    h.state_mut().run("app.backstage", json!({"page": "open"})).unwrap();
    h.run_steps(3);
    assert!(h.query_by_label("Other.pptx").is_some());
    h.state_mut().backstage.as_mut().unwrap().query = "quarter".into();
    h.run_steps(2);
    assert!(h.query_by_label("Other.pptx").is_none(), "the search box filters by name");
    h.get_by_label("Quarterly review.pptx").click();
    h.run_steps(1);
    // The file is read in the background (#350); its progress window shows meanwhile.
    for _ in 0..300 {
        if h.state().opening.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 2);
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), Some(path.as_str()));
    assert!(h.state().backstage.is_none(), "the opened presentation shows");
    assert_eq!(h.state().ui.recent.first(), Some(&path));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Save As saves through the Save dialog and the presentation takes the new file; Export writes
/// copies (PDF, another file type) and leaves the presentation's own file alone.
#[test]
fn save_as_and_export_run_the_file_commands() {
    let dir = temp_dir("saveas");
    let (services, asked) = saving_into(&dir);
    let mut h = harness(SlideApp::new(Session::with_new(), services));
    let title = h.state().session.active().unwrap().title();

    // Save on a presentation without a file asks where, as Save As does.
    click_menu(&mut h, "Save");
    let pptx = dir.join(format!("{title}.pptx")).to_string_lossy().to_string();
    assert!(std::path::Path::new(&pptx).is_file(), "saved as PowerPoint by default");
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), Some(pptx.as_str()));
    assert!(h.state().backstage.is_none(), "no page in between");

    // Export › Create PDF Document.
    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(3);
    click_on_page(&h, "Create PDF");
    h.run_steps(3);
    let pdf = std::fs::read(dir.join(format!("{title}.pdf"))).unwrap();
    assert!(pdf.starts_with(b"%PDF"));

    // Export › Change File Type › Outline.
    click_on_page(&h, "Change File Type");
    h.run_steps(3);
    click_on_page(&h, "Outline (*.txt)");
    h.run_steps(2);
    click_on_page(&h, "Save As");
    h.run_steps(3);
    assert!(dir.join(format!("{title}.txt")).is_file());
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), Some(pptx.as_str()), "exports are copies");
    // Once saved, the picker is offered paths in the presentation's folder (a user's report).
    let in_dir = |ext: &str| dir.join(format!("{title}.{ext}")).to_string_lossy().into_owned();
    assert_eq!(*asked.borrow(), vec![format!("{title}.pptx"), in_dir("pdf"), in_dir("txt")]);

    // Save with a file saves in place and goes back.
    h.state_mut().run("slide.new", json!({})).unwrap();
    click_menu(&mut h, "Save");
    assert!(!h.state().session.active().unwrap().is_dirty());
    assert_eq!(asked.borrow().len(), 3, "no Save dialog for a presentation with a file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Export › Change File Type › PNG offers "Transparent background" (#784): the PNG it saves
/// leaves the slide background out. Other types don't show the option.
#[test]
fn change_file_type_png_can_leave_the_background_transparent() {
    let dir = temp_dir("png-clear");
    let (services, _) = saving_into(&dir);
    let mut h = harness(SlideApp::new(Session::with_new(), services));
    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(3);
    click_on_page(&h, "Change File Type");
    h.run_steps(3);
    assert!(h.query_by_label("Transparent background").is_none(), "only PNG has the option");
    click_on_page(&h, "PNG Picture (*.png)");
    h.run_steps(2);
    h.get_by_label("Transparent background").click();
    h.run_steps(2);
    assert!(h.state().backstage.as_ref().is_some_and(|b| b.png_transparent));
    click_on_page(&h, "Save As");
    h.run_steps(3);
    let title = h.state().session.active().unwrap().title();
    let png = std::fs::read(dir.join(format!("{title}.png"))).unwrap();
    let img = deckcraft_render::decode_image(&png).unwrap();
    assert_eq!(img.get_pixel(2, 2).0[3], 0, "the background is left out");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Export › Change File Type exports every slide as its own picture, PNG or JPEG (#2019).
#[test]
fn change_file_type_exports_all_slides_as_pictures() {
    let dir = temp_dir("all-slides");
    let (services, asked) = saving_into(&dir);
    let mut h = harness(SlideApp::new(Session::with_new(), services));
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.state_mut().run("slide.new", json!({})).unwrap();
    let title = h.state().session.active().unwrap().title();
    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(3);
    click_on_page(&h, "Change File Type");
    h.run_steps(3);
    click_on_page(&h, "JPEG Pictures, all slides (*.jpg)");
    h.run_steps(2);
    assert!(h.query_by_label("Transparent background").is_none(), "JPEG has no transparency");
    click_on_page(&h, "Save As");
    h.run_steps(3);
    for k in 1..=3 {
        let jpg = std::fs::read(dir.join(format!("{title}{k}.jpg"))).unwrap();
        assert!(jpg.starts_with(&[0xFF, 0xD8]), "slide {k} is a JPEG");
    }
    assert!(!dir.join(format!("{title}4.jpg")).exists(), "one picture per slide");

    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(3);
    click_on_page(&h, "Change File Type");
    h.run_steps(3);
    click_on_page(&h, "PNG Pictures, all slides (*.png)");
    h.run_steps(2);
    assert!(h.query_by_label("Transparent background").is_some(), "all-slides PNG keeps the option");
    click_on_page(&h, "Save As");
    h.run_steps(3);
    for k in 1..=3 {
        assert!(dir.join(format!("{title}{k}.png")).is_file(), "slide {k} as PNG");
    }
    assert_eq!(*asked.borrow(), vec![format!("{title}.jpg"), format!("{title}.png")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Save As shows every type in its open list: the last one is picked by a click, not hidden
/// below the list's default height (#2019).
#[test]
fn save_as_type_list_shows_every_type() {
    let mut h = harness(new_app());
    h.state_mut().run("app.backstage", json!({"page": "saveAs"})).unwrap();
    h.run_steps(3);
    h.get_by_label("Save as type").click();
    h.run_steps(3);
    let (last, label, _) = crate::backstage::SAVE_TYPES[crate::backstage::SAVE_TYPES.len() - 1];
    h.get_by_label(label).click();
    h.run_steps(3);
    assert_eq!(h.state().backstage.as_ref().map(|b| b.file_type), Some(last));
}

/// Close closes a saved presentation at once and asks about unsaved changes first. After the last
/// one a blank presentation shows (owner, 2026-12-24).
#[test]
fn close_closes_and_asks_about_unsaved_changes() {
    let mut h = harness(new_app());
    let first = h.state().session.active().unwrap().uid;
    click_menu(&mut h, "Close File");
    assert_eq!(h.state().session.documents().len(), 1, "a blank presentation takes its place");
    let blank = h.state().session.active().unwrap().uid;
    assert_ne!(blank, first);

    // Unsaved: Cancel keeps it, Don't Save closes it.
    h.state_mut().run("slide.new", json!({})).unwrap();
    click_menu(&mut h, "Close File");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("close"));
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(h.state().session.active().unwrap().uid, blank);
    click_menu(&mut h, "Close File");
    h.get_by_label("Don't Save").click();
    h.run_steps(3);
    assert_ne!(h.state().session.active().unwrap().uid, blank);
    assert!(!h.state().session.active().unwrap().is_dirty());
}

/// Ctrl+W asks too (it used to close unsaved presentations without a word).
#[test]
fn ctrl_w_asks_before_closing_unsaved_changes() {
    let mut h = harness(new_app());
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::W);
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 1);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("close"));
}

/// With the Thai interface the Save Changes prompt is all Thai: Don't Save and Cancel were English
/// among a Thai question and Save.
#[test]
fn the_save_changes_prompt_is_in_thai() {
    let mut h = harness(new_app());
    h.state_mut().run("ui.language", json!({"value": "th"})).unwrap();
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::W);
    h.run_steps(3);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("close"));
    for button in ["บันทึก", "ไม่บันทึก", "ยกเลิก"] {
        // บันทึก is also the Record tab's name.
        assert!(h.query_all_by_label(button).next().is_some(), "{button}");
    }
    for english in ["Save", "Don't Save", "Cancel"] {
        assert!(h.query_by_label(english).is_none(), "{english} is still English");
    }
    crate::i18n::set_current(crate::i18n::Lang::from_pref("th"));
    assert_eq!(crate::i18n::fmt(tl!("{count} presentations"), &[("count", "2")]), "งานนำเสนอ 2 ชุด");
}

/// Framed by a page that keeps the files (`?host=parent`), the Close prompt's Save is a real save:
/// when the page doesn't get the file the presentation stays open with its changes, and when it
/// does the presentation closes. (A plain browser download closes either way.)
#[test]
fn host_close_prompt_keeps_the_presentation_when_the_save_fails() {
    for fail in [true, false] {
        let services = Services {
            host_save: Some(Box::new(move |_: &str, _: &[u8], _: bool| if fail { Err("the page is gone".into()) } else { Ok(()) })),
            download: Some(Box::new(|_: &str, _: &[u8]| {})),
            ..Default::default()
        };
        let mut h = harness(SlideApp::new(Session::with_new(), services));
        h.state_mut().run("slide.new", json!({})).unwrap();
        h.run_steps(2);
        h.key_press_modifiers(Modifiers::COMMAND, Key::W);
        h.run_steps(3);
        assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("close"));
        // Enter is the prompt's Save.
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert!(h.state().dialog.is_none(), "fail={fail}");
        // Closed, a blank presentation takes its place.
        assert_eq!(h.state().session.active().unwrap().is_dirty(), fail, "fail={fail}: the edited one is still open");
    }
}

/// Framed by a page that keeps the files, Save As › Save under the presentation's own name goes
/// back to the slide once the page has the file. The bug this prevents: that save leaves the
/// file and the dirty flag as they were, so the Save As page stayed open and a second click sent
/// the file again.
#[test]
fn host_save_as_under_the_same_name_returns_to_the_slide() {
    let got: Rc<RefCell<Vec<(String, bool)>>> = Default::default();
    let saves = got.clone();
    let services = Services {
        host_save: Some(Box::new(move |name: &str, _: &[u8], save_as: bool| {
            saves.borrow_mut().push((name.to_string(), save_as));
            Ok(())
        })),
        download: Some(Box::new(|_: &str, _: &[u8]| {})),
        ..Default::default()
    };
    let mut app = SlideApp::new(Session::new(), services);
    app.start_for_host().unwrap();
    let deck = deckcraft_engine::cmd::file::save_bytes(&Session::with_new().doc().unwrap().doc, "pptx").unwrap();
    app.open_from_host(Some("deck.pptx"), &deck);
    let mut h = harness(app);
    h.state_mut().run("app.backstage", json!({"page": "saveAs"})).unwrap();
    h.run_steps(3);
    click_on_page(&h, "Save");
    h.run_steps(3);
    assert_eq!(*got.borrow(), [("deck.pptx".to_string(), true)]);
    assert!(h.state().backstage.is_none(), "the save returns to the slide");
}

/// Info shows the presentation's counts and properties, and edits them through file.properties.
#[test]
fn info_shows_and_edits_the_properties() {
    let mut app = new_app();
    app.run("file.properties", json!({"title": "Quarterly", "keywords": "sales"})).unwrap();
    app.run("slide.new", json!({})).unwrap();
    app.run("slide.hide", json!({})).unwrap();
    let mut h = harness(app);
    h.state_mut().run("app.backstage", json!({"page": "info"})).unwrap();
    h.run_steps(3);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Title").value().as_deref(), Some("Quarterly"));
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Tags").value().as_deref(), Some("sales"));
    assert!(h.query_all_by_label("Not saved yet").next().is_some());
    let author = h.get_by_role_and_label(Role::TextInput, "Author");
    author.click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Author").type_text("Ada");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session.active().unwrap().doc.props.author, "Ada");
    // Esc in a field leaves the field; the next one closes the window.
    assert!(h.state().backstage_open());
}

/// Leaving a property field with a click on another field keeps what was typed.
#[test]
fn info_keeps_a_property_draft_when_another_field_is_clicked() {
    let mut h = harness(new_app());
    h.state_mut().run("app.backstage", json!({"page": "info"})).unwrap();
    h.run_steps(3);
    h.get_by_role_and_label(Role::TextInput, "Author").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Author").type_text("Ada");
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Title").click();
    h.run_steps(4);
    assert_eq!(h.state().session.active().unwrap().doc.props.author, "Ada");
}

/// Save straight from a property field saves what was typed.
#[test]
fn info_saves_a_property_draft_when_save_is_clicked() {
    let dir = temp_dir("info-save");
    let path = dir.join("Draft.pptx").to_string_lossy().to_string();
    let mut s = Session::with_new();
    s.execute("file.saveAs", &json!({"path": path})).unwrap();
    let mut h = harness(SlideApp::new(s, Services::default()));
    h.state_mut().run("app.backstage", json!({"page": "info"})).unwrap();
    h.run_steps(3);
    h.get_by_role_and_label(Role::TextInput, "Author").scroll_to_me();
    h.run_steps(8);
    h.get_by_role_and_label(Role::TextInput, "Author").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Author").type_text("Ada");
    h.run_steps(2);
    click_menu(&mut h, "Save");
    let doc = h.state().session.active().unwrap();
    assert_eq!(doc.doc.props.author, "Ada");
    assert!(!doc.is_dirty(), "the author went into the saved file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The desktop starts on a blank presentation (owner, 2026-12-24), ready to type in, with no page
/// or window over it. It gives way to the first one opened or created while it is untouched.
#[test]
fn the_desktop_starts_on_a_blank_presentation() {
    let mut h = harness(SlideApp::new(Session::new(), Services::default()));
    assert_eq!(h.state().session.documents().len(), 1);
    assert!(!h.state().session.active().unwrap().is_dirty());
    assert!(h.query_by_label("File").is_some(), "the ribbon shows");
    assert!(!h.state().backstage_open() && !h.state().file.menu_open());

    h.state_mut().run("file.new", json!({"template": "Briefing"})).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 1, "the untouched blank one is gone");
    assert_eq!(h.state().session.active().unwrap().doc.slides.len(), 5);
    h.state_mut().run("file.new", json!({})).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 2, "one the user made stays");

    // Edited, the first blank one stays too.
    let mut h = harness(SlideApp::new(Session::new(), Services::default()));
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.run_steps(2);
    h.state_mut().run("file.new", json!({})).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().session.documents().len(), 2);
}

/// The browser's start screen is not a hidden slide: typing, pasting and IME events must not create
/// or edit a presentation.
#[test]
fn start_screen_ignores_text_paste_and_ime() {
    let (mut h, _) = web_start(Some(Vec::new()), "en");
    h.input_mut().events.extend([
        egui::Event::Text("x".into()),
        egui::Event::Paste("pasted".into()),
        egui::Event::Ime(egui::ImeEvent::Preedit { text: "あ".into(), active_range_chars: None }),
        egui::Event::Ime(egui::ImeEvent::Commit("あ".into())),
    ]);
    h.run_steps(2);
    assert!(h.state().session.documents().is_empty(), "the start screen has no slide to edit");
    assert!(h.state().status.is_none(), "typing, paste and IME were ignored, not run and refused");
    assert!(h.output().platform_output.ime.is_none(), "the start screen publishes no input-method descriptor");
}

/// The start screen keeps the shortcuts that open something in the app: the command palette and
/// the settings, which float over it; Esc closes them. Pages about a presentation are refused.
#[test]
fn start_screen_opens_the_palette_and_the_settings() {
    let (mut h, _) = web_start(Some(Vec::new()), "en");
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
    h.run_steps(3);
    assert!(h.state().palette.is_some(), "Ctrl+Shift+P opens the command palette");
    assert!(h.state().session.active().is_none(), "without creating a presentation");

    let (mut h, _) = web_start(Some(Vec::new()), "en");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    h.run_steps(3);
    assert_eq!(page(&h), Some(Page::Options), "Ctrl+, opens the settings");
    assert!(h.query_by_label("Hello! What would you like to present?").is_some(), "over the start screen");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(page(&h), None);
    assert!(h.state().session.active().is_none(), "without creating a presentation");
    assert!(h.state_mut().run("app.backstage", json!({"page": "print"})).is_err(), "nothing to print");
}

/// Ctrl+O asks the app's open dialog on the start screen. The open dialog is a mock service, not the
/// host's picker.
#[test]
fn start_screen_opens_files_from_the_keyboard() {
    let opens: Rc<RefCell<Vec<String>>> = Default::default();
    let log = opens.clone();
    let (mut h, _) = web_start(Some(Vec::new()), "en");
    h.state_mut().services.pick_open = Some(Box::new(move |purpose: &str| {
        log.borrow_mut().push(purpose.to_string());
        None
    }));
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    h.run_steps(3);
    assert_eq!(*opens.borrow(), ["open"], "Ctrl+O asks the app's open dialog once");
    assert!(h.state().session.active().is_none() && h.state().web_start_screen(), "a cancelled open leaves the start screen");
}

/// Document commands stay off the empty start screen: no save picker, find palette, hyperlink
/// dialog, close prompt, status error or page.
#[test]
fn start_screen_ignores_document_shortcuts() {
    let saves: Rc<RefCell<Vec<String>>> = Default::default();
    let log = saves.clone();
    let (mut h, _) = web_start(Some(Vec::new()), "en");
    h.state_mut().services.pick_save = Some(Box::new(move |suggested: &str| {
        log.borrow_mut().push(suggested.to_string());
        None
    }));
    for (mods, key) in [(Modifiers::COMMAND, Key::S), (Modifiers::COMMAND, Key::K), (Modifiers::COMMAND, Key::F), (Modifiers::COMMAND, Key::W)] {
        h.key_press_modifiers(mods, key);
        h.run_steps(2);
        assert!(h.state().session.documents().is_empty(), "{key:?} created no document");
        assert!(h.state().web_start_screen() && page(&h).is_none(), "{key:?} left the start screen in place");
        assert!(h.state().status.is_none(), "{key:?} was ignored rather than run and refused");
        assert!(h.state().dialog.is_none(), "{key:?} opened no document dialog");
        assert!(h.state().palette.is_none(), "{key:?} opened no find palette");
    }
    assert!(saves.borrow().is_empty(), "Ctrl+S did not ask for a file");
}

/// #346: a file picked in Open that can't be read used to be dropped without a word. The
/// reason shows over the blank presentation.
#[test]
fn a_file_that_cant_be_opened_says_why() {
    let dir = temp_dir("unreadable");
    let path = dir.join("Notes.pptx");
    std::fs::write(&path, b"not a presentation").unwrap();
    let picked = path.to_string_lossy().to_string();
    let services = Services { pick_open: Some(Box::new(move |_: &str| Some(picked.clone()))), ..Default::default() };
    let mut h = harness(SlideApp::new(Session::new(), services));
    h.state_mut().run("app.backstage", json!({"page": "open"})).unwrap();
    h.run_steps(2);
    h.get_by_label("Browse…").click();
    h.run_steps(3);
    // The file is read in the background (#350): wait for it.
    for _ in 0..500 {
        if h.state().opening.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    assert!(h.state().session.active().unwrap().path.is_none(), "still the blank presentation");
    assert!(h.query_by_label_contains("not a presentation DeckCraft can read").is_some(), "the error is on screen");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Print previews the pages its settings make and prints through a PDF opened in the system
/// viewer.
#[test]
fn print_previews_pages_and_prints_a_pdf() {
    let dir = temp_dir("print");
    let (services, _) = saving_into(&dir);
    let mut app = SlideApp::new(Session::with_new(), services);
    for _ in 0..3 {
        app.run("slide.new", json!({})).unwrap();
    }
    app.run("slide.hide", json!({"index": 1})).unwrap();
    let mut h = harness(app);
    h.key_press_modifiers(Modifiers::COMMAND, Key::P);
    h.run_steps(3);
    assert_eq!(page(&h), Some(Page::Print), "Ctrl+P opens File › Print");
    assert!(h.query_by_label("1 of 3").is_some(), "hidden slides are left out");
    h.state_mut().backstage.as_mut().unwrap().print_layout = "h4";
    h.run_steps(2);
    assert!(h.query_by_label("1 of 1").is_some(), "four slides a page");
    h.state_mut().backstage.as_mut().unwrap().print_layout = "slides";
    h.state_mut().backstage.as_mut().unwrap().print_hidden = true;
    h.run_steps(2);
    assert!(h.query_by_label("1 of 4").is_some());
    h.get_by_label("Next Page").click();
    h.run_steps(2);
    assert!(h.query_by_label("2 of 4").is_some());
    {
        let bs = h.state_mut().backstage.as_mut().unwrap();
        bs.print_scope = PrintScope::Custom;
        bs.print_range = "9".into();
    }
    h.run_steps(2);
    assert!(h.query_by_label_contains("outside them").is_some(), "a bad range says why");
    h.state_mut().backstage.as_mut().unwrap().print_range = "1-2".into();
    h.run_steps(2);
    click_on_page(&h, "Print");
    h.step();
    let url = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.as_str()),
            _ => None,
        })
        .expect("Print emits an egui OpenUrl command");
    assert!(url.contains("deckcraft-print-"), "print preview uses its private directory: {url}");
    let path = url.strip_prefix("file://").expect("print preview URL is a file URL");
    #[cfg(windows)]
    let path = path.strip_prefix('/').unwrap_or(path);
    let printed = std::path::Path::new(path);
    assert!(printed.is_file(), "the PDF at the emitted URL was written: {url}");
    assert!(std::fs::read(printed).unwrap().starts_with(b"%PDF"));
    let _ = std::fs::remove_dir_all(printed.parent().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn print_slides_follow_the_settings() {
    let mut s = Session::with_new();
    for _ in 0..4 {
        s.execute("slide.new", &json!({})).unwrap();
    }
    s.execute("slide.hide", &json!({"index": 2})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let mut bs = Backstage::new(Page::Print, (1, Some(0)));
    assert_eq!(print_slides(&doc, &bs, 0).unwrap(), vec![0, 1, 3, 4]);
    bs.print_hidden = true;
    assert_eq!(print_slides(&doc, &bs, 0).unwrap().len(), 5);
    bs.print_scope = PrintScope::Current;
    assert_eq!(print_slides(&doc, &bs, 2).unwrap(), vec![2], "the current slide prints even when hidden");
    bs.print_scope = PrintScope::Custom;
    bs.print_range = "2-4".into();
    bs.print_hidden = false;
    assert_eq!(print_slides(&doc, &bs, 0).unwrap(), vec![1, 3]);
    bs.print_layout = "h6";
    assert_eq!(print_params(&bs, &[1, 3])["perPage"], 6);
    assert_eq!(print_params(&bs, &[1, 3])["layout"], "handouts");
    assert_eq!(print_params(&bs, &[1])["paper"], "letter");
    assert_eq!(print_page_size(&bs, &doc), (612.0, 792.0));
    bs.print_paper = "a4";
    bs.print_landscape = true;
    assert_eq!(print_params(&bs, &[1])["orientation"], "landscape");
    let (w, h) = print_page_size(&bs, &doc);
    assert!((w - 841.89).abs() < 0.01 && (h - 595.28).abs() < 0.01);
    bs.print_layout = "slides";
    assert_eq!(print_page_size(&bs, &doc), (doc.slide_size.width as f32, doc.slide_size.height as f32), "slides print slide-shaped");
}

/// Settings… opens on a tile for each category; a tile shows its settings, Back returns, and a
/// change applies at once. The search finds a setting by its words.
#[test]
fn the_settings_panel_walks_through_the_categories() {
    let mut h = harness(new_app());
    click_menu(&mut h, "Settings…");
    assert_eq!(page(&h), Some(Page::Options));
    let pane = |h: &Harness<'_, SlideApp>| h.state().backstage.as_ref().map(|b| b.options_pane.clone()).unwrap();
    assert_eq!(pane(&h), "", "every category first");
    click_on_page(&h, "Display");
    h.run_steps(3);
    assert_eq!(pane(&h), "display");
    crate::dialogs::preferences_tests::pick(&mut h, "Interface theme", "Dark");
    h.run_steps(3);
    assert_eq!(h.state().ui.brightness, crate::theme::Brightness::Dark);
    click_on_page(&h, "Back");
    h.run_steps(3);
    assert_eq!(pane(&h), "");
    click_on_page(&h, "Forward");
    h.run_steps(3);
    assert_eq!(pane(&h), "display");

    h.ctx.memory_mut(|m| m.request_focus(krub_icons::file_panel::search_id()));
    h.run_steps(2);
    h.event(egui::Event::Text("smart guides".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Show smart guides").is_some(), "found in another category");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().backstage_open() && h.query_by_label("Show smart guides").is_none(), "Esc clears the search first");
    click_on_page(&h, "Close panel");
    h.run_steps(3);
    assert!(!h.state().backstage_open());
}

// ------------------------------------------------------------ the web start screen

/// A web app with nothing open and browser drafts `list` (`None` while loading), plus the draft actions
/// the host was asked for.
fn web_start(list: Option<Vec<crate::BrowserDraft>>, language: &str) -> (Harness<'static, SlideApp>, Rc<RefCell<Vec<(crate::DraftAction, String)>>>) {
    web_start_with(list, language, false)
}

/// [`web_start`] in a browser that may remove drafts by itself (`fragile`) or not.
fn web_start_with(
    list: Option<Vec<crate::BrowserDraft>>,
    language: &str,
    fragile: bool,
) -> (Harness<'static, SlideApp>, Rc<RefCell<Vec<(crate::DraftAction, String)>>>) {
    let asked: Rc<RefCell<Vec<(crate::DraftAction, String)>>> = Rc::default();
    let log = asked.clone();
    let mut app = SlideApp::new(Session::new(), Services::default());
    app.ui.language = language.into();
    app.services.browser_recovery = Some(crate::BrowserRecoveryServices {
        drafts: Box::new(move |_| list.clone()),
        act: Box::new(move |what, id| log.borrow_mut().push((what, id.to_string()))),
        fragile: Box::new(move || fragile),
        open_draft: Box::new(|| None),
    });
    // Tall: the themes and starter decks push the drafts below an ordinary window's fold.
    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 2600.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    (h, asked)
}

/// The OpenUrl commands (url, new tab) the last frame asked the browser for.
fn opened_urls<S>(h: &Harness<'_, S>) -> Vec<(String, bool)> {
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::OpenUrl(o) => Some((o.url.clone(), o.new_tab)),
            _ => None,
        })
        .collect()
}

/// The web start screen lists the drafts kept in the browser; a click opens one in a new tab, the ⋮
/// menu downloads or discards it (after asking), and storage still loading or empty says so.
#[test]
fn web_home_lists_browser_drafts_and_opens_one_in_a_new_tab() {
    use crate::{BrowserDraft, DraftAction};
    let two = vec![
        BrowserDraft { id: "doc-1".into(), name: "Monthly report".into(), saved: "29/10/2026, 14:32".into() },
        BrowserDraft { id: "doc-2".into(), name: "Class slides".into(), saved: "28/10/2026, 09:10".into() },
    ];
    let (mut h, asked) = web_start(Some(two.clone()), "en");
    assert!(h.query_by_label("Hello! What would you like to present?").is_some(), "the web start screen, not File's Home");
    assert!(h.query_by_label("Drafts on this device").is_some());
    assert!(h.query_by_label("Monthly report (draft)").is_some(), "each draft says it is one");
    assert!(h.query_by_label_contains("may remove drafts by itself").is_none(), "this browser keeps them");
    assert!(h.query_by_label("Blank Presentation").is_some() && h.query_all_by_label_contains("Example slides").count() >= 2);
    assert!(h.query_by_label("Open file").is_some() && h.query_by_label("KrubOffice apps").is_some(), "the top bar");
    assert!(h.query_by_label("Print").is_none(), "no File pages");
    let mut opened = Vec::new();
    h.get_by_label("Class slides (draft)").click();
    for _ in 0..2 {
        h.step();
        opened.extend(opened_urls(&h));
    }
    assert_eq!(opened, [("./?draft=doc-2".to_string(), true)]);
    assert!(asked.borrow().is_empty(), "this tab does not restore the draft");
    h.get_all_by_label("More options").next().unwrap().click();
    h.run_steps(2);
    h.get_by_label("Download a copy").click();
    h.run_steps(2);
    assert_eq!(asked.borrow().last(), Some(&(DraftAction::Download, "doc-1".to_string())));
    h.get_all_by_label("More options").next().unwrap().click();
    h.run_steps(2);
    h.get_by_label("Discard draft…").click();
    h.run_steps(2);
    assert_eq!(asked.borrow().len(), 1, "discarding asks first (only the download was asked)");
    h.get_by_label("Discard draft").click();
    h.run_steps(2);
    assert_eq!(asked.borrow().last(), Some(&(DraftAction::Discard, "doc-1".to_string())));
    assert!(h.state().session.active().is_none(), "nothing opens here; the new tab holds the draft");

    let (h, _) = web_start_with(Some(two), "en", true);
    assert!(h.query_by_label_contains("may remove drafts by itself").is_some(), "a browser that may clear them says so");
    let (h, _) = web_start(None, "en");
    assert!(h.query_by_label("Loading drafts…").is_some());
    let (h, _) = web_start(Some(Vec::new()), "en");
    assert!(h.query_by_label_contains("pick up where you left off").is_some());
}

/// Blank, a theme and a starter deck (the "+ Example slides" link under its theme) each open in a
/// new tab with their own address, and the start screen stays as it is.
#[test]
fn web_home_tiles_open_in_a_new_tab() {
    let (mut h, _) = web_start(Some(Vec::new()), "en");
    let starter = deckcraft_engine::templates::matching("").first().map(|s| s.name).unwrap();
    let theme = deckcraft_model::theme::builtin_themes().into_iter().find(|t| t.name != "DeckCraft").map(|t| t.name).unwrap();
    for (label, url) in [
        ("Blank Presentation", "./?new=blank".to_string()),
        (theme.as_str(), format!("./?theme={}", crate::backstage::web_home_url_component(&theme))),
        (format!("+ Example slides: {starter}").as_str(), format!("./?template={}", crate::backstage::web_home_url_component(starter))),
    ] {
        let mut opened = Vec::new();
        h.get_all_by_label(label).next().unwrap().click();
        for _ in 0..2 {
            h.step();
            opened.extend(opened_urls(&h));
        }
        assert_eq!(opened, [(url, true)], "{label}");
        assert!(h.state().session.active().is_none(), "{label}: the new tab holds the deck");
    }
}

/// The nine-dot app switcher lists the suite: KhianKrub and KhitKrub are live links that open in a new tab,
/// PhutKrub is marked as this app, and nothing is "coming soon" any more.
#[test]
fn the_app_switcher_links_to_the_other_two_apps() {
    let (mut h, _) = web_start(Some(Vec::new()), "en");
    h.get_by_label("KrubOffice apps").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Coming soon").is_none());
    assert!(h.query_by_label("PhutKrub, Presentations").is_some(), "this app is listed, marked Here");
    for (label, url) in [("KhianKrub, Documents", "https://khiankrub.app/"), ("KhitKrub, Spreadsheets", "https://khitkrub.app/")] {
        let mut opened = Vec::new();
        h.get_by_label(label).click();
        for _ in 0..2 {
            h.step();
            opened.extend(opened_urls(&h));
        }
        assert_eq!(opened, [(url.to_string(), true)], "{label} opens in a new tab");
        h.get_by_label("KrubOffice apps").click();
        h.run_steps(3);
    }
}

/// The start screen is in Thai when the interface is.
#[test]
fn the_web_start_screen_is_in_thai() {
    let (h, _) = web_start(Some(Vec::new()), "th");
    for label in ["งานนำเสนอเปล่า", "เปิดไฟล์", "ฉบับร่างในอุปกรณ์นี้", "+ สไลด์ตัวอย่าง: แสงเหนือ"]
    {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(h.query_by_label_contains("จะนำเสนออะไรดีครับ").is_some());
}

/// Without a host that keeps drafts (the desktop app) there is no start screen: a blank
/// presentation shows.
#[test]
fn without_browser_drafts_there_is_no_start_screen() {
    let mut app = SlideApp::new(Session::new(), Services::default());
    app.ui.language = "en".into();
    let mut h = harness(app);
    h.run_steps(2);
    assert!(h.query_by_label("Hello! What would you like to present?").is_none());
    assert!(!h.state().web_start_screen() && h.state().session.active().is_some());
}

/// About replaces the account entry and still opens the credits dialog.
#[test]
fn about_has_product_links_and_credits_without_account_controls() {
    let mut h = harness(new_app());
    click_menu(&mut h, "About PhutKrub");
    assert_eq!(page(&h), None);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("about"));
    assert!(h.query_by_label("User Information").is_none());
    // The About shared by the three apps (owner, 2026-11-18).
    assert!(h.query_by_label("Original project DeckCraft").is_some());
    assert!(h.query_by_label("KrubOffice on GitHub").is_some());
    assert!(h.query_by_label("Contributors").is_some());
    assert!(h.query_by_label("AI models").is_some());
}

/// At the 900-point minimum window width About's Appearance stays in its window.
#[test]
fn about_appearance_stays_in_its_window_at_minimum_width() {
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        new_app(),
    );
    h.state_mut().run("app.backstage", json!({"page": "about"})).unwrap();
    h.run_steps(3);
    let r = h.query_all_by_role_and_label(Role::ComboBox, "Appearance").next().expect("Appearance selector").rect();
    assert!(r.right() <= 900.0, "Appearance selector ends at {}, inside the window", r.right());
}

/// Owner, 2026-11-17: the web start screen lists the Google Drive files this browser opened or
/// saved. A file opens from Drive in a new tab (`./?drive=<id>`), so it is saved back there; a
/// file with unsaved changes here says so, its draft isn't listed again as a draft of its own, and
/// a click asks whether to open those changes or the Drive version (which leaves them behind).
#[test]
fn web_home_lists_google_drive_files_with_their_unsaved_changes() {
    use crate::{BrowserDraft, DraftAction};
    let asked: Rc<RefCell<Vec<(DraftAction, String)>>> = Rc::default();
    let log = asked.clone();
    let drafts = vec![
        BrowserDraft { id: "doc-1".into(), name: "Monthly report".into(), saved: "29/10/2026, 14:32".into() },
        BrowserDraft { id: "doc-2".into(), name: "Class slides".into(), saved: "28/10/2026, 09:10".into() },
    ];
    let mut app = SlideApp::new(Session::new(), Services::default());
    app.ui.language = "en".into();
    app.services.browser_recovery = Some(crate::BrowserRecoveryServices {
        drafts: Box::new(move |_| Some(drafts.clone())),
        act: Box::new(move |what, id| log.borrow_mut().push((what, id.to_string()))),
        fragile: Box::new(|| false),
        open_draft: Box::new(|| None),
    });
    app.services.google_drive = Some(crate::DriveServices {
        recent: Box::new(|_| {
            vec![
                krub_drive::RecentDriveFile { id: "1pitch".into(), name: "Pitch.pptx".into(), when: "17/11/2026".into(), draft: None },
                krub_drive::RecentDriveFile {
                    id: "1class".into(),
                    name: "Class.pptx".into(),
                    when: "16/11/2026".into(),
                    draft: Some("doc-2".into()),
                },
            ]
        }),
        ..Default::default()
    });
    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 2600.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    let click = |h: &mut Harness<'static, SlideApp>, label: &str| {
        h.get_by_label(label).click();
        let mut opened = Vec::new();
        for _ in 0..2 {
            h.step();
            opened.extend(opened_urls(h));
        }
        opened
    };
    assert!(h.query_by_label_contains("Saving goes back to the file on Drive").is_some());
    assert!(h.query_by_label("Class slides (draft)").is_none(), "the Drive file's changes aren't a draft of their own");
    assert!(h.query_by_label("Monthly report (draft)").is_some(), "other drafts stay");
    assert_eq!(click(&mut h, "Pitch.pptx"), [("./?drive=1pitch".to_string(), true)]);
    let class = "Class.pptx (Unsaved changes in this browser)";
    h.get_by_label(class).click();
    h.run_steps(2);
    assert_eq!(click(&mut h, "Open with the unsaved changes"), [("./?draft=doc-2".to_string(), true)]);
    h.get_by_label(class).click();
    h.run_steps(2);
    assert_eq!(click(&mut h, "Open the Google Drive version"), [("./?drive=1class".to_string(), true)]);
    assert_eq!(asked.borrow().last(), Some(&(DraftAction::Discard, "doc-2".to_string())));
}

/// The red "Delete all drafts" asks twice: cancelling (or Escape) at either step keeps every
/// draft, and only the second yes asks the host to delete them all.
#[test]
fn delete_all_drafts_asks_twice() {
    use crate::{BrowserDraft, DraftAction};
    let one = vec![BrowserDraft { id: "doc-1".into(), name: "Monthly report".into(), saved: "29/10/2026, 14:32".into() }];
    let (mut h, asked) = web_start(Some(one), "en");
    let open = |h: &mut Harness<'_, SlideApp>| {
        h.get_by_label("Delete all drafts").click();
        h.run_steps(2);
        assert!(h.query_by_label("Delete all your drafts?").is_some(), "the first question");
    };
    open(&mut h);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(h.query_by_label("Delete all your drafts?").is_none());
    open(&mut h);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.query_by_label("Delete all your drafts?").is_none());
    open(&mut h);
    h.get_by_label("Yes, keep going").click();
    h.run_steps(2);
    assert!(h.query_by_label("Last chance!").is_some(), "the second, final question");
    assert!(asked.borrow().is_empty(), "the first yes deletes nothing");
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(h.query_by_label("Last chance!").is_none());
    assert!(asked.borrow().is_empty(), "cancelling at either step keeps the drafts");
    open(&mut h);
    h.get_by_label("Yes, keep going").click();
    h.run_steps(2);
    h.get_by_label("Delete them all").click();
    h.run_steps(2);
    assert_eq!(*asked.borrow(), [(DraftAction::DiscardAll, String::new())]);
    assert!(h.query_by_label("Last chance!").is_none(), "the dialog closes");
}
