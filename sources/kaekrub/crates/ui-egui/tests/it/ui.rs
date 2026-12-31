//! Headless UI tests (egui_kittest + AccessKit). They drive the real app shell without a window.

use crate::support;

use crate::support::AppHarness as _;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};
use pdfcraft_ui_egui::{PdfCraftApp, RightPanel};

/// A tiny PDF with two pages, two bookmarks and one sticky note.
const FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Annots [9 0 R] >> endobj
4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >> endobj
6 0 obj << /Type /Outlines /First 7 0 R /Last 8 0 R /Count 2 >> endobj
7 0 obj << /Title (Alpha section) /Parent 6 0 R /Next 8 0 R /Dest [3 0 R /Fit] >> endobj
8 0 obj << /Title (Beta section) /Parent 6 0 R /Prev 7 0 R /Dest [4 0 R /Fit] >> endobj
9 0 obj << /Type /Annot /Subtype /Text /Rect [10 370 30 390] /T (Tester) /Contents (Check the numbers) >> endobj
trailer << /Root 1 0 R >>
%%EOF";

fn harness(setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            setup(&mut app);
            app
        }
    });
    // Fonts install on frame 1 and apply on frame 2.
    h.run_steps(4);
    h
}

/// KaeKrub: the start page shows no ribbon and no Tools panel, as the drafts draw it (`01-start`); a document brings
/// both back.
#[test]
fn the_start_page_has_no_ribbon_or_tools_panel_until_a_document_opens() {
    use egui::accesskit::Role;
    let mut h = harness(|_| {});
    assert!(h.query_by_label("Find tools and commands…").is_none(), "no ribbon on the start page");
    assert!(h.query_by_role_and_label(Role::TabPanel, "All tools").is_none(), "no Tools panel on the start page");
    let ctx = h.ctx.clone();
    h.state_mut().open_bytes(&ctx, "tools.pdf", None, FIXTURE.to_vec()).unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Find tools and commands…").is_some(), "the ribbon shows with a document");
    assert!(h.query_by_role_and_label(Role::TabPanel, "All tools").is_some(), "and the Tools panel");
}

/// KaeKrub: the Tools panel's ▾ menu (`12-search`) moves the panel to the other side and closes it.
#[test]
fn the_tools_panel_menu_moves_and_closes_the_panel() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "tools.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    assert_eq!(side(&mut h, "tools_side"), "right");
    h.get_by_label("Panel menu").click();
    h.run_steps(3);
    h.get_by_label("Move the panel to the left").click();
    h.run_steps(4);
    assert_eq!(side(&mut h, "tools_side"), "left", "the menu moved Tools");
    assert!(h.state().left_open());
    h.get_by_label("Panel menu").click();
    h.run_steps(3);
    h.get_by_label("Close the panel").click();
    h.run_steps(4);
    assert!(!h.state().left_open(), "the menu closed Tools");
}

#[test]
fn home_shows_welcome_and_tools() {
    let h = harness(|_| {});
    // KaeKrub's start page: the greeting, the tool cards beside the All tools panel's tiles, and a way to open a file.
    h.get_by_label_contains("Open a PDF and start editing");
    assert!(h.query_all_by_label("Arrange pages").count() >= 2, "tool list + home card");
    assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Choose a file on this device").count() >= 1, "Open stays reachable");
}

/// KaeKrub: a start page card opens its tool, and a Create a new PDF chip runs its command: the labels drawn over
/// them do not take the click.
#[test]
fn start_page_cards_open_their_tools_and_chips_create_a_pdf() {
    let mut h = harness(|_| {});
    // The start page's card, left of the All tools panel's tile of the same name.
    let card = h
        .get_all_by_role_and_label(egui::accesskit::Role::Button, "Combine files")
        .map(|n| n.rect())
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the card");
    // On the card's title, where a selectable label would take the press.
    let at = card.left_top() + egui::vec2(60.0, 22.0);
    for step in [Harness::hover_at, Harness::drag_at, Harness::drop_at] {
        step(&h, at);
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::Tool("combine"), "the card opens Combine files");
    let chip = h.get_by_role_and_label(egui::accesskit::Role::Button, "Blank page").rect();
    let at = chip.center() + egui::vec2(10.0, 0.0);
    for step in [Harness::hover_at, Harness::drag_at, Harness::drop_at] {
        step(&h, at);
        h.run_steps(1);
    }
    h.run_steps(3);
    assert_eq!(h.state().views.len(), 1, "Blank page creates a document");
}

/// KaeKrub: a tool opened from All tools offers Back clear of the pane's Close, whatever the tool's name (in the header,
/// Back ran into Close under a long one).
#[test]
fn back_to_all_tools_stays_clear_of_close() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.set_option("mode", "all").unwrap();
    for tool in ["actions", "accessibility", "standards", "print_production"] {
        h.set_option("tool", tool).unwrap();
        h.run_steps(4);
        let back = h.get_by_role_and_label(egui::accesskit::Role::Button, "Back to all tools").rect();
        let close = h
            .query_all_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Panel menu"))
            .map(|n| n.rect())
            .max_by(|a, b| a.left().total_cmp(&b.left()))
            .expect("the pane's Panel menu (KaeKrub: the header's last button; it has no ×)");
        assert!(!back.intersects(close), "{tool}: Back {back:?} runs into Close {close:?}");
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Back to all tools").click();
        h.run_steps(3);
        assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::AllTools, "{tool}: Back returns to All tools");
    }
}

/// KaeKrub: the ribbon's pointer and hand buttons show which of the two is in hand, as the drafts draw it.
#[test]
fn the_ribbon_marks_the_tool_in_hand() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.run_steps(2);
    let picked = |h: &Harness<'static, PdfCraftApp>, label: &str| {
        let button = h
            .query_all_by_role_and_label(egui::accesskit::Role::Button, label)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap_or_else(|| panic!("the ribbon's {label} button"));
        button.accesskit_node().is_selected() == Some(true)
    };
    assert!(picked(&h, "Select") && !picked(&h, "Hand"), "the pointer is in hand at first");
    h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Hand").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    h.run_steps(3);
    assert!(picked(&h, "Hand") && !picked(&h, "Select"), "the hand is in hand after its button");
}

/// The File menu's or a floating window's button `label`.
fn file_button<'h>(h: &'h Harness<'static, PdfCraftApp>, label: &'h str) -> egui_kittest::Node<'h> {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label)
}

/// KaeKrub: File drops a menu. New holds the ways to create a PDF, a row runs its command, and the document's
/// information shows in a small window that a command, Escape or its ✕ closes; the ribbon stays all the while.
#[test]
fn file_drops_a_menu_and_the_documents_information_floats() {
    use egui::accesskit::Role;
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    file_button(&h, "File").click();
    h.run_steps(3);
    file_button(&h, "New").click();
    h.run_steps(4);
    file_button(&h, "Blank page").click();
    h.run_steps(3);
    assert_eq!(h.state().views.len(), 2, "Blank page creates a document");
    assert!(h.query_by_role_and_label(Role::Button, "Document information…").is_none(), "the menu closes");

    let shown = |h: &Harness<'static, PdfCraftApp>| h.query_by_label("Size").is_some();
    let open = |h: &mut Harness<'static, PdfCraftApp>| {
        file_button(h, "File").click();
        h.run_steps(3);
        file_button(h, "Document information…").click();
        h.run_steps(4);
    };
    open(&mut h);
    assert!(shown(&h), "the information shows");
    assert!(h.query_by_role_and_label(Role::Button, "Hand").is_some(), "over the document, the ribbon still there");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!shown(&h), "Escape closes it");
    open(&mut h);
    file_button(&h, "Close panel").click();
    h.run_steps(3);
    assert!(!shown(&h), "its ✕ closes it");
    open(&mut h);
    assert!(h.execute("view.zoom.in"));
    h.run_steps(3);
    assert!(!shown(&h), "a command takes its place");
}

/// KaeKrub: the settings float over the document: tiles, a category, back and forward, a search that Escape clears
/// before it closes them, and they stay while the document is worked on.
#[test]
fn the_settings_float_beside_the_document() {
    use crate::support::settings_shown;
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    let row = |h: &Harness<'static, PdfCraftApp>, label: &str| h.query_all_by_label_contains(label).next().is_some();
    file_button(&h, "File").click();
    h.run_steps(3);
    file_button(&h, "Settings…").click();
    h.run_steps(4);
    assert!(settings_shown(&h) && !row(&h, "Show at start"), "Settings opens on every category");
    file_button(&h, "General").click();
    h.run_steps(4);
    assert!(row(&h, "Show at start"), "a tile shows its settings");
    file_button(&h, "Back").click();
    h.run_steps(4);
    assert!(!row(&h, "Show at start"), "Back leads to the tiles");
    file_button(&h, "Forward").click();
    h.run_steps(4);
    assert!(row(&h, "Show at start"), "and Forward to the category");
    // The document takes commands beside them.
    let zoom = h.state().views[0].zoom();
    assert!(h.execute("view.zoom.in"));
    h.run_steps(3);
    assert!(h.state().views[0].zoom() > zoom && settings_shown(&h), "the settings stay while the document is worked on");
    h.get_by_label("Search settings").click();
    h.run_steps(2);
    h.get_by_label("Search settings").type_text("animation");
    h.run_steps(4);
    assert!(row(&h, "Animation effects") && !row(&h, "Show at start"), "a search finds a setting of any category");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(settings_shown(&h) && row(&h, "Show at start"), "Escape clears the search");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!settings_shown(&h), "then it closes the settings");
}

/// KaeKrub: a wheel turned over the settings scrolls them, not the page beneath.
#[test]
fn a_wheel_over_the_settings_leaves_the_page_alone() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
        app.set_option(&egui::Context::default(), "zoom", "300").unwrap();
        app.set_option(&egui::Context::default(), "preferences", "documents").unwrap();
    });
    h.run_steps(6);
    let top = |h: &Harness<'static, PdfCraftApp>| h.state().views[0].page_screen_rect(0).expect("on screen").top();
    let row = |h: &Harness<'static, PdfCraftApp>| crate::support::setting(h, "Show form field reminder").rect();
    let (page, at) = (top(&h), row(&h));
    h.hover_at(at.center());
    h.run_steps(2);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -60.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run_steps(30);
    assert!(row(&h).top() < at.top(), "the settings scroll");
    assert!((top(&h) - page).abs() < 1.0, "the page stays");
}

/// Starting the app makes its Home and navigation rail icons available to the renderer.
#[test]
fn app_start_registers_its_icons() {
    let _app = crate::control::new_app();
    for name in ["file-output", "code-xml", "message-square-text", "files", "text-cursor-input", "paperclip", "signature", "tag"] {
        assert!(craft::ui::primitives::has_icon(&craft::behavior::IconId::new(name)), "missing icon {name}");
    }
}

/// A side string of the control state's `side_panels` (`tools_side`, `rail_side`).
fn side(h: &mut Harness<'static, PdfCraftApp>, key: &str) -> String {
    pdfcraft_ui_egui::side_panels::state(h.state())[key].as_str().unwrap_or_default().to_owned()
}

#[test]
fn page_controls_full_screen_button_enters_full_screen() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.run_steps(3);
    let zoom_out = h.get_by_label("Zoom out").rect();
    let full_screen = h.get_by_label("Full screen mode");
    // In the status bar's row: after Zoom out.
    assert!(full_screen.rect().left() >= zoom_out.right(), "the full-screen button sits after Zoom out");
    // The pinned icon toggle omits the AccessKit property in its unpressed state.
    assert_eq!(full_screen.accesskit_node().toggled(), None);
    full_screen.click();
    h.run_steps(2);
    assert!(h.state().full_screen());
    // Full-screen reading shows the document body alone, so the rail is hidden while on.
    assert!(h.query_by_label("Full screen mode").is_none());
}

/// The side panel the workspace has open, as `ui.state` reports it (`side_panel`).
pub(crate) fn right(app: &PdfCraftApp) -> Option<RightPanel> {
    let state = pdfcraft_ui_egui::side_panels::state(app);
    let open = state["side_panel"].as_str()?;
    [
        RightPanel::Comments,
        RightPanel::Bookmarks,
        RightPanel::Pages,
        RightPanel::Fields,
        RightPanel::Layers,
        RightPanel::Attachments,
        RightPanel::Signatures,
        RightPanel::Accessibility,
        RightPanel::Tags,
        RightPanel::Search,
        RightPanel::Compare,
    ]
    .into_iter()
    .find(|panel| format!("{panel:?}") == open)
}

/// Runs the command `id` as the app's own command entry does, with the harness's context.
fn run_command(h: &mut Harness<'static, PdfCraftApp>, id: &str) {
    let ctx = h.ctx.clone();
    h.state_mut().run_command(&ctx, id);
}

/// The text of every notice card the main window shows, oldest first.
fn posted_notices(h: &Harness<'static, PdfCraftApp>) -> Vec<String> {
    use craft::ui::runtime::{env::WindowKey, toast};
    // A posted notice's text is the card's title; a message and lines may follow it.
    toast::cards(&h.ctx, &WindowKey::main())
        .into_iter()
        .map(|card| {
            let toast = &card.toast;
            let parts = toast.title.iter().chain(std::iter::once(&toast.message)).chain(&toast.lines);
            parts.map(|part| part.as_str()).filter(|text| !text.is_empty()).collect::<Vec<_>>().join("\n")
        })
        .collect()
}

/// Picks `option` in the open Preferences' drop-down named `row`, after opening `page` when given. A choice row is the
/// preferences pattern's drop-down, so its options show only while it is open: the last node of that name is the open
/// list's.
fn pick_preference(h: &mut Harness<'static, PdfCraftApp>, page: Option<&str>, row: &str, option: &str) {
    use egui::accesskit::Role;
    // KaeKrub: the settings show one category at a time, picked by its tile.
    if let Some(page) = page {
        h.get_by_role_and_label(Role::Button, page).click();
        h.run_steps(4);
    }
    if h.query_by_role_and_label(Role::RadioGroup, row).is_some() {
        h.get_by_role_and_label(Role::RadioGroup, row).scroll_to_me();
        h.run_steps(4);
        h.get_by_role_and_label(Role::RadioGroup, row).get_by_label(option).click();
        h.run_steps(2);
        return;
    }
    h.get_by_role_and_label(Role::ComboBox, row).scroll_to_me();
    h.run_steps(4);
    h.get_by_role_and_label(Role::ComboBox, row).click();
    h.run_steps(3);
    h.get_all_by_label(option).last().unwrap_or_else(|| panic!("the {option:?} option of {row:?} is on screen")).click();
    h.run_steps(2);
}

