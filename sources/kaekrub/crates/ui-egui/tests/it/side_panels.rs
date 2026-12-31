//! Side panels: the Tools panel, the rail and the open side panel.

use crate::support::AppHarness as _;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_ui_egui::PdfCraftApp;

const FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >> endobj
trailer << /Root 1 0 R >>
%%EOF";

const WIDTH: f32 = 1400.0;
const NO_BOOKMARKS: &str = "This document has no bookmarks.";

fn harness_sized(size: egui::Vec2, setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(size).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app.open_bytes(&egui::Context::default(), "doc.pdf", None, FIXTURE.to_vec()).unwrap();
            setup(&mut app);
            app
        }
    });
    h.run_steps(6);
    h
}

fn harness(setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    harness_sized(egui::vec2(WIDTH, 900.0), setup)
}

fn side(h: &Harness<'static, PdfCraftApp>) -> egui::Rect {
    h.get_by_label(NO_BOOKMARKS).rect()
}

/// The Tools panel's header menu button (KaeKrub: the header holds its title and this menu, as KhianKrub's).
fn tools(h: &Harness<'static, PdfCraftApp>) -> egui::Rect {
    h.get_by_label("Panel menu").rect()
}

/// The x of the dock divider next to the side panel, on its page side. KaeKrub: the side panel is at the window's
/// left, beside the rail, and Tools at its right.
fn divider_x(h: &Harness<'static, PdfCraftApp>) -> f32 {
    let side_right = side(h).right();
    h.get_all_by_label("Resize panels")
        .map(|n| n.rect().center().x)
        .filter(|x| *x > side_right && *x < WIDTH / 2.0)
        .min_by(f32::total_cmp)
        .expect("the side panel has a divider")
}

#[test]
fn read_mode_shows_the_side_panel_without_tools() {
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "panel", "bookmarks").unwrap());
    h.set_option("mode", "read").unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Panel menu").is_none());
    assert!(side(&h).right() < WIDTH / 2.0);
    // KaeKrub: the title bar's navigation panel button closes and opens it there too (there is no rail).
    h.get_by_role_and_label(Role::Button, "Navigation panel").click();
    h.run_steps(4);
    assert!(h.query_by_label(NO_BOOKMARKS).is_none());
    h.get_by_role_and_label(Role::Button, "Navigation panel").click();
    h.run_steps(4);
    assert!(side(&h).right() < WIDTH / 2.0);
}

#[test]
fn a_dragged_width_is_remembered_across_restarts() {
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "panel", "bookmarks").unwrap());
    let before = divider_x(&h);
    let edge = egui::pos2(before, side(&h).center().y);
    h.hover_at(edge);
    h.run_steps(1);
    h.drag_at(edge);
    h.run_steps(1);
    for i in 1..=4 {
        h.hover_at(edge + egui::vec2(10.0 * i as f32, 0.0));
        h.run_steps(1);
    }
    h.drop_at(edge + egui::vec2(40.0, 0.0));
    h.run_steps(3);
    let dragged = divider_x(&h);
    assert!(dragged > before + 20.0, "dragging the divider toward the page widens the panel: {before} -> {dragged}");
    let snapshot = h.state().settings_snapshot();
    let restored = harness(move |app| app.apply_settings(&snapshot));
    let after = divider_x(&restored);
    assert!((after - dragged).abs() <= 1.0, "{dragged} -> {after}");
}

#[test]
fn f4_toggles_the_side_panel_and_shift_f4_the_tools_panel() {
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "panel", "bookmarks").unwrap());
    h.get_by_label(NO_BOOKMARKS);
    h.key_press(egui::Key::F4);
    h.run_steps(3);
    assert!(h.query_by_label(NO_BOOKMARKS).is_none());
    // F4 again reopens the panel that was open, not the default.
    h.key_press(egui::Key::F4);
    h.run_steps(3);
    h.get_by_label(NO_BOOKMARKS);
    assert!(tools(&h).left() > WIDTH / 2.0);
    // Shift+F4 closes Tools and leaves the side panel alone.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F4);
    h.run_steps(3);
    assert!(h.query_by_label("Panel menu").is_none());
    h.get_by_label(NO_BOOKMARKS);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F4);
    h.run_steps(3);
    h.get_by_label("Panel menu");
}

