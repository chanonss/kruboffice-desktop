//! KaeKrub: the side panels that float over the page, and what they hold (GLASS.1).

use crate::support::AppHarness as _;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::{LeftPanel, PdfCraftApp};

const FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >> endobj
trailer << /Root 1 0 R >>
%%EOF";

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::control::new_app();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, FIXTURE.to_vec()).unwrap();
        app
    });
    h.run_steps(6);
    h
}

fn page(h: &Harness<'static, PdfCraftApp>) -> egui::Rect {
    h.state().views[0].page_screen_rect(0).expect("the page is on screen")
}

fn panel(h: &Harness<'static, PdfCraftApp>, title: &str) -> egui::Rect {
    h.get_by_role_and_label(Role::TabPanel, title).rect()
}

#[test]
fn a_page_stands_beside_the_panel_and_a_larger_one_runs_beneath_it() {
    let mut h = harness();
    let tools = panel(&h, "All tools");
    let window = h.ctx.content_rect();
    assert!(tools.right() < window.right() && tools.bottom() < window.bottom(), "a gap around the panel: {tools:?}");
    h.set_option("zoom", "50").unwrap();
    h.run_steps(6);
    assert!((page(&h).center().x - tools.left() / 2.0).abs() < 8.0, "centred in the room beside the panel: {:?}", page(&h));
    h.set_option("zoom", "400").unwrap();
    h.run_steps(6);
    assert!(page(&h).right() > tools.left(), "a page wider than the room runs beneath the panel: {:?}", page(&h));

    // The wheel over the panel is the panel's, the page beneath it stays.
    let before = page(&h);
    h.hover_at(tools.center());
    h.run_steps(2);
    for _ in 0..30 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -5.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(2);
    }
    assert_eq!(page(&h), before, "the wheel over the panel scrolled the page");
}

#[test]
fn a_ribbon_tab_brings_its_panel_and_a_closed_one_stays_closed() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Tab, "4 Comment").click();
    h.run_steps(4);
    assert_eq!(h.state().left, LeftPanel::Tool("comment"));
    h.get_by_role_and_label(Role::Tab, "7 Tools").click();
    h.run_steps(4);
    assert_eq!(h.state().left, LeftPanel::Tool("scan"));

    assert!(h.execute("view.tools_pane"));
    h.run_steps(4);
    h.get_by_role_and_label(Role::Tab, "6 Protect").click();
    h.run_steps(4);
    assert!(!h.state().left_open(), "the user closed the panel");
}

#[test]
fn the_navigation_panel_gives_way_in_a_narrow_window_and_comes_back() {
    let mut h = harness();
    h.set_option("panel", "bookmarks").unwrap();
    h.run_steps(4);
    let shown = |h: &Harness<'static, PdfCraftApp>| crate::support::right(h.state()).is_some();
    h.set_size(egui::vec2(900.0, 900.0));
    h.run_steps(6);
    assert!(!shown(&h), "no room for both panels and the page");
    h.set_size(egui::vec2(1400.0, 900.0));
    h.run_steps(6);
    assert!(shown(&h), "there is room again");
}

#[test]
fn a_section_folds_under_its_heading() {
    let mut h = harness();
    assert!(h.query_by_role_and_label(Role::Button, "Create PDF").is_some());
    h.get_by_role_and_label(Role::Button, "Create and edit").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, "Create PDF").is_none(), "the section is closed");
    h.get_by_role_and_label(Role::Button, "Create and edit").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, "Create PDF").is_some(), "the section is open again");
}

#[test]
fn a_button_with_only_an_icon_is_named_in_the_interface_language() {
    let mut h = harness();
    assert!(h.query_by_label("Rotate pages clockwise").is_some());
    h.set_option("language", "th").unwrap();
    h.run_steps(4);
    let name = pdfcraft_ui_egui::i18n::menu_label("page.rotate", "Rotate pages clockwise");
    // A build without the catalogs has no Thai to show.
    if name != "Rotate pages clockwise" {
        assert!(h.query_by_label(&name).is_some(), "{name}");
        assert!(h.query_by_label("Rotate pages clockwise").is_none());
    }
}