/// KaeKrub (SIDE.2, as KhianKrub): Show at start is kept, and applied only at launch: a wide window gets the
/// panels it names, a window under 900 points wide gets none.
#[test]
fn show_at_start_preference_persists_and_applies_at_launch() {
    let mut h = harness(|_| {});
    h.set_option("preferences", "general").unwrap();
    h.run_steps(3);
    pick_preference(&mut h, None, "Show at start", "No panels");
    crate::support::close_settings(&mut h);
    h.run_steps(3);
    assert!(h.state().dock.layout().contains(&pdfcraft_ui_egui::side_panels::PanelId::Tools), "the choice waits for the next start");
    let saved = h.state().settings_snapshot();
    let launch = |saved: pdfcraft_ui_egui::settings::PdfCraftSettings, width: f32| {
        let mut h = Harness::builder().with_size(egui::vec2(width, 800.0)).build_eframe(move |cc| {
            crate::support::install_runtime(&cc.egui_ctx);
            let mut app = crate::control::new_app();
            app.apply_settings(&saved);
            app.show_startup_panels();
            app
        });
        crate::support::settle(&mut h);
        let tools = h.state().dock.layout().contains(&pdfcraft_ui_egui::side_panels::PanelId::Tools);
        let navigation = pdfcraft_ui_egui::side_panels::state(h.state())["side_open"] == true;
        // A document opened after the start keeps the Tools pane as the setting left it.
        let ctx = h.ctx.clone();
        h.state_mut().open_bytes(&ctx, "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
        crate::support::settle(&mut h);
        assert_eq!(h.state().dock.layout().contains(&pdfcraft_ui_egui::side_panels::PanelId::Tools), tools);
        // Nor does one with bookmarks open the navigation panel.
        h.state_mut().open_bytes(&ctx, "outline.pdf", None, crate::bookmarks::deep_outline_pdf(2)).expect("the outline opens");
        crate::support::settle(&mut h);
        assert_eq!(pdfcraft_ui_egui::side_panels::state(h.state())["side_open"], navigation, "opening a file leaves the panel as it was");
        (tools, navigation)
    };
    assert_eq!(launch(saved.clone(), 1280.0), (false, false), "No panels starts with neither");
    let fresh = harness(|_| {}).state().settings_snapshot();
    // KaeKrub: the default shows Tools alone, also over settings saved while both panels were the default.
    assert_eq!(launch(fresh.clone(), 1280.0), (true, false), "the default starts with Tools and the rail");
    let mut earlier = fresh.clone();
    earlier.layout.startup_panels = Some("both".into());
    assert_eq!(launch(earlier, 1280.0), (true, false), "the earlier default is not taken for a choice");
    assert_eq!(launch(fresh, 700.0), (false, false), "a narrow window starts with no panels");
    let mut h = harness(|_| {});
    h.set_option("preferences", "general").unwrap();
    h.run_steps(3);
    pick_preference(&mut h, None, "Show at start", "Navigation and Tools");
    crate::support::close_settings(&mut h);
    h.run_steps(3);
    assert_eq!(launch(h.state().settings_snapshot(), 1280.0), (true, true), "both start, navigation with its panel");
}

/// Every piece of text painted on the last frame: its whole text, whether it was cut with "…",
/// and where it was drawn.
fn painted_text(h: &Harness<'static, PdfCraftApp>) -> Vec<(String, bool, egui::Rect)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.galley.elided, t.visual_bounding_rect())),
            _ => None,
        })
        .collect()
}

#[test]
fn home_removes_one_recent_file_or_clears_them_all() {
    // Tall enough that the Recent list is on screen without scrolling.
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1600.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            // KaeKrub's start page shows the recent files as thumbnails; this checks the list view's rows.
            app.recent_view = craft::ui::shell::RecentView::List;
            for name in ["first.pdf", "second.pdf", "third.pdf"] {
                app.recent.push(pdfcraft_ui_egui::RecentFile { name: name.into(), path: format!("/nowhere/{name}"), pages: 1, size: 0 });
            }
            app
        }
    });
    h.run_steps(4);
    assert!(h.query_by_label("Remove second.pdf from Recent").is_none(), "the remove button shows only over its row");
    h.get_by(|n| n.role() == egui::accesskit::Role::ListItem && n.label().is_some_and(|s| s.starts_with("second.pdf,"))).hover();
    h.run_steps(2);
    h.get_by_label("Remove second.pdf from Recent").click();
    h.run_steps(2);
    let names: Vec<String> = h.state().recent.iter().map(|r| r.name.clone()).collect();
    assert_eq!(names, ["first.pdf", "third.pdf"], "only that file left the list");
    h.get_by(|n| n.role() == egui::accesskit::Role::ListItem && n.label().is_some_and(|s| s.starts_with("first.pdf,"))).click_secondary();
    h.run_steps(2);
    h.get_by_label("Clear Recent Files").click();
    // The menu delivers its action after closing; the next frame draws the empty list.
    h.run_steps(3);
    assert!(h.state().recent.is_empty(), "Clear empties the list");
    h.get_by_label_contains("Files you open in PdfCraft appear here");
    assert!(h.query_by_label("Clear Recent Files").is_none(), "and goes away with nothing left to clear");
}

fn tools_dock(height: f32) -> Harness<'static, PdfCraftApp> {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "tools.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    h.set_size(egui::vec2(1400.0, height));
    h.run_steps(4);
    h
}

/// KaeKrub: the All tools tile labelled `label` in the Tools pane (the tiles replace production's list rows; the ribbon
/// may have a button of the same name above the pane).
fn tool_row<'a>(h: &'a Harness<'static, PdfCraftApp>, label: &'a str) -> egui_kittest::Node<'a> {
    let pane = h.get_by_role_and_label(egui::accesskit::Role::TabPanel, "All tools").rect();
    h.query_all_by(move |node| node.role() == egui::accesskit::Role::Button && node.label().as_deref() == Some(label))
        .find(|node| pane.left() <= node.rect().left())
        .unwrap_or_else(|| panic!("no All tools tile {label}"))
}

/// KaeKrub: the All tools tiles, in reading order, each label with its rect.
fn tool_tiles(h: &Harness<'static, PdfCraftApp>) -> Vec<(String, egui::Rect)> {
    use egui_kittest::kittest::NodeT as _;
    let header = h.get_by_label("Panel menu").rect();
    let pane = h.get_by_role_and_label(egui::accesskit::Role::TabPanel, "All tools").rect();
    let mut tiles: Vec<(String, egui::Rect)> = h
        .query_all_by_role(egui::accesskit::Role::Button)
        // Tiles fill half the pane's width (the status bar's buttons below it are narrow).
        .filter(|n| pane.x_range().contains(n.rect().center().x) && n.rect().top() >= header.bottom() && n.rect().width() > pane.width() / 3.0)
        // The headings that fold the sections are as wide as the pane.
        .filter(|n| n.accesskit_node().data().is_expanded().is_none())
        .filter_map(|n| n.accesskit_node().label().map(|l| (l.to_string(), n.rect())))
        .collect();
    tiles.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()).then(a.1.left().total_cmp(&b.1.left())));
    tiles
}

#[test]
fn tool_details_return_to_all_tools_by_keyboard_and_accessibility() {
    use pdfcraft_ui_egui::{LeftPanel, Mode};
    let mut h = tools_dock(900.0);
    for accessibility in [false, true] {
        tool_row(&h, "Stamp").click();
        h.run_steps(4);
        assert_eq!((h.state().mode, h.state().left), (Mode::AllTools, LeftPanel::Tool("stamp")));
        assert_eq!(h.query_all_by_label("Back to all tools").count(), 1);
        let back = h.get_by_label("Back to all tools");
        if accessibility {
            back.click_accesskit();
        } else {
            back.focus();
            h.run_steps(2);
            h.key_press(egui::Key::Enter);
        }
        h.run_steps(4);
        assert_eq!((h.state().mode, h.state().left), (Mode::AllTools, LeftPanel::AllTools));
        tool_row(&h, "Stamp");
    }
    // The workspace tabs already provide the route out of their own tool panels.
    for mode in ["edit", "convert", "sign"] {
        h.set_option("mode", mode).unwrap();
        h.run_steps(4);
        assert_eq!(h.query_all_by_label("Back to all tools").count(), 0, "{mode} workspace");
    }
}

fn tools_dock_rect(h: &Harness<'static, PdfCraftApp>) -> egui::Rect {
    let header = h.get_by_label("Panel menu").rect();
    let first = tool_tiles(h)[0].1;
    h.output()
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(shape) if shape.rect.contains_rect(first) && shape.rect.contains_rect(header) => Some(shape.rect),
            _ => None,
        })
        .min_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("the Tools dock surface around its header and first tile")
}

/// The framework paints scrollbar parts, so find the narrow, rounded vertical bar on the end of the dock.
fn tools_scrollbar(h: &Harness<'static, PdfCraftApp>, dock: egui::Rect) -> Option<egui::Rect> {
    let header = h.get_by_label("Panel menu").rect();
    h.output()
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(shape)
                if shape.corner_radius.ne > 0
                    && shape.rect.height() > shape.rect.width() * 5.0
                    && shape.rect.width() > 1.0
                    && shape.rect.left() >= header.right()
                    && shape.rect.top() >= header.bottom()
                    && dock.contains_rect(shape.rect) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .max_by(|a, b| a.width().total_cmp(&b.width()))
}

fn wheel_down_tools(h: &mut Harness<'static, PdfCraftApp>, over: egui::Pos2, distance: f32) {
    support::input::one_frame(
        h,
        [
            egui::Event::PointerMoved(over),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -distance),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
                source: egui::MouseWheelSource::Unknown,
            },
        ],
    );
    h.run_steps(3);
}

/// KaeKrub: in a short dock the wheel reaches the last tile, which clears the scrollbar, under a fixed header
/// (production's list with View more).
#[test]
fn short_tools_dock_wheel_reaches_the_last_tool() {
    let mut h = tools_dock(360.0);
    let dock = tools_dock_rect(&h);
    let header = h.get_by_label("Panel menu").rect();
    let over = tool_tiles(&h)[0].1.center();
    let last = |h: &Harness<'static, PdfCraftApp>| tool_tiles(h).last().expect("tiles").clone();
    let (name, before) = last(&h);
    assert!(before.top() >= dock.bottom(), "the last tile starts below the fold");
    wheel_down_tools(&mut h, over, dock.height() * 4.0);
    let (after_name, after) = last(&h);
    assert_eq!(after_name, name);
    assert!(dock.contains_rect(after), "the wheel reaches {name} in the short dock: {after:?} in {dock:?}");
    let bar = tools_scrollbar(&h, dock).expect("a scrollbar for the list's overflow");
    assert!(after.right() <= bar.left(), "the last tile clears the scrollbar");
    assert_eq!(h.get_by_label("Panel menu").rect(), header, "the dock header stays fixed");
}

/// KaeKrub: in a short dock, Tab brings the tile it focuses into view and Enter opens it (production moved through
/// list rows with the arrow keys).
#[test]
fn short_tools_dock_reveals_the_row_focused_by_the_keyboard() {
    let mut h = tools_dock(360.0);
    let dock = tools_dock_rect(&h);
    let target = "Redact";
    assert!(tool_row(&h, target).rect().top() >= dock.bottom(), "the target starts below the fold");
    let first = tool_tiles(&h)[0].0.clone();
    tool_row(&h, &first).focus();
    h.run_steps(2);
    for _ in 0..40 {
        if tool_row(&h, target).is_focused() {
            break;
        }
        h.key_press(egui::Key::Tab);
        h.run_steps(3);
    }
    assert!(tool_row(&h, target).is_focused(), "Tab moves focus to the target tile");
    assert!(dock.contains_rect(tool_row(&h, target).rect()), "keyboard focus brings the tile into view");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::Tool("redact"));
}

#[test]
fn tall_tools_dock_keeps_even_margins_without_a_scrollbar() {
    let h = tools_dock(1200.0);
    let dock = tools_dock_rect(&h);
    let tiles = tool_tiles(&h);
    let (first, second) = (tiles[0].1, tiles[1].1);
    assert!(second.left() > first.right(), "the first row holds two tiles");
    let left = first.left() - dock.left();
    let right = dock.right() - second.right();
    assert!((left - right).abs() <= 1.0, "a fitting list has even side margins: {left} and {right}");
    assert!(dock.contains_rect(tiles.last().expect("tiles").1), "every tile fits");
    assert!(tools_scrollbar(&h, dock).is_none(), "a fitting list has no scrollbar");
}

/// KaeKrub: every tool group of the catalog has a tile in All tools that opens it (production listed them after View
/// more).
#[test]
fn every_catalog_tool_has_a_tile_in_all_tools() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    // Every tile in view.
    h.set_size(egui::vec2(1400.0, 1200.0));
    h.run_steps(3);
    let mut opened = std::collections::BTreeSet::new();
    for (label, _) in tool_tiles(&h) {
        tool_row(&h, &label).click();
        h.run_steps(3);
        if let pdfcraft_ui_egui::LeftPanel::Tool(id) = h.state().left {
            opened.insert(id);
        }
        h.get_by_label("Back to all tools").click();
        h.run_steps(3);
        assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::AllTools, "{label} leads back to All tools");
    }
    for g in pdfcraft_engine::catalog::TOOL_GROUPS {
        assert!(opened.contains(g.id), "tool {} has no tile in All tools", g.label);
    }
}

#[test]
fn expanded_all_tools_lists_every_tool_by_category_and_searches() {
    // KaeKrub: with a document open, as the start page shows no Tools panel to expand.
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "tools.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    // KaeKrub: the panel menu holds Expand all tools (the header has no expand button, as KhianKrub's).
    h.get_by_label("Panel menu").click();
    h.run_steps(2);
    h.get_by_label("Expand all tools").click();
    h.run_steps(3);
    assert!(h.state().all_tools_full);
    for c in pdfcraft_engine::catalog::TOOL_CATEGORIES {
        h.get_by_label(c.label);
    }
    for g in pdfcraft_engine::catalog::TOOL_GROUPS {
        assert!(
            h.query_all_by(|n| n.role() == egui::accesskit::Role::ListItem
                && n.label().is_some_and(|label| label == g.label || label.starts_with(&format!("{},", g.label))))
                .count()
                >= 1,
            "tool {} missing from the expanded view",
            g.label
        );
    }
    // An item name finds its tool; the other categories drop out.
    h.state_mut().all_tools_query = "rotate".into();
    h.run_steps(3);
    assert_eq!(
        h.query_all_by(|n| n.role() == egui::accesskit::Role::ListItem
            && n.label().is_some_and(|label| label == "Organize pages" || label.starts_with("Organize pages,")))
            .count(),
        1,
        "only the expanded view's tile; the sidebar is gone"
    );
    assert!(h.query_by_label("Forms & Signatures").is_none());
    h.state_mut().all_tools_query = "no such tool".into();
    h.run_steps(3);
    h.get_by_label("No tools match your search.");
    // Choosing a tool goes back to the workspace with that tool's panel.
    h.state_mut().all_tools_query = "organize".into();
    h.run_steps(3);
    h.get_by_label("Organize pages").click();
    h.run_steps(3);
    assert!(!h.state().all_tools_full);
    assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::Tool("organize"));
    h.get_by_label("Back to all tools");
}