/// The Open… button on the tab strip names the command by its `@id` row, in the interface
/// language (the way the menus do), not by the English command label (#8960).
#[test]
fn the_open_button_on_the_tab_strip_is_in_the_interface_language() {
    if crate::support::skip_without_catalogs("the_open_button_on_the_tab_strip_is_in_the_interface_language") {
        return;
    }
    let de = pdfcraft_ui_egui::i18n::Lang::from_code("de").unwrap();
    let expected = {
        pdfcraft_ui_egui::i18n::set_current(de);
        let expected = pdfcraft_ui_egui::i18n::menu_label("file.open", "Open…");
        pdfcraft_ui_egui::i18n::set_current(pdfcraft_ui_egui::i18n::Lang::EN);
        expected
    };
    if expected == "Open…" {
        eprintln!("skipping: German has no @id row for file.open");
        return;
    }
    let mut h = harness(|_| {});
    h.set_option("language", "de").unwrap();
    h.run_steps(2);
    // KaeKrub: Open… is in the open documents' list under the file pill, which names the shown document.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "doc.pdf").click();
    h.run_steps(2);
    assert!(h.query_by_label(&expected).is_some(), "the Open… button is in the interface language: {expected:?}");
    assert!(h.query_by_label("Open…").is_none(), "the Open… button is not in English when the translation exists");
}

/// Clicks the mode bar's tab for a workspace.
/// KaeKrub: clicks the ribbon's tab for production's mode tab `label` (All tools is the ribbon's Home).
fn click_mode_tab(h: &mut Harness<'static, PdfCraftApp>, label: &str) {
    crate::support::click_ribbon_tab(h, ribbon_tab(label));
}

fn ribbon_tab(mode: &str) -> &'static str {
    match mode {
        "Edit" => "2 Edit",
        _ => "1 Home",
    }
}

/// #8526: after the × closes Edit a PDF, clicking the Edit tab, already the workspace, opens the panel again
/// rather than leaving no way back but Shift+F4. With the panel open, the click leaves it open.
#[test]
fn the_current_mode_tab_reopens_its_closed_tool_panel() {
    let mut h = harness(|_| {});
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F4);
    h.run_steps(3);
    assert!(!h.state().left_open());
    // KaeKrub: the title bar's Tools panel button brings All tools back (production's All tools tab did; the ribbon's
    // Home tab only shows its buttons).
    h.get_by_role_and_label(Role::Button, "Tools panel").click();
    h.run_steps(4);
    h.get_by_label("Panel menu");
    click_mode_tab(&mut h, "Edit");
    // KaeKrub: the title bar's Tools panel button closes the panel (its header has no ×, as KhianKrub's).
    h.get_by_role_and_label(Role::Button, "Tools panel").click();
    h.run_steps(4);
    assert!(!h.state().left_open(), "the Tools panel button closes the Edit a PDF panel");
    click_mode_tab(&mut h, "Edit");
    assert!(h.state().left_open(), "the Edit tab opens the closed panel again");
    h.get_by_label("Panel menu");
    click_mode_tab(&mut h, "Edit");
    assert!(h.state().left_open(), "with the panel open, the click leaves it open");
}

#[test]
fn keyboard_and_accessibility_reopen_the_current_tool_panel() {
    let mut h = harness(|_| {});
    click_mode_tab(&mut h, "Edit");
    for key in [Some(egui::Key::Enter), Some(egui::Key::Space), None] {
        // KaeKrub: the title bar's Tools panel button closes it (the header has no ×).
        h.get_by_role_and_label(Role::Button, "Tools panel").click();
        h.run_steps(4);
        assert!(!h.state().left_open());
        // KaeKrub: the ribbon keeps showing its Edit tab with the panel closed (production's mode tab let go of it).
        let tab = h.get_by_role_and_label(Role::Tab, ribbon_tab("Edit"));
        if let Some(key) = key {
            tab.focus();
            h.run_steps(2);
            h.key_press(key);
        } else {
            tab.click_accesskit();
        }
        h.run_steps(4);
        h.get_by_role_and_label(Role::Button, "Panel menu");
        assert!(h.state().left_open());
        let tab = h.get_by_role_and_label(Role::Tab, ribbon_tab("Edit"));
        assert_eq!(tab.accesskit_node().is_selected(), Some(true));
    }
}

/// The widths of the navigation panel (around the bookmarks' note) and the Tools pane, by their tab panels.
fn panel_widths(h: &Harness<'static, PdfCraftApp>) -> (f32, f32) {
    let note = side(h);
    let navigation =
        h.get_all_by_role(Role::TabPanel).map(|n| n.rect()).filter(|r| r.contains_rect(note)).min_by(|a, b| a.width().total_cmp(&b.width()));
    let tools = h.get_by_role_and_label(Role::TabPanel, "All tools").rect();
    (navigation.expect("the navigation panel").width(), tools.width())
}