#[test]
fn collapse_and_escape_close_the_expanded_all_tools() {
    // KaeKrub: with a document open, as the start page shows no Tools panel to collapse to.
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "tools.pdf", None, FIXTURE.to_vec()).unwrap();
        app.set_option(&egui::Context::default(), "tools", "full").unwrap();
    });
    h.get_by_label("Collapse all tools").click();
    h.run_steps(3);
    assert!(!h.state().all_tools_full);
    // KaeKrub: the tiles are back (production's list showed View more).
    tool_row(&h, "Edit text");
    // KaeKrub: the panel menu holds Expand all tools (the header has no expand button, as KhianKrub's).
    h.get_by_label("Panel menu").click();
    h.run_steps(2);
    h.get_by_label("Expand all tools").click();
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().all_tools_full);
}

#[test]
fn escape_in_a_dialog_over_the_expanded_all_tools_leaves_the_view_open() {
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "tools", "full").unwrap());
    h.set_option("dialog", "about").unwrap();
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().all_tools_full, "Escape belonged to the dialog");
}

#[test]
fn escape_in_the_command_palette_over_the_expanded_all_tools_leaves_the_view_open() {
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "tools", "full").unwrap());
    h.state_mut().palette_open = true;
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().palette_open, "Escape closed the palette");
    assert!(h.state().all_tools_full, "and only the palette");
}

#[test]
fn another_workspace_from_the_mode_option_puts_the_expanded_all_tools_away() {
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "tools", "full").unwrap();
    app.set_option(&egui::Context::default(), "mode", "all").unwrap();
    assert!(app.all_tools_full, "All tools itself keeps the view");
    app.set_option(&egui::Context::default(), "mode", "read").unwrap();
    app.set_option(&egui::Context::default(), "mode", "all").unwrap();
    assert!(!app.all_tools_full, "coming back shows the sidebar, as the mode bar does");
}

#[test]
fn opening_a_document_puts_the_expanded_all_tools_away() {
    use pdfcraft_ui_egui::Mode;
    // All tools as the default workspace: no workspace change, but the document must show.
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "tools", "full").unwrap();
    app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
    assert!(!app.all_tools_full, "the document shows, not the catalogue over it");
    // Read as the default workspace: coming back to All tools later shows the sidebar.
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "default-mode", "read").unwrap();
    app.set_option(&egui::Context::default(), "tools", "full").unwrap();
    app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
    assert_eq!(app.mode, Mode::Read);
    assert!(!app.all_tools_full);
}

#[test]
fn choosing_a_tool_puts_the_expanded_all_tools_away() {
    use pdfcraft_ui_egui::LeftPanel;
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "tools", "full").unwrap());
    h.set_option("tool", "organize").unwrap();
    h.run_steps(3);
    assert!(!h.state().all_tools_full, "the tool's panel shows, not the catalogue");
    assert_eq!(h.state().left, LeftPanel::Tool("organize"));
}

#[test]
fn another_tab_coming_forward_puts_the_expanded_all_tools_away() {
    // Home, through the control option.
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.set_option("tools", "full").unwrap();
    h.run_steps(3);
    assert!(h.state().all_tools_full, "the document's own tab keeps it");
    h.set_option("home", "").unwrap();
    h.run_steps(3);
    assert!(!h.state().all_tools_full);
    h.get_by_label_contains("Open a PDF and start editing");
    // Another document's tab.
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "one.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
        app.open_bytes(&egui::Context::default(), "two.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
    });
    h.set_option("tools", "full").unwrap();
    h.run_steps(3);
    h.state_mut().active = Some(0);
    h.run_steps(3);
    assert!(!h.state().all_tools_full, "one.pdf shows, not the catalogue over it");
}

#[test]
fn going_home_with_no_document_puts_the_expanded_all_tools_away() {
    // Home is already the tab in front, so only the option itself can put the view away.
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "tools", "full").unwrap());
    h.set_option("home", "").unwrap();
    h.run_steps(3);
    assert!(!h.state().all_tools_full);
    h.get_by_label_contains("Open a PDF and start editing");
}

#[test]
fn expanding_all_tools_from_read_mode_restores_the_right_panel() {
    use pdfcraft_ui_egui::{Mode, RightPanel};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.set_option("panel", "bookmarks").unwrap();
    h.execute("view.read_mode");
    h.run_steps(3);
    assert_eq!((h.state().mode, right(h.state())), (Mode::Read, None), "Read mode hides the panel");
    h.set_option("tools", "full").unwrap();
    h.run_steps(3);
    assert!(h.state().all_tools_full);
    assert_eq!((h.state().mode, right(h.state())), (Mode::AllTools, Some(RightPanel::Bookmarks)));
}

#[test]
fn expanding_all_tools_from_edit_puts_edit_text_down() {
    use pdfcraft_ui_egui::{LeftPanel, Mode, QuickTool};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    support::click_ribbon_tab(&mut h, "2 Edit");
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::EditText);
    h.set_option("tools", "full").unwrap();
    h.run_steps(3);
    assert!(h.state().all_tools_full);
    assert_eq!((h.state().mode, h.state().quick_tool), (Mode::AllTools, QuickTool::Select));
    assert_eq!(h.state().left, LeftPanel::AllTools, "collapsing goes back to the All tools list");
}

#[test]
fn opening_a_pdf_shows_comments_and_bookmarks() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    // Documents with comments open on the Comments panel, like Acrobat.
    h.get_by_label_contains("Check the numbers");
    // KaeKrub: the navigation panel's Bookmark list tile (there is no rail of panel icons).
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Bookmark list").click();
    h.run_steps(3);
    h.get_by_label("Alpha section");
    h.get_by_label("Beta section");
}

/// KaeKrub: the navigation panel's four tabs stand side by side in one strip, one size.
#[test]
fn the_navigation_tabs_are_one_strip_of_four() {
    use egui::accesskit::Role;
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.set_option("panel", "pages").unwrap();
    h.run_steps(4);
    let [pages, bookmarks, files, results] =
        ["Pages", "Bookmark list", "Attached files", "Search results"].map(|name| h.get_by_role_and_label(Role::Button, name).rect());
    let strip = [pages, bookmarks, files, results];
    assert!(strip.windows(2).all(|two| (two[1].left() - two[0].right()).abs() < 0.5), "side by side: {strip:?}");
    for rect in strip {
        assert!(rect.top() == pages.top() && (rect.size() - pages.size()).length() < 0.5, "{rect:?} and {pages:?} are one size");
    }
}

/// #1590: side panes the user closed stay closed when PdfCraft restarts and opens another PDF,
/// even one with comments and bookmarks, which would otherwise open on the Comments panel.
#[test]
fn closed_side_panes_stay_closed_after_a_restart_and_opening_a_pdf() {
    use pdfcraft_ui_egui::RightPanel;
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(right(h.state()), Some(RightPanel::Comments));
    assert!(h.state().left_open());
    h.state_mut().choose_right_panel(None);
    h.set_option("left", "closed").unwrap();
    h.run_steps(3);
    let saved = h.state().settings_snapshot();
    let mut h = harness(move |app| {
        app.apply_settings(&saved);
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
    });
    assert_eq!(right(h.state()), None, "the closed right pane reopened");
    assert!(!h.state().left_open(), "the closed left pane reopened");
    assert!(h.query_by_label_contains("Check the numbers").is_none());
    // Within a session too: another document opens with them closed.
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "again.pdf", None, FIXTURE.to_vec()).unwrap();
    h.run_steps(3);
    assert_eq!(right(h.state()), None);
    assert!(!h.state().left_open());
}

/// #2884: a right panel the user closed stays closed when a PDF asks for its outline
/// (`/PageMode /UseOutlines`), within a session and after a restart.
#[test]
fn closed_right_panel_stays_closed_for_a_document_asking_for_its_outline() {
    use pdfcraft_ui_egui::RightPanel;
    let pdf = || String::from_utf8(FIXTURE.to_vec()).unwrap().replace("/Outlines 6 0 R", "/Outlines 6 0 R /PageMode /UseOutlines").into_bytes();
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(right(h.state()), Some(RightPanel::Comments));
    h.state_mut().choose_right_panel(None);
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "outline.pdf", None, pdf()).unwrap();
    h.run_steps(3);
    assert_eq!(right(h.state()), None, "the outline request reopened the closed right panel");
    let saved = h.state().settings_snapshot();
    let h = harness(move |app| {
        app.apply_settings(&saved);
        app.open_bytes(&egui::Context::default(), "outline.pdf", None, pdf()).expect("outline PDF opens");
    });
    assert_eq!(right(h.state()), None, "the closed right panel reopened after a restart");
}

/// KaeKrub (SIDE.1, as KhianKrub): navigation and Tools swap sides from the View tab and from Options, the choice
/// persists, and the title bar's end buttons toggle whichever panel is on their side.
#[test]
fn side_panels_swap_from_the_view_tab_and_options_and_persist() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!((side(&mut h, "rail_side"), side(&mut h, "tools_side")), ("left".into(), "right".into()));
    // The title bar's panel buttons, left to right.
    let bar_buttons = |h: &Harness<'static, PdfCraftApp>| {
        let mut buttons: Vec<(String, f32)> = ["Navigation panel", "Tools panel"]
            .into_iter()
            .flat_map(|label| {
                h.query_all_by_role_and_label(egui::accesskit::Role::Button, label)
                    .map(move |n| (label.to_owned(), n.rect().center().x))
                    .collect::<Vec<_>>()
            })
            .collect();
        buttons.sort_by(|a, b| a.1.total_cmp(&b.1));
        buttons.into_iter().map(|(label, _)| label).collect::<Vec<_>>()
    };
    assert_eq!(bar_buttons(&h).first().map(String::as_str), Some("Navigation panel"));
    assert_eq!(bar_buttons(&h).last().map(String::as_str), Some("Tools panel"));
    crate::support::click_ribbon_tab(&mut h, "8 View");
    h.get_by_label("Swap side panels").click();
    h.run_steps(3);
    assert_eq!((side(&mut h, "rail_side"), side(&mut h, "tools_side")), ("right".into(), "left".into()));
    assert_eq!(bar_buttons(&h).first().map(String::as_str), Some("Tools panel"), "the left button toggles the panel on the left");
    assert_eq!(bar_buttons(&h).last().map(String::as_str), Some("Navigation panel"));
    let saved = h.state().settings_snapshot();
    let mut h2 = harness(move |app| app.apply_settings(&saved));
    assert_eq!(side(&mut h2, "rail_side"), "right", "the swap came back after a restart");
    h2.set_option("preferences", "appearance").unwrap();
    h2.run_steps(3);
    pick_preference(&mut h2, None, "Side panels", "Navigation left, Tools right");
    crate::support::close_settings(&mut h2);
    h2.run_steps(3);
    assert_eq!((side(&mut h2, "rail_side"), side(&mut h2, "tools_side")), ("left".into(), "right".into()));
}

/// Swapping back and forth puts Tools opposite navigation each time, with a document open or none.
#[test]
fn side_panels_swap_back_and_forth_with_or_without_a_document() {
    for with_document in [false, true] {
        let mut h = harness(move |app| {
            if with_document {
                app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
            }
        });
        for swapped in [true, false, true, false] {
            pdfcraft_ui_egui::side_panels::command(h.state_mut(), false, &serde_json::json!({"swapped": swapped})).unwrap();
            h.run_steps(3);
            let (rail, tools) = (side(&mut h, "rail_side"), side(&mut h, "tools_side"));
            assert_ne!(rail, tools, "document {with_document}, swapped {swapped}: navigation {rail}, Tools {tools}");
            assert_eq!(rail, if swapped { "right" } else { "left" });
        }
    }
}

/// The settings apply Side panels at once, as the rest of its rows (a swap from the View tab first).
#[test]
fn the_side_panels_setting_applies_at_once() {
    use egui::accesskit::Role;
    // KaeKrub: with a document open, as the start page has no ribbon.
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "tools.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    crate::support::click_ribbon_tab(&mut h, "8 View");
    h.get_by_label("Swap side panels").click();
    h.run_steps(3);
    assert_eq!(side(&mut h, "tools_side"), "left");
    h.get_by_role_and_label(Role::Button, "File").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Settings…").click();
    h.run_steps(4);
    // KaeKrub: Side panels is a Display setting (KAE.76).
    pick_preference(&mut h, Some("Display"), "Side panels", "Navigation left, Tools right");
    h.run_steps(3);
    assert_eq!((side(&mut h, "rail_side"), side(&mut h, "tools_side")), ("left".into(), "right".into()), "applied in the settings");
    crate::support::close_settings(&mut h);
    assert_eq!((side(&mut h, "rail_side"), side(&mut h, "tools_side")), ("left".into(), "right".into()), "kept after they close");
}

#[test]
fn external_swap_survives_an_open_preferences_draft() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.set_option("dialog", "preferences").unwrap();
    h.run_steps(3);
    for swapped in [true, false] {
        pdfcraft_ui_egui::side_panels::command(h.state_mut(), false, &serde_json::json!({"swapped": swapped})).unwrap();
        h.run_steps(3);
        assert_eq!(side(&mut h, "rail_side"), if swapped { "right" } else { "left" }, "open Preferences must not undo the swap");
    }
    crate::support::close_settings(&mut h);
    h.run_steps(3);
    assert_eq!(side(&mut h, "rail_side"), "left", "closing keeps the last swap");
    assert!(
        pdfcraft_ui_egui::side_panels::command(h.state_mut(), false, &serde_json::json!({"rail_controls": "top"})).is_err(),
        "the view controls live in the status bar"
    );
}

/// Read mode hides the tools, not the navigation panes: the rail's Bookmarks button opens the
/// bookmarks when Read is the default workspace (#932), and the left tool pane stays hidden.
#[test]
fn read_mode_rail_buttons_open_their_panels() {
    use pdfcraft_ui_egui::{Mode, RightPanel};
    let mut h = harness(|app| {
        app.default_mode = Mode::Read;
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
    });
    assert_eq!(h.state().mode, Mode::Read);
    assert_eq!(right(h.state()), None, "Read mode opens with the panes closed");
    assert!(h.query_by_label("Alpha section").is_none());
    // KaeKrub: the title bar's navigation panel button opens the panel and its Bookmark list tile the bookmarks (there
    // is no rail of panel icons).
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Bookmark list").click();
    h.run_steps(3);
    assert_eq!(right(h.state()), Some(RightPanel::Bookmarks));
    h.get_by_label("Alpha section");
    h.get_by_label("Beta section");
    // The same title bar button closes them again.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(3);
    assert_eq!(right(h.state()), None);
    assert!(h.query_by_label("Alpha section").is_none());
    // A document that asks for its outline (/PageMode /UseOutlines) shows it in Read mode too,
    // unless the user closed the panel (#2884), so forget that closing here.
    h.state_mut().right_panel_closed = false;
    let pdf = String::from_utf8(FIXTURE.to_vec()).unwrap().replace("/Outlines 6 0 R", "/Outlines 6 0 R /PageMode /UseOutlines");
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "outline.pdf", None, pdf.into_bytes()).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::Read);
    h.get_by_label("Alpha section");
}

/// A document that asks to open in Full Screen mode (`/PageMode /FullScreen`) is asked about
/// first, as in Acrobat: "Not now" leaves the window as it is, "Full Screen" enters it.
#[test]
fn a_document_asking_for_full_screen_is_asked_about_first() {
    let deck = || String::from_utf8(FIXTURE.to_vec()).unwrap().replace("/Outlines 6 0 R", "/Outlines 6 0 R /PageMode /FullScreen").into_bytes();
    let mut h = harness(move |app| app.open_bytes(&egui::Context::default(), "deck.pdf", None, deck()).expect("opens"));
    h.run_steps(3);
    assert!(!h.state().full_screen(), "nothing happens before the answer");
    // The dialog and its title share the label: the dialog is the one node of its role.
    h.get_by_role_and_label(egui::accesskit::Role::Dialog, "Open in Full Screen mode?");
    h.get_by_label("Not now").click();
    h.run_steps(3);
    assert!(!h.state().full_screen());
    assert!(h.query_by_label("Open in Full Screen mode?").is_none(), "the prompt is gone");
    // Asked again for the next such document; Full Screen enters it.
    let again = String::from_utf8(FIXTURE.to_vec()).unwrap().replace("/Outlines 6 0 R", "/Outlines 6 0 R /PageMode /FullScreen").into_bytes();
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "deck2.pdf", None, again).expect("opens");
    h.run_steps(3);
    h.get_by_label("Full Screen").click();
    h.run_steps(3);
    assert!(h.state().full_screen(), "Full Screen enters it");
    assert!(h.query_by_label("Open in Full Screen mode?").is_none());
    // A plain document asks nothing.
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "plain.pdf", None, FIXTURE.to_vec()).expect("opens");
    h.run_steps(3);
    assert!(h.query_by_label("Open in Full Screen mode?").is_none() && !h.state().full_screen());
}

/// Switching to Read mode closes the open pane, and switching back reopens it.
#[test]
fn read_mode_closes_the_panes_and_leaving_it_brings_them_back() {
    use pdfcraft_ui_egui::{Mode, RightPanel};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(right(h.state()), Some(RightPanel::Comments));
    run_command(&mut h, "view.read_mode");
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::Read);
    assert_eq!(right(h.state()), None);
    assert!(h.query_by_label_contains("Check the numbers").is_none(), "the Comments panel is hidden");
    run_command(&mut h, "view.read_mode");
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::AllTools);
    assert_eq!(right(h.state()), Some(RightPanel::Comments));
    // A pane opened in Read mode stays open on the way out.
    run_command(&mut h, "view.read_mode");
    h.run_steps(2);
    // KaeKrub: the title bar's navigation panel button, then the panel's Pages tile (there is no rail).
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Pages").click();
    h.run_steps(2);
    // KaeKrub: the ribbon's Read mode button leaves it (production's All tools tab did).
    support::ribbon_read_mode(&mut h);
    assert_eq!(right(h.state()), Some(RightPanel::Pages));
}

/// All tools ▸ Edit a PDF turns on Edit text & images at once, as the Edit tab does, so the page
/// is editable without clicking Edit again. Another tool from there puts editing down.
#[test]
fn edit_a_pdf_from_all_tools_turns_on_editing() {
    use pdfcraft_ui_egui::{Mode, QuickTool};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(h.state().mode, Mode::AllTools);
    assert_eq!(h.state().quick_tool, QuickTool::Select);
    // KaeKrub: All tools names it Edit text.
    h.get_by_label("Edit text").click();
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::AllTools, "the workspace stays All tools, with its way back");
    assert_eq!(h.state().quick_tool, QuickTool::EditText, "Edit text & images is on at once");
    h.set_option("tool", "organize").unwrap();
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::Select, "another tool puts editing down");
    // In the Edit workspace, another tool from its panel leaves editing on, as before.
    h.set_option("mode", "edit").unwrap();
    h.set_option("tool", "edit").unwrap();
    h.run_steps(2);
    assert_eq!(h.state().quick_tool, QuickTool::EditText);
    h.set_option("tool", "organize").unwrap();
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::EditText);
    // Read mode hides the quick toolbar and keeps the tools down, so the control channel's
    // `tool edit` there leaves editing off (review on #4605).
    run_command(&mut h, "view.read_mode");
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::Read);
    h.set_option("tool", "edit").unwrap();
    h.run_steps(2);
    assert_eq!(h.state().quick_tool, QuickTool::Select, "no editing tool in Read mode");
}

/// Opening a document with Read as the default mode puts down the tool in use, as entering Read
/// mode from the mode bar does: the hidden toolbar would leave no way to see or change it.
#[test]
fn opening_into_read_mode_puts_the_tool_down() {
    use pdfcraft_ui_egui::{Mode, QuickTool};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(h.state().mode, Mode::AllTools);
    h.set_option("quick", "hand").unwrap();
    h.set_option("default-mode", "read").unwrap();
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "again.pdf", None, FIXTURE.to_vec()).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::Read, "the new document opens in the default mode");
    assert_eq!(h.state().quick_tool, QuickTool::Select, "no tool stays active behind the hidden toolbar");
}

/// A pane closed in Read mode stays closed on the way out: leaving Read mode doesn't bring back the
/// pane saved on the way in, and closing Comments keeps its close preference.
#[test]
fn a_pane_closed_in_read_mode_stays_closed_when_leaving_it() {
    use pdfcraft_ui_egui::{Mode, RightPanel};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(right(h.state()), Some(RightPanel::Comments));
    run_command(&mut h, "view.read_mode");
    h.run_steps(3);
    assert_eq!(right(h.state()), None);
    // Open Comments with the title bar's navigation panel button (KaeKrub: there is no rail; it reopens the last
    // panel), then close it again.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(3);
    assert_eq!(right(h.state()), Some(RightPanel::Comments));
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(3);
    assert_eq!(right(h.state()), None);
    assert!(h.state().comments_panel_closed);
    // Leave Read mode through the ribbon (KaeKrub's View tab ▸ Read mode, in place of the All tools tab).
    support::ribbon_read_mode(&mut h);
    assert_eq!(h.state().mode, Mode::AllTools);
    assert_eq!(right(h.state()), None, "the pane closed in Read mode stays closed");
    assert!(h.state().comments_panel_closed);
    // The same through the Read mode command.
    h.state_mut().choose_right_panel(Some(RightPanel::Comments));
    run_command(&mut h, "view.read_mode");
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::Read);
    h.state_mut().choose_right_panel(Some(RightPanel::Comments));
    h.state_mut().choose_right_panel(None);
    run_command(&mut h, "view.read_mode");
    h.run_steps(3);
    assert_ne!(h.state().mode, Mode::Read);
    assert_eq!(right(h.state()), None);
    assert!(h.state().comments_panel_closed);
}

#[test]
fn a_link_prompt_above_a_save_prompt_owns_its_keys() {
    for key in [egui::Key::Escape, egui::Key::Enter] {
        let mut h = harness(|app| {
            app.open_bytes(&egui::Context::default(), "first.pdf", None, FIXTURE.to_vec()).unwrap();
            app.apply_edit(&egui::Context::default(), pdfcraft_engine::Edit::RotatePages { pages: vec![0], degrees: 90 });
        });
        h.run_steps(3);
        // The save prompt is the close dialog closing the tab opens.
        assert!(h.execute("file.close"));
        h.run_steps(3);
        h.state_mut().pending_link =
            Some(pdfcraft_ui_egui::PendingLink { url: "https://example.org".to_owned(), origin: pdfcraft_ui_egui::LinkOrigin::Link });
        h.run_steps(3);
        h.key_press(key);
        h.run_steps(3);
        // Escape and Enter both answer Cancel on the link prompt.
        assert!(h.state().pending_link.is_none(), "{key:?} answered the link prompt");
        h.get_by_label("Cancel");
        assert_eq!(h.state().views.len(), 1, "the edited document remains open");
        let opened = h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(_)));
        assert!(!opened, "nothing opens");
    }
}

#[test]
fn garbage_input_is_rejected_without_panicking() {
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "language", "en").unwrap();
    assert!(app.open_bytes(&egui::Context::default(), "junk.pdf", None, b"this is not a pdf".to_vec()).is_err());
    assert!(app.open_bytes(&egui::Context::default(), "empty.pdf", None, Vec::new()).is_err());
    let mut truncated = FIXTURE.to_vec();
    truncated.truncate(FIXTURE.len() / 3);
    // A truncated file either repairs or fails cleanly; it must not panic.
    let _ = app.open_bytes(&egui::Context::default(), "truncated.pdf", None, truncated);
}

#[test]
fn theme_and_view_options_apply() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens");
        app.set_option(&egui::Context::default(), "theme", "dark").unwrap();
        app.set_option(&egui::Context::default(), "panel", "pages").unwrap();
        app.set_option(&egui::Context::default(), "page", "2").unwrap();
    });
    h.run_steps(3);
    h.get_by_label("Page 2");
    assert!(h.set_option("panel", "nope").is_err());
}

/// Two pages of real text.
const TEXT_FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 5 0 R /Resources << /Font << /F1 7 0 R >> >> >> endobj
4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 6 0 R /Resources << /Font << /F1 7 0 R >> >> >> endobj
5 0 obj << /Length 55 >> stream
BT /F1 14 Tf 20 150 Td (The quick brown fox) Tj ET
endstream endobj
6 0 obj << /Length 58 >> stream
BT /F1 14 Tf 20 150 Td (A second brown animal) Tj ET
endstream endobj
7 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj
trailer << /Root 1 0 R >>
%%EOF";

#[test]
fn find_counts_matches_across_pages() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "text.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
        app.set_option(&egui::Context::default(), "find", "brown").unwrap();
    });
    crate::support::settle(&mut h);
    h.get_by_label_contains("of 2");
    let v = &h.state().views[0];
    let f = v.find.as_ref().expect("find open");
    assert_eq!(f.matches.matches().iter().map(|m| m.page).collect::<Vec<_>>(), vec![0, 1]);
}

/// KaeKrub: the navigation panel's Search in document field finds the words through the document and shows the
/// Search results panel, as KhianKrub's Navigation pane does.
#[test]
fn navigation_search_field_finds_in_the_document() {
    use pdfcraft_ui_egui::RightPanel;
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "text.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
        app.set_option(&egui::Context::default(), "panel", "pages").unwrap();
    });
    crate::support::settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search in document").click();
    h.run_steps(2);
    h.event(egui::Event::Text("brown".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    crate::support::settle(&mut h);
    let f = h.state().views[0].find.as_ref().expect("the field opens Find");
    assert_eq!(f.matches.matches().iter().map(|m| m.page).collect::<Vec<_>>(), vec![0, 1]);
    assert_eq!(right(h.state()), Some(RightPanel::Search), "the results panel shows");
}

/// KaeKrub: with no rail of panel icons, the title bar's navigation panel button never reopens a tool panel such as
/// Tags: it goes back to a panel with the navigation tiles, so the pages and bookmarks stay reachable.
#[test]
fn navigation_panel_button_reopens_a_panel_with_the_tiles() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.state_mut().choose_right_panel(Some(pdfcraft_ui_egui::RightPanel::Tags));
    h.run_steps(3);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Bookmark list").is_none(), "Tags keeps its height");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(3);
    assert_eq!(right(h.state()), None);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Navigation panel").click();
    h.run_steps(3);
    assert_ne!(right(h.state()), Some(pdfcraft_ui_egui::RightPanel::Tags));
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Bookmark list").click();
    h.run_steps(3);
    h.get_by_label("Alpha section");
}

#[test]
fn find_reports_no_matches() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "text.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
        app.set_option(&egui::Context::default(), "find", "zebra").unwrap();
    });
    crate::support::settle(&mut h);
    h.get_by_label("No matches");
}

#[test]
fn drag_selects_text_and_copy_returns_it() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "text.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
        app.set_option(&egui::Context::default(), "left", "closed").unwrap();
    });
    crate::support::settle(&mut h);
    // "The quick brown fox": glyph 4 = 'q', glyph 14 = 'n' of "brown".
    let (a, b) = {
        let v = &h.state().views[0];
        (v.glyph_screen_pos(0, 4).expect("text layer loaded"), v.glyph_screen_pos(0, 14).expect("glyph"))
    };
    h.hover_at(a);
    h.run_steps(1);
    h.drag_at(a);
    h.run_steps(1);
    h.hover_at(a + (b - a) * 0.5);
    h.run_steps(1);
    h.hover_at(b);
    h.run_steps(2);
    h.drop_at(b);
    h.run_steps(2);
    assert_eq!(h.state().views[0].selected_text().as_deref(), Some("quick brown"));
}

#[test]
fn persistence_round_trips_and_tolerates_garbage() {
    let mut a = crate::control::new_app();
    a.set_option(&egui::Context::default(), "language", "en").unwrap();
    a.set_option(&egui::Context::default(), "theme", "dark").unwrap();
    let mut b = crate::control::new_app();
    b.set_option(&egui::Context::default(), "language", "en").unwrap();
    b.apply_settings(&a.settings_snapshot());
    assert_eq!(b.theme_preference, craft::theme::ModeChoice::Dark);
    b.apply_settings(&pdfcraft_ui_egui::settings::import_json("{not json").0);
    b.apply_settings(&pdfcraft_ui_egui::settings::import_json("{\"recent\": 5, \"theme\": \"Purple\"}").0);
    assert_eq!(b.theme_preference, craft::theme::ModeChoice::Dark);
}