/// KaeKrub: the navigation panel is as wide as the Tools pane, as the drafts draw them, and resizing one resizes the
/// other.
#[test]
fn navigation_and_tools_panels_stay_equal_in_width() {
    use craft::behavior::dock::{Action, Permissions};
    use pdfcraft_ui_egui::side_panels::PanelId;
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "panel", "bookmarks").unwrap());
    let (navigation, tools) = panel_widths(&h);
    assert!((navigation - tools).abs() <= 2.0, "navigation {navigation}, Tools {tools}");
    let wider = navigation + 60.0;
    std::sync::Arc::make_mut(&mut h.state_mut().dock).apply(Action::resize_column(PanelId::Bookmarks, wider), false, |_| Permissions::ALL).unwrap();
    h.run_steps(4);
    let (navigation, tools) = panel_widths(&h);
    assert!(navigation > wider - 10.0, "the navigation panel took its new width: {navigation}");
    assert!((navigation - tools).abs() <= 2.0, "the Tools pane followed: navigation {navigation}, Tools {tools}");
}

/// KaeKrub: a layout saved by an earlier build with Tools on the navigation's side is put back on the sides Options ›
/// Side panels names: navigation on the left and Tools on the right.
#[test]
fn a_saved_layout_with_tools_on_the_left_starts_with_navigation_on_the_left() {
    let mut old = harness(|_| {});
    pdfcraft_ui_egui::side_panels::command(old.state_mut(), false, &serde_json::json!({"panel": "tools", "edge": "left"})).unwrap();
    old.run_steps(3);
    assert_eq!(pdfcraft_ui_egui::side_panels::state(old.state())["tools_side"], "left", "the old layout has Tools on the left");
    let saved = old.state().settings_snapshot();
    let h = harness(move |app| app.apply_settings(&saved));
    let state = pdfcraft_ui_egui::side_panels::state(h.state());
    assert_eq!(state["tools_side"], "right", "{state}");
    assert_eq!(state["panels_swapped"], false, "{state}");
}

/// KaeKrub (KAE.79): launched on Home, the panels come back at the next launch as wide as they were, not at a width
/// Home fitted to its own list, which cut the tools' labels.
#[test]
fn a_launch_on_home_keeps_the_panels_width_for_the_next_one() {
    let mut first = Harness::builder().with_size(egui::vec2(WIDTH, 900.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::control::new_app();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        // As the desktop and web apps launch.
        app.show_startup_panels();
        app
    });
    first.run_steps(6);
    let saved = first.state().settings_snapshot();
    let bookmarks = |app: &mut PdfCraftApp| app.set_option(&egui::Context::default(), "panel", "bookmarks").unwrap();
    let fresh = panel_widths(&harness(bookmarks));
    let next = panel_widths(&harness(move |app| {
        app.apply_settings(&saved);
        bookmarks(app);
    }));
    assert_eq!(next, fresh);
}

/// KaeKrub (KAE.79): a window too small for both panels narrows them alike, and gives the width back when it grows.
#[test]
fn a_small_window_narrows_both_panels_alike() {
    use craft::behavior::dock::{Action, Permissions};
    use pdfcraft_ui_egui::side_panels::PanelId;
    let mut h = harness(|app| app.set_option(&egui::Context::default(), "panel", "bookmarks").unwrap());
    std::sync::Arc::make_mut(&mut h.state_mut().dock).apply(Action::resize_column(PanelId::Tools, 600.0), false, |_| Permissions::ALL).unwrap();
    h.run_steps(4);
    let (wide, _) = panel_widths(&h);
    // Narrower still, the navigation panel gives way to the page.
    h.set_size(egui::vec2(1100.0, 900.0));
    h.run_steps(6);
    let (navigation, tools) = panel_widths(&h);
    assert!((navigation - tools).abs() <= 2.0 && tools < wide, "navigation {navigation}, Tools {tools}, before {wide}");
    h.set_size(egui::vec2(WIDTH, 900.0));
    h.run_steps(6);
    let (navigation, tools) = panel_widths(&h);
    assert!((navigation - wide).abs() <= 2.0 && (tools - wide).abs() <= 2.0, "navigation {navigation}, Tools {tools}, before {wide}");
}