/// A tool's saved "no fill" (`"fill": null`) clears a fill it had as its default; a missing or
/// malformed fill keeps it (#340).
#[test]
fn a_saved_no_fill_clears_a_comment_tool_default_fill() {
    use pdfcraft_ui_egui::comments::CommentTool;
    let restore = |app: &mut PdfCraftApp, json: &str| app.apply_settings(&pdfcraft_ui_egui::settings::import_json(json).0);
    let filled = |a: &mut PdfCraftApp| {
        let mut s = a.comment_prefs.style(CommentTool::Rectangle);
        s.fill = Some([0.2, 0.4, 0.6]);
        a.comment_prefs.set_style(CommentTool::Rectangle, s);
    };
    let mut a = crate::control::new_app();
    filled(&mut a);
    restore(&mut a, r#"{"comment_styles":[{"tool":"comment.square","fill":null}]}"#);
    assert_eq!(a.comment_prefs.style(CommentTool::Rectangle).fill, None, "null clears the fill");
    let mut b = crate::control::new_app();
    filled(&mut b);
    restore(&mut b, r#"{"comment_styles":[{"tool":"comment.square","color":[0,0,1]},{"tool":"comment.square","fill":"red"}]}"#);
    assert_eq!(b.comment_prefs.style(CommentTool::Rectangle).fill, Some([0.2, 0.4, 0.6]), "missing or malformed keeps it");
    // A round trip keeps a cleared fill cleared.
    let mut c = crate::control::new_app();
    c.apply_settings(&a.settings_snapshot());
    assert_eq!(c.comment_prefs.style(CommentTool::Rectangle).fill, None);
}

/// A tool's saved "Same as text" border colour (`"border_color": null`) clears an own border
/// colour it had; a missing or malformed one keeps it.
#[test]
fn a_saved_same_as_text_clears_a_comment_tool_border_colour() {
    use pdfcraft_ui_egui::comments::CommentTool;
    let red = Some([0.89, 0.13, 0.13]);
    let mut a = crate::control::new_app();
    let restore = |app: &mut PdfCraftApp, json: &str| app.apply_settings(&pdfcraft_ui_egui::settings::import_json(json).0);
    a.comment_prefs.set_border_color(CommentTool::TextBox, red);
    restore(&mut a, r#"{"comment_styles":[{"tool":"comment.freetext","border_color":"red"}]}"#);
    assert_eq!(a.comment_prefs.style(CommentTool::TextBox).border_color, red, "malformed keeps it");
    restore(&mut a, r#"{"comment_styles":[{"tool":"comment.freetext","border_color":null}]}"#);
    assert_eq!(a.comment_prefs.style(CommentTool::TextBox).border_color, None, "null clears it");
    let mut b = crate::control::new_app();
    b.comment_prefs.set_border_color(CommentTool::TextBox, red);
    b.apply_settings(&a.settings_snapshot());
    assert_eq!(b.comment_prefs.style(CommentTool::TextBox).border_color, None, "a round trip keeps it cleared");
}

/// Persisted per-tool comment styles go through their clamping setters: hostile or malformed
/// values are clamped or ignored, never trusted (#340).
#[test]
fn comment_style_settings_clamp_and_refuse_hostile_values() {
    use pdfcraft_ui_egui::comments::CommentTool;
    let mut a = crate::control::new_app();
    a.apply_settings(
        &pdfcraft_ui_egui::settings::import_json(
            r#"{"comment_styles":[
            {"tool":"comment.highlight","color":[2,-1,0.5],"opacity":99,"width":-4},
            {"tool":"comment.note","color":"yellow","opacity":"none"},
            {"tool":"comment.note","color":[0.1,null,0.3]},
            {"tool":"bogus.command","color":[0,0,0]}
        ]}"#,
        )
        .0,
    );
    // Out-of-range numbers are clamped into range.
    let st = a.comment_prefs.style(CommentTool::Highlight);
    assert_eq!((st.color, st.opacity, st.width), ([1.0, 0.0, 0.5], 1.0, 0.5));
    // A malformed colour is refused whole: the tool keeps its default.
    let note = a.comment_prefs.style(CommentTool::Note);
    assert_eq!(note.color, [1.0, 0.82, 0.0], "the default colour stays");
}

/// A tool's fill's and text's own opacities survive a restart, clamped; a tool without a fill or
/// text keeps none, and the quick bar's Opacity (the whole comment's) clears them.
#[test]
fn part_opacity_defaults_persist_and_clamp() {
    use pdfcraft_ui_egui::comments::CommentTool;
    let mut a = crate::control::new_app();
    a.comment_prefs.set_part_opacity(CommentTool::Rectangle, Some(0.3), None);
    a.comment_prefs.set_part_opacity(CommentTool::TextBox, Some(0.2), Some(1.0));
    a.comment_prefs.set_part_opacity(CommentTool::Line, Some(0.5), Some(0.5));
    let mut b = crate::control::new_app();
    b.apply_settings(&a.settings_snapshot());
    let parts = |app: &PdfCraftApp, tool| {
        let s = app.comment_prefs.style(tool);
        (s.fill_opacity, s.text_opacity)
    };
    assert_eq!(parts(&b, CommentTool::Rectangle), (Some(0.3), None));
    assert_eq!(parts(&b, CommentTool::TextBox), (Some(0.2), Some(1.0)));
    assert_eq!(parts(&b, CommentTool::Line), (None, None), "a line has no fill or text of its own");
    b.apply_settings(
        &pdfcraft_ui_egui::settings::import_json(r#"{"comment_styles":[{"tool":"comment.freetext","fill_opacity":7,"text_opacity":-1}]}"#).0,
    );
    assert_eq!(parts(&b, CommentTool::TextBox), (Some(1.0), Some(0.1)), "clamped; the text stays visible");
}

#[test]
fn trackpad_pinch_zooms_the_pdf_under_the_pointer() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "text.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
        app.set_option(&egui::Context::default(), "left", "closed").unwrap();
        app.set_option(&egui::Context::default(), "panel", "none").unwrap();
    });
    crate::support::settle(&mut h);
    let before = h.state().views[0].glyph_screen_pos(0, 4).expect("glyph on screen");
    let zoom = h.state().views[0].zoom();
    h.hover_at(before);
    h.run_steps(1);
    h.event(egui::Event::Zoom(1.5));
    h.run_steps(4);
    let enlarged = &h.state().views[0];
    assert!((enlarged.zoom() - zoom * 1.5).abs() < 0.01);
    let after = enlarged.glyph_screen_pos(0, 4).expect("glyph still on screen");
    assert!((after - before).length() < 2.0, "moved from {before:?} to {after:?}");

    h.event(egui::Event::Zoom(0.5));
    h.run_steps(4);
    assert!((h.state().views[0].zoom() - zoom * 0.75).abs() < 0.01);
}

#[test]
fn selection_works_in_every_view_rotation() {
    for deg in ["90", "180", "270"] {
        let mut h = harness(move |app| {
            app.open_bytes(&egui::Context::default(), "text.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
            app.set_option(&egui::Context::default(), "left", "closed").unwrap();
            app.set_option(&egui::Context::default(), "rotate", deg).unwrap();
            // Keep the whole rotated page on screen.
            app.set_option(&egui::Context::default(), "zoom", "60").unwrap();
        });
        crate::support::settle(&mut h);
        let (a, b) = {
            let v = &h.state().views[0];
            (v.glyph_screen_pos(0, 4).expect("glyph"), v.glyph_screen_pos(0, 14).expect("glyph"))
        };
        h.hover_at(a);
        h.run_steps(1);
        h.drag_at(a);
        h.run_steps(1);
        h.hover_at(a + (b - a) * 0.5);
        h.run_steps(1);
        h.hover_at(b);
        h.run_steps(2);
        h.drop_at(b);
        h.run_steps(2);
        assert_eq!(h.state().views[0].selected_text().as_deref(), Some("quick brown"), "rotation {deg}");
    }
}

/// A file dropped on the window, as the windowing layer hands it over.
#[derive(Debug)]
struct Dropped {
    path: std::path::PathBuf,
    bytes: Vec<u8>,
}

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.path
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.bytes.clone())
    }
}

#[test]
fn dropping_a_pdf_on_the_window_opens_it() {
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app
        }
    });
    h.run_steps(3);
    assert!(h.state().views.is_empty());
    let file: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: "dropped.pdf".into(), bytes: FIXTURE.to_vec() });
    support::input::drop_files(&mut h, [file]);
    support::wait_until(&mut h, "dropped document", |app| app.views.len() == 1 && app.password_prompt.is_none());
    assert_eq!(h.state().views.len(), 1, "the dropped PDF opens in a tab");
    support::document_tab(&mut h, "dropped.pdf");
    let (_, id) = h.state().active_ids().unwrap();
    let doc = h.state().session.get(id).unwrap();
    assert_eq!(doc.name, "dropped.pdf");
    assert_eq!(doc.bytes.as_slice(), FIXTURE);
}

#[test]
fn dropping_an_open_pdf_again_focuses_its_tab() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-drop-dedup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("dropped.pdf");
    std::fs::write(&path, FIXTURE).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app
        }
    });
    h.run_steps(3);
    let file: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: path.clone(), bytes: FIXTURE.to_vec() });
    support::input::drop_files(&mut h, [file.clone()]);
    // The drop opens through the background worker on a live window; wait for the tab.
    support::wait_until(&mut h, "dropped document", |app| app.views.len() == 1);
    assert_eq!(h.state().views.len(), 1, "the dropped PDF opens in a tab");
    support::input::drop_files(&mut h, [file]);
    h.run_steps(3);
    assert_eq!(h.state().views.len(), 1, "dropping it again adds no tab");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_dropped_on_the_page_grid_is_read_from_disk_and_inserted() {
    // The positional drop waits for a pointer; a drop outside the grid appends the file from disk.
    let dir = std::env::temp_dir().join(format!("pdfcraft-grid-drop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("dropped.pdf");
    let setup = crate::control::new_app();
    let pdf = setup.session.create_from_text("dropped", "from disk").unwrap();
    std::fs::write(&path, pdf.as_slice()).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            let grid = app.session.create_from_text("grid", "one page").unwrap();
            app.open_bytes(&egui::Context::default(), "grid.pdf", None, grid.to_vec()).unwrap();
            app.views[0].organize = true;
            app
        }
    });
    h.run_steps(3);
    let pages = |h: &egui_kittest::Harness<'_, PdfCraftApp>| {
        let app = h.state();
        app.session.get(app.views[0].id).unwrap().info.pages.len()
    };
    assert_eq!(pages(&h), 1);
    let file: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: path.clone(), bytes: Vec::new() });
    support::input::drop_files(&mut h, [file]);
    assert_eq!(pages(&h), 1, "the drop waits for the pointer");
    h.hover_at(egui::pos2(10.0, 400.0));
    for _ in 0..300 {
        h.run_steps(1);
        if pages(&h) == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(pages(&h), 2, "the dropped file's page is inserted at the end of the grid");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pdfs_dropped_on_the_combine_tab_join_its_list() {
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app
        }
    });
    h.run_steps(3);
    h.set_option("combine-view", "list").unwrap();
    h.execute("page.combine");
    h.run_steps(2);
    // An absolute path is read from disk, with its modified time.
    let path = std::env::temp_dir().join(format!("pdfcraft-combine-drop-{}.pdf", std::process::id()));
    std::fs::write(&path, FIXTURE).unwrap();
    let on_disk: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: path.clone(), bytes: Vec::new() });
    let in_memory: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: "second.pdf".into(), bytes: FIXTURE.to_vec() });
    support::input::drop_files(&mut h, [on_disk, in_memory]);
    h.run_steps(3);
    std::fs::remove_file(&path).ok();
    let app = h.state();
    assert!(app.views.is_empty(), "nothing opens");
    assert_eq!(app.combine_draft.len(), 2);
    assert!(app.combine_draft[0].modified.is_some() && app.combine_draft[1].modified.is_none());
}

#[test]
fn a_folder_dropped_on_the_combine_tab_adds_its_pdfs() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-combine-drop-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("inner")).unwrap();
    std::fs::write(dir.join("one.pdf"), FIXTURE).unwrap();
    std::fs::write(dir.join("inner").join("two.pdf"), FIXTURE).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app
        }
    });
    h.run_steps(3);
    h.execute("page.combine");
    h.run_steps(2);
    let folder: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: dir.clone(), bytes: Vec::new() });
    support::input::drop_files(&mut h, [folder]);
    h.run_steps(3);
    let _ = std::fs::remove_dir_all(&dir);
    let names: Vec<_> = h.state().combine_draft.iter().map(|f| f.name.clone()).collect();
    assert_eq!(names, ["two.pdf", "one.pdf"], "subfolders included, in path order");
}

/// The Combine files tab, showing, with one file in its list already.
fn combine_tab_with_one_file() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app
        }
    });
    h.run_steps(3);
    h.set_option("combine-view", "list").unwrap();
    h.execute("page.combine");
    let ctx_h = h.ctx.clone();
    h.state_mut().use_files(&ctx_h, pdfcraft_ui_egui::FilePurpose::Combine, vec![("first.pdf".into(), FIXTURE.to_vec())]);
    h.run_steps(2);
    h
}

fn combine_names(h: &Harness<'_, PdfCraftApp>) -> Vec<String> {
    h.state().combine_draft.iter().map(|f| f.name.clone()).collect()
}

#[test]
fn files_dropped_on_the_combine_tab_join_the_end_of_its_list_in_the_order_dropped() {
    let mut h = combine_tab_with_one_file();
    let dir = std::env::temp_dir().join(format!("pdfcraft-combine-drop-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Files on disk come with their path (and no bytes); browsers hand over only a name and bytes.
    let on_disk = |name: &str| -> egui::DroppedFileHandle {
        std::fs::write(dir.join(name), FIXTURE).unwrap();
        std::sync::Arc::new(Dropped { path: dir.join(name), bytes: Vec::new() })
    };
    let in_memory =
        |name: &str, bytes: &[u8]| -> egui::DroppedFileHandle { std::sync::Arc::new(Dropped { path: name.into(), bytes: bytes.to_vec() }) };
    let dropped = [on_disk("c.pdf"), in_memory("a.pdf", FIXTURE), in_memory("notes.txt", b"Some notes"), on_disk("b.pdf")];
    support::input::drop_files(&mut h, dropped);
    h.run_steps(3);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(h.state().views.is_empty(), "nothing opens");
    assert_eq!(combine_names(&h), ["first.pdf", "c.pdf", "a.pdf", "notes.txt", "b.pdf"]);
    let draft = &h.state().combine_draft;
    assert!(draft.iter().all(|f| f.problem.is_none()), "every file can be combined");
    assert!(draft[3].pages == 1, "the text file became a page");
    assert!(draft[1].modified.is_some() && draft[2].modified.is_none());
    // One drop, one step to undo.
    h.execute("edit.undo");
    h.run_steps(2);
    assert_eq!(combine_names(&h), ["first.pdf"]);
}

#[test]
fn a_file_combine_does_not_take_is_left_out_of_a_drop_and_named() {
    let mut h = combine_tab_with_one_file();
    let path = std::env::temp_dir().join(format!("pdfcraft-combine-drop-{}.zip", std::process::id()));
    std::fs::write(&path, b"PK\x03\x04").unwrap();
    let dropped: [egui::DroppedFileHandle; 4] = [
        std::sync::Arc::new(Dropped { path: "report.docx".into(), bytes: b"PK\x03\x04".to_vec() }),
        std::sync::Arc::new(Dropped { path: "one.pdf".into(), bytes: FIXTURE.to_vec() }),
        std::sync::Arc::new(Dropped { path: path.clone(), bytes: Vec::new() }),
        // A PDF without the name of one is still a PDF.
        std::sync::Arc::new(Dropped { path: "scan".into(), bytes: FIXTURE.to_vec() }),
    ];
    support::input::drop_files(&mut h, dropped);
    h.run_steps(3);
    std::fs::remove_file(&path).ok();
    assert_eq!(combine_names(&h), ["first.pdf", "one.pdf", "scan"]);
    let zip = path.file_name().unwrap().to_string_lossy().into_owned();
    let notice = posted_notices(&h).join("; ");
    assert!(notice.contains("report.docx") && notice.contains(&zip), "the refused names are told: {notice:?}");
}

#[test]
fn a_pdf_dropped_on_a_document_opens_while_the_combine_tab_waits_behind_it() {
    let mut h = combine_tab_with_one_file();
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "open.pdf", None, FIXTURE.to_vec()).unwrap();
    h.run_steps(2);
    assert!(!h.state().combine_showing() && h.state().combine_tab.open);
    let file: egui::DroppedFileHandle = std::sync::Arc::new(Dropped { path: "dropped.pdf".into(), bytes: FIXTURE.to_vec() });
    support::input::drop_files(&mut h, [file]);
    support::wait_until(&mut h, "dropped document", |app| app.views.len() == 2);
    assert_eq!(combine_names(&h), ["first.pdf"], "the Combine files list is left as it was");
}

/// An app on a host whose jobs run on `jobs`, taking its file requests from `intake`, with an
/// inline file watcher.
fn host_app(jobs: std::sync::Arc<dyn craft::host::Jobs>, intake: craft::platform::open::FileIntake) -> PdfCraftApp {
    use craft::host::{AppInfo, Host, ScriptedFiles, Wake};
    use craft::platform::clipboard::{Clipboard, SystemClipboard};
    use craft::platform::watch::FileWatch;
    let info = AppInfo { id: "pdfcraft", name: "PdfCraft", version: "0" };
    let host = Host::builder(info).jobs(jobs).files(std::sync::Arc::new(ScriptedFiles::new())).build();
    let services = pdfcraft_ui_egui::AppServices::new(
        Wake::none(),
        Clipboard::new(SystemClipboard::new()),
        None,
        None,
        intake,
        FileWatch::new(Wake::none()).inline(),
    );
    PdfCraftApp::with_host(std::sync::Arc::new(host), services)
}

/// A window whose app takes the OS's file requests from the returned sender (`FileIntake`). Its
/// jobs run on threads, as the running app's do, so a requested file opens while the test steps.
fn intake_harness() -> (Harness<'static, PdfCraftApp>, craft::platform::open::IntakeSender) {
    use craft::host::Wake;
    use craft::platform::open::FileIntake;
    let (intake, sender) = FileIntake::new(Wake::none());
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = host_app(std::sync::Arc::new(craft::host::ThreadJobs), intake);
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app
        }
    });
    h.run_steps(4);
    (h, sender)
}

#[test]
fn files_and_quit_from_the_operating_system() {
    // #73: macOS hands Finder double-clicks, Open With and Dock drops over as Apple events.
    let name = format!("pdfcraft-os-open-{}.pdf", std::process::id());
    let path = std::env::temp_dir().join(&name);
    std::fs::write(&path, FIXTURE).unwrap();
    let (mut h, sender) = intake_harness();
    sender.open(vec![path.clone()]);
    // The file is read on a worker thread, after however many frames that takes: it must still
    // be there until the tab has opened.
    support::wait_until(&mut h, "the file the operating system opened", |app| !app.views.is_empty());
    std::fs::remove_file(&path).ok();
    assert_eq!(h.state().views.len(), 1, "the file opens in a tab");
    support::document_tab(&mut h, &name);
    // A file opened while the app runs brings its window forward, even minimized or full screen
    // on another Space.
    std::fs::write(&path, FIXTURE).unwrap();
    sender.open(vec![path.clone()]);
    h.step();
    std::fs::remove_file(&path).ok();
    let commands: Vec<_> = h.output().viewport_output.values().flat_map(|v| v.commands.clone()).collect();
    assert!(commands.contains(&egui::ViewportCommand::Minimized(false)), "{commands:?}");
    assert!(commands.contains(&egui::ViewportCommand::Focus), "{commands:?}");
    // Quit closes the window like the close button, so unsaved changes are asked about.
    craft::quit::on_menu_event(&h.ctx, craft::quit::QUIT_MENU_ID);
    h.step();
    let closing = h.output().viewport_output.values().any(|v| v.commands.iter().any(|c| matches!(c, egui::ViewportCommand::Close)));
    assert!(closing);
}

/// #585: File Explorer's "Combine files in PdfCraft" starts one launch per selected file, and the
/// running PdfCraft collects them (an `open_for(.., "combine")` each) into its Combine files tab.
#[test]
fn files_to_combine_from_the_operating_system() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-os-combine-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<std::path::PathBuf> = ["one.pdf", "two.pdf"]
        .iter()
        .map(|n| {
            let p = dir.join(n);
            std::fs::write(&p, FIXTURE).unwrap();
            p
        })
        .collect();
    let (mut h, sender) = intake_harness();
    sender.open_for(vec![paths[0].clone()], "combine");
    h.run_steps(3);
    assert!(h.state().combine_showing(), "the Combine files tab shows");
    assert!(h.state().views.is_empty(), "nothing opens as a document");
    sender.open_for(vec![paths[1].clone()], "combine");
    h.run_steps(3);
    let _ = std::fs::remove_dir_all(&dir);
    let names: Vec<_> = h.state().combine_draft.iter().map(|f| f.name.clone()).collect();
    assert_eq!(names, ["one.pdf", "two.pdf"], "each launch's file joins the list, in order");
    assert!(h.state().combine_showing() && h.state().views.is_empty());
}

/// #2503 review: a PDF still opening when Combine arrives opens behind the Combine files tab
/// instead of hiding it; an Open that comes after Combine still shows its document.
#[test]
fn an_open_finishing_after_combine_keeps_the_combine_tab() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-os-combine-pending-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<std::path::PathBuf> = ["opening.pdf", "combined.pdf", "later.pdf"]
        .iter()
        .map(|n| {
            let p = dir.join(n);
            std::fs::write(&p, FIXTURE).unwrap();
            p
        })
        .collect();
    let (mut h, sender) = intake_harness();
    h.run_steps(2);
    // Both in one frame: the open goes to the worker and is still pending when Combine shows.
    sender.open(vec![paths[0].clone()]);
    sender.open_for(vec![paths[1].clone()], "combine");
    for _ in 0..200 {
        h.run_steps(1);
        if !h.state().views.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(h.state().views.len(), 1, "the earlier open finished");
    assert!(h.state().combine_showing(), "and the Combine files tab still shows");
    sender.open(vec![paths[2].clone()]);
    for _ in 0..200 {
        h.run_steps(1);
        if h.state().views.len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(h.state().views.len(), 2);
    assert!(!h.state().combine_showing() && h.state().active == Some(1), "a later Open shows its document");
}

#[test]
fn default_workspace_mode_persists_and_tolerates_invalid_settings() {
    use pdfcraft_ui_egui::Mode;
    for mode in [Mode::AllTools, Mode::Read, Mode::Edit, Mode::Convert, Mode::Sign] {
        let mut app = crate::control::new_app();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.default_mode = mode;
        app.set_option(&egui::Context::default(), "mode", "sign").unwrap();
        let mut restored = crate::control::new_app();
        restored.set_option(&egui::Context::default(), "language", "en").unwrap();
        restored.apply_settings(&app.settings_snapshot());
        assert_eq!(restored.default_mode, mode);
        restored.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
        assert_eq!(restored.mode, mode, "session override must not be persisted");
    }
    for json in ["{}", "{not json", r#"{"default_mode": null}"#, r#"{"default_mode": 5}"#, r#"{"default_mode": "unknown"}"#] {
        let mut app = crate::control::new_app();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.apply_settings(&pdfcraft_ui_egui::settings::import_json(json).0);
        assert_eq!(app.default_mode, Mode::AllTools);
        app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
        assert_eq!(app.mode, Mode::AllTools);
    }
    // Chosen in Preferences, the default applies to the next open.
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "preferences", "documents").unwrap());
    pick_preference(&mut h, None, "Default workspace mode", "Read");
    crate::support::close_settings(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().default_mode, Mode::Read);
    assert_eq!(h.state().mode, Mode::AllTools);
    let ctx_h = h.ctx.clone();
    h.state_mut().open_bytes(&ctx_h, "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
    assert_eq!(h.state().mode, Mode::Read);
}

#[test]
fn newly_opened_pdfs_use_the_default_workspace() {
    use pdfcraft_ui_egui::{LeftPanel, Mode};
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "language", "en").unwrap();
    app.apply_settings(&pdfcraft_ui_egui::settings::import_json(r#"{"default_mode": "edit"}"#).0);
    app.open_bytes(&egui::Context::default(), "first.pdf", None, FIXTURE.to_vec()).unwrap();
    assert_eq!(app.mode, Mode::Edit);
    assert_eq!(app.left, LeftPanel::Tool("edit"));
    app.default_mode = Mode::Read;
    assert_eq!(app.mode, Mode::Edit, "changing the preference affects future opens");
    app.open_bytes(&egui::Context::default(), "second.pdf", None, FIXTURE.to_vec()).unwrap();
    assert_eq!(app.mode, Mode::Read);
    // PDF Initial View is independent of the workspace preference.
    let pdf =
        String::from_utf8(FIXTURE.to_vec()).unwrap().replace("/Outlines 6 0 R", "/Outlines 6 0 R /PageLayout /TwoColumnLeft /PageMode /UseOutlines");
    app.open_bytes(&egui::Context::default(), "initial-view.pdf", None, pdf.into_bytes()).unwrap();
    assert_eq!(app.mode, Mode::Read);
    assert_eq!(app.views.last().unwrap().view.display, craft::pages::PageDisplay::TwoUp);
    assert_eq!(right(&app), Some(pdfcraft_ui_egui::RightPanel::Bookmarks));
}

#[test]
fn explicit_mode_overrides_default_before_and_after_open() {
    use pdfcraft_ui_egui::Mode;
    for before in [false, true] {
        for (value, mode) in [("all", Mode::AllTools), ("read", Mode::Read), ("edit", Mode::Edit), ("convert", Mode::Convert), ("sign", Mode::Sign)] {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app.default_mode = Mode::Read;
            if before {
                app.set_option(&egui::Context::default(), "mode", value).unwrap();
            }
            app.open_bytes(&egui::Context::default(), "first.pdf", None, FIXTURE.to_vec()).unwrap();
            if !before {
                // Desktop startup applies CLI options after the initial files open.
                app.set_option(&egui::Context::default(), "mode", value).unwrap();
            }
            assert_eq!(app.mode, mode);
            app.set_option(&egui::Context::default(), "default-mode", "edit").unwrap();
            app.open_bytes(&egui::Context::default(), "second.pdf", None, FIXTURE.to_vec()).unwrap();
            assert_eq!(app.mode, mode);
            assert_eq!(app.default_mode, Mode::Edit);
        }
    }
}

/// Preferences ▸ Animation effects: the system's animation setting until the user chooses On or
/// Off. The choice is saved, and settings holding anything else leave it alone.
#[test]
fn preferences_choose_animation_effects_and_the_choice_is_saved() {
    use craft::theme::MotionChoice;
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "preferences", "accessibility").unwrap());
    // PLAN: assumed the app keeps the choice in `animation_effects: MotionChoice` and the settings JSON key `animation_effects` (pdf-shell-w9)
    assert_eq!(h.state().animation_effects, MotionChoice::System);
    for (label, choice) in
        [("Off", MotionChoice::Off), ("On", MotionChoice::Full), ("Use system setting", MotionChoice::System), ("Off", MotionChoice::Off)]
    {
        pick_preference(&mut h, None, "Animation effects", label);
        crate::support::close_settings(&mut h);
        h.run_steps(2);
        assert_eq!(h.state().animation_effects, choice, "{label}");
        h.set_option("preferences", "accessibility").unwrap();
        h.run_steps(2);
    }
    let saved = serde_json::to_string(&h.state().settings_snapshot()).unwrap();
    assert!(saved.contains(r#""animation_effects":"off""#), "{saved}");
    let mut restored = crate::control::new_app();
    restored.apply_settings(&serde_json::from_str::<pdfcraft_ui_egui::settings::PdfCraftSettings>(&saved).unwrap());
    assert_eq!(restored.animation_effects, MotionChoice::Off);
    // Settings from an earlier release (the flat JSON object) are untrusted: an unknown name leaves the system choice.
    let mut legacy = crate::control::new_app();
    legacy.apply_settings(&pdfcraft_ui_egui::settings::import_json(r#"{"animation_effects":"off"}"#).0);
    assert_eq!(legacy.animation_effects, MotionChoice::Off);
    let mut fresh = crate::control::new_app();
    fresh.apply_settings(&pdfcraft_ui_egui::settings::import_json(r#"{"animation_effects":"sideways"}"#).0);
    assert_eq!(fresh.animation_effects, MotionChoice::System);
    // The control channel and the command line take the same three names.
    fresh.set_option(&egui::Context::default(), "animation_effects", "ON").unwrap();
    assert_eq!(fresh.animation_effects, MotionChoice::Full);
    assert!(fresh.set_option(&egui::Context::default(), "animation_effects", "sideways").unwrap_err().contains("system, on, or off"));
    assert_eq!(fresh.animation_effects, MotionChoice::Full);
}

#[test]
fn explicit_mode_preserves_independent_tool_and_panel_options() {
    use pdfcraft_ui_egui::LeftPanel;
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "language", "en").unwrap();
    app.set_option(&egui::Context::default(), "tool", "export").unwrap();
    app.set_option(&egui::Context::default(), "left", "closed").unwrap();
    app.set_option(&egui::Context::default(), "mode", "edit").unwrap();
    assert_eq!(app.left, LeftPanel::Tool("export"));
    assert!(!app.left_open());
    app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
    assert_eq!(app.left, LeftPanel::Tool("export"));
    assert!(!app.left_open());
}

#[test]
fn opening_a_pdf_keeps_a_closed_left_panel_and_the_chosen_tool() {
    use pdfcraft_ui_egui::{LeftPanel, Mode};
    // `--left closed` without `--mode`, default workspace Edit: the panel stays closed.
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "language", "en").unwrap();
    app.default_mode = Mode::Edit;
    app.set_option(&egui::Context::default(), "left", "closed").unwrap();
    app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).unwrap();
    assert_eq!(app.mode, Mode::Edit);
    assert!(!app.left_open());
    // Default All Tools: opening another PDF leaves the tool panel the user picked.
    let mut app = crate::control::new_app();
    app.set_option(&egui::Context::default(), "language", "en").unwrap();
    app.set_option(&egui::Context::default(), "tool", "export").unwrap();
    app.open_bytes(&egui::Context::default(), "first.pdf", None, FIXTURE.to_vec()).unwrap();
    app.open_bytes(&egui::Context::default(), "second.pdf", None, FIXTURE.to_vec()).unwrap();
    assert_eq!(app.mode, Mode::AllTools);
    assert_eq!(app.left, LeftPanel::Tool("export"));
}

fn three_tab_harness() -> Harness<'static, PdfCraftApp> {
    harness(|app| {
        for name in ["first.pdf", "middle.pdf", "last.pdf"] {
            app.open_bytes(&egui::Context::default(), name, None, FIXTURE.to_vec()).unwrap();
        }
    })
}

fn close_named_tab(h: &mut Harness<'static, PdfCraftApp>, name: &str) {
    // KaeKrub: a document closes from its row's tab menu in the file pill's list (the tab strip and its close
    // buttons are gone).
    support::document_tab(h, name).click_secondary();
    h.run_steps(3);
    h.get_by_label("Close Tab").click();
    h.run_steps(3);
}

#[test]
fn closing_tabs_keeps_the_selected_document_or_selects_its_neighbor() {
    for removed in [0, 1, 2] {
        let mut h = three_tab_harness();
        let ids: Vec<_> = h.state().views.iter().map(|view| view.id).collect();
        crate::support::document_tab(&mut h, "middle.pdf").click();
        h.run_steps(3);
        assert_eq!(h.state().active_ids().map(|(_, id)| id), Some(ids[1]));
        close_named_tab(&mut h, ["first.pdf", "middle.pdf", "last.pdf"][removed]);
        let expected = if removed == 1 { ids[2] } else { ids[1] };
        let app = h.state();
        assert_eq!(app.active_ids().map(|(_, id)| id), Some(expected), "removed tab {removed}");
        assert_eq!(
            app.views.iter().map(|view| view.id).collect::<Vec<_>>(),
            ids.iter().copied().enumerate().filter_map(|(i, id)| (i != removed).then_some(id)).collect::<Vec<_>>()
        );
        assert_eq!(app.session.docs().len(), 2);
        assert!(app.session.get(ids[removed]).is_none());
        assert!(h.query_by_label("Don't save").is_none(), "clean tabs close without a prompt");
        for doc in app.session.docs() {
            assert_eq!(doc.bytes.as_slice(), FIXTURE);
            assert!(!doc.dirty);
        }
    }
}

#[test]
fn closing_the_last_active_tab_selects_the_previous_one_then_home() {
    let mut h = three_tab_harness();
    let ids: Vec<_> = h.state().views.iter().map(|view| view.id).collect();
    for (removed, name) in [(2usize, "last.pdf"), (1, "middle.pdf"), (0, "first.pdf")] {
        close_named_tab(&mut h, name);
        let app = h.state();
        assert_eq!(app.active_ids().map(|(_, id)| id), removed.checked_sub(1).map(|index| ids[index]));
        assert_eq!(app.views.len(), removed);
        assert_eq!(app.session.docs().len(), removed);
        assert!(app.session.get(ids[removed]).is_none());
    }
    assert_eq!(h.state().active, None);
    h.get_by_label_contains("Open a PDF and start editing");
}

#[test]
fn cancelling_then_discarding_an_earlier_dirty_tab_preserves_the_selected_document() {
    let mut h = three_tab_harness();
    let ids: Vec<_> = h.state().views.iter().map(|view| view.id).collect();
    crate::support::document_tab(&mut h, "first.pdf").click();
    h.run_steps(3);
    let ctx_h = h.ctx.clone();
    assert!(h.state_mut().apply_edit(&ctx_h, pdfcraft_engine::Edit::SetInfo { key: "Title".into(), value: "Unsaved title".into() }));
    h.run_steps(3);
    crate::support::document_tab(&mut h, "middle.pdf").click();
    h.run_steps(3);
    let discard = "Don't save";
    close_named_tab(&mut h, "first.pdf, modified");
    h.get_by_label(discard);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(h.state().views.len(), 3);
    assert_eq!(h.state().active_ids().map(|(_, id)| id), Some(ids[1]));
    assert!(h.state().session.get(ids[0]).unwrap().dirty);
    close_named_tab(&mut h, "first.pdf, modified");
    h.get_by_label(discard).click();
    h.run_steps(3);
    assert_eq!(h.state().active_ids().map(|(_, id)| id), Some(ids[1]));
    assert_eq!(h.state().views.iter().map(|view| view.id).collect::<Vec<_>>(), [ids[1], ids[2]]);
    assert!(h.state().session.get(ids[0]).is_none());
    assert!(h.query_by_label_contains("before closing?").is_none(), "no prompt is left");
    for doc in h.state().session.docs() {
        assert_eq!(doc.bytes.as_slice(), FIXTURE);
        assert!(!doc.dirty);
    }
}

#[test]
fn long_german_tool_labels_stay_within_the_sidebar() {
    if crate::support::skip_without_catalogs("long_german_tool_labels_stay_within_the_sidebar") {
        return;
    }
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.set_option("language", "de").unwrap();
    h.set_option("mode", "all").unwrap();
    h.set_option("left", "open").unwrap();
    // The tool heading has to leave room for Back and Close even when translated.
    h.set_option("tool", "fill_sign").unwrap();
    h.run_steps(4);
    let heading =
        painted_text(&h).into_iter().find(|(s, ..)| s.starts_with("Ausfüllen und")).expect("translated heading is painted, whole or elided");
    // KaeKrub: the tools sidebar is the pane at the window's right; the heading stops before its header's buttons.
    let first = h
        .query_all_by_role(egui::accesskit::Role::Button)
        .map(|n| n.rect())
        .filter(|r| r.left() > heading.2.left() && r.top() < heading.2.center().y && r.bottom() > heading.2.center().y)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the header's buttons");
    assert!(heading.2.right() <= first.left(), "translated heading runs into the header's buttons: {:?}, {first:?}", heading.2);
    // A long sub-tool name must stop inside its button, not paint over the PDF.
    h.set_option("tool", "protect").unwrap();
    h.run_steps(4);
    let label = "Ausgeblendete Informationen entfernen";
    let row = h.get_by_role_and_label(egui::accesskit::Role::Button, label).rect();
    // The framework now submits a shortened galley to egui, while accessibility keeps the full label.
    let item = painted_text(&h)
        .into_iter()
        .find(|(text, _, bounds)| {
            let prefix = text.trim_end_matches('…');
            !prefix.is_empty() && label.starts_with(prefix) && row.contains(bounds.center())
        })
        .expect("the translated sub-tool has a painted label in its accessible row");
    let pane =
        h.query_all_by_role(egui::accesskit::Role::TabPanel).map(|n| n.rect()).max_by(|a, b| a.left().total_cmp(&b.left())).expect("the tools pane");
    assert!(pane.contains_rect(item.2), "translated tool item runs past the sidebar: {:?}, {pane:?}", item.2);
}

/// The Edit tab turns on Edit text & images at once, as Acrobat does, so every paragraph and image
/// is boxed and editable with one click; another tab puts the tool down again.
#[test]
fn the_edit_tab_turns_on_edit_text_and_images() {
    use pdfcraft_ui_egui::{Mode, QuickTool};
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    assert_eq!(h.state().quick_tool, QuickTool::Select);
    support::click_ribbon_tab(&mut h, "2 Edit");
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::Edit);
    assert_eq!(h.state().quick_tool, QuickTool::EditText);
    support::click_ribbon_tab(&mut h, "1 Home");
    h.run_steps(3);
    assert_eq!(h.state().mode, Mode::AllTools);
    assert_eq!(h.state().quick_tool, QuickTool::Select);
    // Another tool picked inside Edit is not taken away by leaving it.
    support::click_ribbon_tab(&mut h, "2 Edit");
    h.run_steps(3);
    h.state_mut().quick_tool = QuickTool::Hand;
    support::click_ribbon_tab(&mut h, "3 Pages");
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::Hand);
}

/// Organize pages in the Edit panel opens the Organize workspace: its own panel and the page grid,
/// not the grid behind the Edit panel.
#[test]
fn organize_pages_from_the_edit_panel_opens_its_panel() {
    use pdfcraft_ui_egui::LeftPanel;
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    support::click_ribbon_tab(&mut h, "2 Edit");
    h.run_steps(3);
    assert_eq!(h.state().left, LeftPanel::Tool("edit"));
    assert!(
        h.query_by_label("Shift-click to select several objects. Drag empty space to select an area.").is_none(),
        "no idle hint above Format text, as in Acrobat"
    );
    h.get_by_label("Organize pages").click();
    h.run_steps(3);
    assert_eq!(h.state().left, LeftPanel::Tool("organize"));
    assert!(h.state().views[0].organize, "the page grid is showing");
}

/// Header and footer, Watermark and Background keep their Add / Update / Remove menu in the Edit
/// panel, as under All tools: Update and Remove wait for the document to have that kind of mark.
#[test]
fn the_edit_panel_keeps_the_add_update_remove_menu() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    support::click_ribbon_tab(&mut h, "2 Edit");
    h.run_steps(3);
    h.get_by_label("Watermark").click();
    h.run_steps(3);
    // KaeKrub: the Edit ribbon has its own Add watermark…; the menu's is the one below the ribbon.
    let in_menu = |h: &Harness<'static, PdfCraftApp>, label: &str| {
        h.query_all_by_label(label).filter(|n| n.rect().top() > 80.0).map(|n| !n.accesskit_node().is_disabled()).next()
    };
    assert_eq!(in_menu(&h, "Add watermark…"), Some(true));
    assert_eq!(in_menu(&h, "Remove watermark"), Some(false), "nothing to remove yet");
    h.query_all_by_label("Add watermark…").find(|n| n.rect().top() > 80.0).expect("the menu's Add watermark…").click();
    h.run_steps(3);
    // The watermark question is open on the dialog host: its Cancel is on screen.
    h.get_by_label("Cancel");
}

/// #8989: the editable page label is centred in its rail field without changing navigation,
/// and the page-size hint has room for its whole text inside the document area.
#[test]
fn page_rail_value_is_centred_and_page_size_hint_fits() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "rail.pdf", None, FIXTURE.to_vec()).unwrap();
    });
    let page_field = |h: &Harness<'static, PdfCraftApp>| h.get(By::new().role(egui::accesskit::Role::TextInput).label("Current page")).rect();
    let check = |h: &Harness<'static, PdfCraftApp>, value: &str| {
        let field = page_field(h);
        let text = painted_text(h).into_iter().find(|(s, _, r)| s == value && field.contains_rect(*r)).expect("the page value is painted");
        assert!(!text.1 && (text.2.center().x - field.center().x).abs() <= 3.0, "{text:?} in {field:?}");
        assert!((text.2.center().y - field.center().y).abs() <= 2.0, "{text:?} in {field:?}");
    };
    check(&h, "1");
    h.get(By::new().role(egui::accesskit::Role::TextInput).label("Current page")).focus();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get(By::new().role(egui::accesskit::Role::TextInput).label("Current page")).type_text("2");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().views[0].current(), 1, "the centred field still navigates");
    check(&h, "2");

    let area = h.state().views[0].viewport_rect();
    let size = {
        let app = h.state();
        let p = &app.session.get(app.views[0].id).unwrap().info.pages[1];
        app.units.size(f64::from(p.width), f64::from(p.height))
    };
    h.event(egui::Event::PointerMoved(area.left_bottom() + egui::vec2(80.0, -80.0)));
    h.run_steps(3);
    let text = painted_text(&h).into_iter().find(|(s, _, _)| s == &size).expect("the page size is painted");
    assert!(!text.1 && area.contains_rect(text.2), "whole size {text:?} inside {area:?}");
}

/// #3282, KaeKrub: in a short window the navigation panel's tiles, which replace the rail's panel buttons, stay whole
/// above the status bar, with the panel on either side, and its last tile still opens its panel.
#[test]
fn short_window_navigation_tiles_stay_clear_of_the_status_bar() {
    // The navigation panel starts on the left; swapping the side panels moves it to the right.
    for on_left in [true, false] {
        let (width, height) = (1000.0, 420.0);
        let mut h = Harness::builder().with_size(egui::vec2(width, height)).build_eframe(move |cc| {
            crate::support::install_runtime(&cc.egui_ctx);
            {
                let mut app = crate::control::new_app();
                app.set_option(&egui::Context::default(), "language", "en").unwrap();
                app.open_bytes(&egui::Context::default(), "short.pdf", None, FIXTURE.to_vec()).unwrap();
                app.set_option(&egui::Context::default(), "panel", "pages").unwrap();
                app
            }
        });
        crate::support::settle(&mut h);
        // The page takes the room of a window this narrow; a panel opened there stays.
        h.set_option("panel", "pages").unwrap();
        crate::support::settle(&mut h);
        if !on_left {
            pdfcraft_ui_egui::side_panels::command(h.state_mut(), false, &serde_json::json!({"swapped": true})).unwrap();
            crate::support::settle(&mut h);
        }
        let page = h.get(By::new().role(egui::accesskit::Role::TextInput).label("Current page")).rect();
        assert!(page.bottom() <= height, "page field {page:?} in the status bar");
        let tile = |h: &Harness<'static, PdfCraftApp>| h.get_by_role_and_label(egui::accesskit::Role::Button, "Search results").rect();
        let last = tile(&h);
        let side = if on_left { last.right() < width / 2.0 } else { last.left() > width / 2.0 };
        assert!(side, "the tile {last:?} is in the navigation panel on its side");
        assert!(last.bottom() <= page.top(), "the last tile {last:?} stays above the status bar {page:?}");
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Search results").click();
        crate::support::settle(&mut h);
        assert_eq!(right(h.state()), Some(pdfcraft_ui_egui::RightPanel::Search), "the tile opens its panel");
    }
}

/// A PDF with `n` empty 200×300 pt pages.
fn pages_fixture(n: usize) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()];
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} /MediaBox [0 0 200 300] >>", kids.join(" ")).into_bytes());
    for _ in 0..n {
        objs.push(b"<< /Type /Page /Parent 2 0 R >>".to_vec());
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

/// A file opened again shows the page, zoom and page display it was last shown with (#1767,
/// Acrobat's "Restore last view settings when reopening documents"): remembered when its tab
/// closes and when settings are saved with it open, applied over the file's own initial view,
/// and not at all with the preference off. Settings are untrusted: bad entries are ignored.
#[test]
fn a_file_opened_again_shows_its_last_view() {
    use craft::pages::PageDisplay;
    use pdfcraft_ui_egui::canvas::Fit;
    let path = std::env::temp_dir().join(format!("pdfcraft-last-view-{}.pdf", std::process::id())).to_string_lossy().into_owned();
    let p = path.clone();
    let mut h = harness(move |app| app.open_bytes(&egui::Context::default(), "doc.pdf", Some(p), pages_fixture(3)).expect("opens"));
    let p = path.clone();
    assert!(h.state().restore_last_view, "on by default");
    {
        let app = h.state_mut();
        app.set_option(&egui::Context::default(), "zoom", "50").unwrap();
        let view = &mut app.views[0];
        view.view.display = PageDisplay::TwoUp;
        view.view.continuous = false;
        view.view.cover = true;
        let now = view.current();
        view.view.go_to(now);
        view.go_to_page(2);
    }
    h.run_steps(3);
    // Saved with the tab still open: quitting remembers it.
    let saved_open = h.state().settings_snapshot();
    h.state_mut().close_tab(0);
    let saved_closed = h.state().settings_snapshot();
    for (label, saved) in [("open", saved_open), ("closed", saved_closed)] {
        let p = p.clone();
        let h = harness(move |app| {
            app.apply_settings(&saved);
            app.open_bytes(&egui::Context::default(), "doc.pdf", Some(p), pages_fixture(3)).expect("opens");
        });
        let v = &h.state().views[0];
        assert_eq!(
            (v.current(), v.fit(), v.zoom(), v.view.display, v.view.continuous, v.view.cover),
            (2, Fit::None, 0.5, PageDisplay::TwoUp, false, true),
            "{label}"
        );
    }
    // The preference off: the defaults.
    let saved = h.state().settings_snapshot();
    let p = path.clone();
    let h = harness(move |app| {
        app.apply_settings(&saved);
        app.restore_last_view = false;
        app.open_bytes(&egui::Context::default(), "doc.pdf", Some(p), pages_fixture(3)).expect("opens");
    });
    let v = &h.state().views[0];
    assert_eq!((v.current(), v.fit(), v.view.display, v.view.continuous, v.view.cover), (0, Fit::Width, PageDisplay::Single, true, false));
    // Garbage in the settings is ignored, a usable entry among it is kept.
    let mut app = crate::control::new_app();
    app.apply_settings(&pdfcraft_ui_egui::settings::import_json(&format!(
        r#"{{"restore_last_view": "yes", "last_views": [5, {{"path": ""}}, {{"path": "{}", "page": -1, "zoom": "huge", "display": "single"}}, {{"path": "{}", "page": 1, "zoom": "fit-page", "display": "two-up"}}]}}"#,
        path.replace('\\', "/"),
        path.replace('\\', "/")
    )).0);
    assert!(app.restore_last_view, "a non-boolean keeps the default");
    assert_eq!(app.last_views.len(), 1);
    assert_eq!((app.last_views[0].page, app.last_views[0].zoom.as_str()), (1, "fit-page"));
}

/// #1767: a fixed zoom with a fraction comes back as it was, not rounded to a whole percent.
#[test]
fn a_fractional_zoom_is_remembered_exactly() {
    use pdfcraft_ui_egui::canvas::Fit;
    let path = std::env::temp_dir().join(format!("pdfcraft-last-view-frac-{}.pdf", std::process::id())).to_string_lossy().into_owned();
    let p = path.clone();
    let mut h = harness(move |app| app.open_bytes(&egui::Context::default(), "doc.pdf", Some(p), pages_fixture(3)).expect("opens"));
    h.state_mut().views[0].view.zoom = 0.625;
    h.state_mut().views[0].view.fit = Fit::None;
    h.run_steps(3);
    h.state_mut().close_tab(0);
    assert_eq!(h.state().last_views[0].zoom, "62.5%");
    let saved = h.state().settings_snapshot();
    let h = harness(move |app| {
        app.apply_settings(&saved);
        app.open_bytes(&egui::Context::default(), "doc.pdf", Some(path), pages_fixture(3)).expect("opens");
    });
    let v = &h.state().views[0];
    assert_eq!((v.fit(), v.zoom()), (Fit::None, 0.625));
}

/// #1767 with full screen: the view remembered while presenting is the one full screen will go
/// back to, and a file reopened in full screen presents one fitted page, then leaves full
/// screen for the remembered view.
#[test]
fn full_screen_neither_is_remembered_nor_hides_the_last_view() {
    use craft::pages::PageDisplay;
    use pdfcraft_ui_egui::canvas::Fit;
    let path = std::env::temp_dir().join(format!("pdfcraft-last-view-fs-{}.pdf", std::process::id())).to_string_lossy().into_owned();
    let p = path.clone();
    let mut h = harness(move |app| app.open_bytes(&egui::Context::default(), "doc.pdf", Some(p), pages_fixture(3)).expect("opens"));
    {
        let app = h.state_mut();
        app.set_option(&egui::Context::default(), "zoom", "50").unwrap();
        let view = &mut app.views[0];
        view.view.display = PageDisplay::TwoUp;
        view.view.continuous = false;
        let now = view.current();
        view.view.go_to(now);
        view.go_to_page(2);
        view.enter_presentation();
        assert!(view.presenting() && view.fit() == Fit::Page);
    }
    h.run_steps(3);
    let saved = h.state().settings_snapshot();
    h.state_mut().close_tab(0);
    let remembered = h.state().last_views[0].clone();
    assert_eq!((remembered.page, remembered.zoom.as_str()), (2, "50%"), "not full screen's fitted page");
    let p = path.clone();
    let mut h = harness(move |app| {
        app.apply_settings(&saved);
        app.set_full_screen(true);
        app.open_bytes(&egui::Context::default(), "doc.pdf", Some(p), pages_fixture(3)).expect("opens");
    });
    let v = &h.state().views[0];
    assert!(v.presenting(), "opened in full screen");
    assert_eq!((v.fit(), v.view.continuous, v.current()), (Fit::Page, false, 2), "one fitted page, where the reader left off");
    let view = &mut h.state_mut().views[0];
    view.leave_presentation();
    assert_eq!(
        (view.fit(), view.zoom(), view.view.display, view.view.continuous),
        (Fit::None, 0.5, PageDisplay::TwoUp, false),
        "the remembered view"
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn home_recent_context_menu_reveals_the_target_without_opening_or_removing_it() {
    let missing = std::env::temp_dir().join(format!("pdfcraft-recent-missing-{}", std::process::id())).join("jährlicher report.pdf");
    assert!(!missing.exists());
    let expected = missing.to_string_lossy().into_owned();
    let target = expected.clone();
    // The existence check runs as a job the test runs itself, so no worker races the frames.
    let jobs = std::sync::Arc::new(craft::host::ManualJobs::new());
    let queue = jobs.clone();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1600.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let (intake, _sender) = craft::platform::open::FileIntake::new(craft::host::Wake::none());
            let mut app = host_app(jobs, intake);
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            for (name, path) in [("first.pdf", ".".to_owned()), ("target.pdf", target)] {
                app.recent.push(pdfcraft_ui_egui::RecentFile { name: name.into(), path, pages: 1, size: 0 });
            }
            app
        }
    });
    h.run_steps(4);
    queue.run_all();
    h.run_steps(2);
    let label = "Show in Folder";
    h.get_by(|n| n.role() == egui::accesskit::Role::ListItem && n.label().is_some_and(|s| s.starts_with("target.pdf,"))).click_secondary();
    h.run_steps(3);
    assert!(!h.get_by_label(label).accesskit_node().is_disabled());
    assert!(h.state().views.is_empty(), "right-click must not open the PDF");
    assert_eq!(h.state().recent.len(), 2);
    h.get_by_label(label).click();
    h.run_steps(2);
    queue.run_all();
    h.run_steps(3);
    assert!(h.query_by_label(label).is_none(), "choosing the action closes its menu");
    assert!(h.state().views.is_empty(), "reveal must not open the PDF");
    assert_eq!(h.state().active, None);
    assert_eq!(h.state().recent.len(), 2, "reveal must not remove missing recent files");
    assert_eq!(h.state().recent[1].path, expected);
    assert!(!posted_notices(&h).is_empty(), "the selected path is checked and the reveal error is shown");
}

#[test]
fn unused_title_bar_space_moves_and_maximizes_the_integrated_window() {
    unused_title_bar_space_moves_and_zooms_the_window(craft::window::policy::Os::Windows);
}

#[test]
fn unused_title_bar_space_moves_and_zooms_the_macos_inset_window() {
    unused_title_bar_space_moves_and_zooms_the_window(craft::window::policy::Os::Mac);
}

fn unused_title_bar_space_moves_and_zooms_the_window(os: craft::window::policy::Os) {
    use craft::ui::testing::windows::set_os;
    use craft::window::policy::{self, Backend, Desktop, Runtime, TitleBarPref, WindowKind};
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_eframe(|cc| {
        let desktop = Desktop { kind: Default::default(), ssd: None, gtk_theme: None, icon_theme: None };
        let frame = policy::decide(os, Runtime::Native, Backend::X11, &desktop, WindowKind::Main, TitleBarPref::Integrated, None);
        assert!(os != policy::Os::Mac || matches!(frame.frame, policy::Frame::Inset(_)), "macOS draws an inset title bar");
        let spec = craft::ui::InstallSpec::new(Default::default(), std::sync::Arc::new(craft::window::system::NoWindows)).frame(frame);
        craft::ui::shell::embed::install(&cc.egui_ctx, spec, &pdfcraft_ui_egui::fonts::ui_fonts(pdfcraft_ui_egui::i18n::Lang::EN)).unwrap();
        set_os(&cc.egui_ctx, os);
        // KaeKrub starts in Thai, and the test finds the buttons by their English names.
        let mut app = crate::control::new_app();
        app.set_option(&cc.egui_ctx, "language", "en").unwrap();
        app
    });
    h.run_steps(6);
    // KaeKrub: the ribbon's tabs follow Redo closely (drafts 12-07), so the bar's free space is after the last tab, up to
    // whatever the bar shows next on its right.
    let redo = h.get_by_label("Redo").rect();
    let last = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::Tab)
        .map(|n| n.rect())
        .filter(|r| r.center().y < redo.bottom() + 8.0)
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .expect("the ribbon's tabs in the title bar");
    let next = h
        .query_all_by(|n| n.role() != egui::accesskit::Role::Tab && n.bounding_box().is_some())
        .map(|n| n.rect())
        .filter(|r| r.left() >= last.right() && r.height() < 60.0 && r.width() < 600.0 && r.center().y < redo.bottom() + 8.0)
        .map(|r| r.left())
        .fold(f32::INFINITY, f32::min);
    let empty = egui::pos2(last.right() + 24.0, redo.center().y);
    assert!(next - last.right() > 48.0, "free space after the last tab {last:?}, up to {next}");
    let (strip, open) = (redo, last);
    let button = |pressed| egui::Event::PointerButton { pos: empty, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    h.hover_at(empty);
    h.run_steps(1);
    // The bar acts on the double click's second press, in that pass's output.
    support::input::one_frame(&mut h, [button(true)]);
    support::input::one_frame(&mut h, [button(false)]);
    support::input::one_frame(&mut h, [button(true)]);
    let commands = h.output().viewport_output[&egui::ViewportId::ROOT].commands.clone();
    support::input::one_frame(&mut h, [button(false)]);
    assert!(
        commands.contains(&egui::ViewportCommand::Maximized(true)),
        "title gap at {empty:?}, strip {strip:?}, Open {open:?}, emitted {commands:?}"
    );
    h.run_steps(4);
    support::input::one_frame(&mut h, [button(true)]);
    support::input::one_frame(&mut h, [egui::Event::PointerMoved(empty + egui::vec2(20.0, 0.0))]);
    assert!(h.output().viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::StartDrag));
}

/// #8999: the reader, rather than the zoom spin button, gets keys after a click beside a page.
#[test]
fn clicking_blank_page_view_returns_keyboard_from_zoom() {
    let mut h = harness(|app| {
        app.open_bytes(&egui::Context::default(), "rail.pdf", None, FIXTURE.to_vec()).unwrap();
        app.set_option(&egui::Context::default(), "zoom", "50").unwrap();
    });
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Zoom").focus();
    h.run_steps(3);
    assert!(h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Zoom").is_focused(), "zoom keeps intentional focus without a click");
    let (area, pages) = {
        let app = h.state();
        (app.views[0].viewport_rect(), app.views[0].visible_page_rects())
    };
    let p = [area.left_center() + egui::vec2(12.0, 0.0), area.right_center() - egui::vec2(12.0, 0.0)]
        .into_iter()
        .find(|p| pages.iter().all(|(_, rect)| !rect.contains(*p)))
        .expect("a blank point beside the page");
    h.hover_at(p);
    h.run_steps(1);
    h.drag_at(p);
    h.run_steps(1);
    h.drop_at(p);
    h.run_steps(3);
    assert!(!h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Zoom").is_focused(), "the pasteboard click leaves the zoom editor");
    let before = h.state().views[0].view.zoom;
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(3);
    assert_eq!(h.state().views[0].view.zoom, before, "reader keys do not edit zoom");
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Current page").focus();
    h.run_steps(3);
    assert!(h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Current page").is_focused(), "other controls retain intentional focus");
}

/// KaeKrub (drafts `05`–`08`): a tool's rows carry no "Ready" chip and no milestone code; a part still to come says
/// "Planned" in words.
#[test]
fn tool_rows_say_planned_in_words_and_carry_no_milestone_code() {
    let mut h = harness(|app| {
        let ctx = egui::Context::default();
        app.open_bytes(&ctx, "tools.pdf", None, FIXTURE.to_vec()).unwrap();
        app.set_option(&ctx, "tool", "comment").unwrap();
    });
    h.run_steps(3);
    assert!(h.query_all_by_label("Ready").next().is_none(), "no Ready chip");
    let planned = pdfcraft_engine::catalog::group("comment")
        .unwrap()
        .sections
        .iter()
        .flat_map(|s| s.items.iter())
        .filter_map(|i| match i.availability {
            pdfcraft_engine::catalog::Availability::Planned(m) => Some(m),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(!planned.is_empty(), "the comment tool has a part still to come");
    for m in planned {
        assert!(h.query_all_by_label(m).next().is_none(), "no milestone code {m}");
    }
    assert!(h.query_all_by_label_contains("Planned: ").next().is_some(), "the part still to come says Planned");
}

/// KaeKrub (draft `06-sign`): the Fill and sign panel starts signing with a certificate from its own button.
#[test]
fn the_fill_and_sign_panel_starts_signing_with_a_certificate() {
    let mut h = harness(|app| {
        let ctx = egui::Context::default();
        app.open_bytes(&ctx, "tools.pdf", None, FIXTURE.to_vec()).unwrap();
        app.set_option(&ctx, "tool", "fill_sign").unwrap();
    });
    h.run_steps(3);
    let area = pdfcraft_ui_egui::QuickTool::SignArea { certify: false };
    assert_ne!(h.state().quick_tool, area);
    h.get_by_label("Sign with a certificate…").click();
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, area, "the button starts drawing the signature's area");
}

/// KaeKrub: the status bar's view buttons and zoom field fit inside the window; at the comfortable control size they
/// were taller than the bar and ran past the window's foot.
#[test]
fn the_status_bar_controls_fit_inside_the_window() {
    let mut h = harness(|app| app.open_bytes(&egui::Context::default(), "fixture.pdf", None, FIXTURE.to_vec()).expect("fixture opens"));
    h.run_steps(3);
    let window = h.ctx.content_rect();
    for label in ["Continuous view", "Zoom out", "Zoom in", "Zoom"] {
        let rect = h.get_by_label(label).rect();
        assert!(rect.bottom() <= window.bottom(), "{label} {rect:?} runs under the window foot {}", window.bottom());
    }
}

/// KaeKrub (KAE.78): Settings › Display has one light and one dark theme. Picking one repaints the interface at
/// once, the title bar with it, and a theme chosen from the title bar isn't undone by the next
/// change on the page.
#[test]
fn display_settings_switch_between_the_light_and_dark_theme() {
    let mut h = harness(|_| {});
    h.set_option("file", "settings:appearance").unwrap();
    h.run_steps(5);
    // The bar between its last control and the window's edge, and the page's own ground.
    let colours = |h: &mut Harness<'static, PdfCraftApp>| {
        let image = h.render().expect("the harness renders");
        let sum = |x: u32, y: u32| image.get_pixel(x, y).0[..3].iter().map(|c| u32::from(*c)).sum::<u32>();
        (sum(2, 2), sum(image.width() - 4, image.height() / 2))
    };
    pick_preference(&mut h, None, "Theme", "Light");
    h.run_steps(3);
    let (light_bar, light_page) = colours(&mut h);
    pick_preference(&mut h, None, "Theme", "Dark");
    h.run_steps(3);
    let (dark_bar, dark_page) = colours(&mut h);
    assert!(dark_page < light_page, "the page is dark");
    assert!(dark_bar < light_bar, "the bar is dark too");

    h.state_mut().set_theme_preference(craft::theme::ModeChoice::Light);
    h.run_steps(3);
    pick_preference(&mut h, None, "Side panels", "Tools left, Navigation right");
    h.run_steps(3);
    assert_eq!(h.state().theme_preference, craft::theme::ModeChoice::Light, "the next change keeps the theme chosen outside the page");
}
