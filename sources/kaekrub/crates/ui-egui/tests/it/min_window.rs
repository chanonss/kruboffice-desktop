//! The smallest window (#1913): at `MIN_WINDOW_SIZE` the mode bar keeps the menus, the modes and
//! the command search reachable and inside the window, instead of hiding them under each other.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::{MIN_WINDOW_SIZE, PdfCraftApp};

/// KaeKrub: with a document open, as the start page has no ribbon and no Tools panel.
fn harness(size: egui::Vec2) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(size).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app.open_bytes(&egui::Context::default(), "small.pdf", None, fixture(1)).unwrap();
            app
        }
    });
    h.run_steps(8);
    h
}

/// KaeKrub: the All tools heading, after its icon, starts where its first tile does.
#[test]
fn the_all_tools_heading_aligns_with_its_list() {
    use egui_kittest::kittest::NodeT as _;
    let h = harness(egui::vec2(1400.0, 900.0));
    let panel = h.get_by_role_and_label(Role::TabPanel, "All tools").rect();
    let title = h.get_by_role_and_label(Role::Label, "All tools").rect();
    let first = h
        .query_all_by_role(Role::Button)
        .filter(|n| panel.contains(n.rect().center()) && n.rect().top() > title.bottom() && n.accesskit_node().label().is_some())
        .map(|n| n.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())))
        .expect("the first tile");
    assert!(title.left() > panel.left(), "the heading touches the panel edge: {title:?}, {panel:?}");
    assert!((panel.right() - panel.left() - first.width()) > 0.0 && first.left() > panel.left(), "{first:?} in {panel:?}");
    let icon = title.left() - first.left();
    assert!((0.0..=30.0).contains(&icon), "the heading and tiles have different insets: {title:?}, {first:?}");
}

/// KaeKrub: at the smallest window the title bar keeps File, the ribbon's shown tab and its buttons on the window and
/// clear of each other, and the command search stays reachable (production's mode bar kept its menus, modes and search).
#[test]
fn at_the_minimum_width_the_menus_the_modes_and_search_stay_reachable() {
    use egui_kittest::kittest::NodeT as _;
    let h = harness(egui::vec2(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]));
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]));
    let file = h.get_by_role_and_label(Role::Button, "File").rect();
    assert!(window.contains_rect(file), "File is inside the window: {file:?}");
    let shown = h
        .query_all_by_role(Role::Tab)
        .find(|n| n.accesskit_node().is_selected() == Some(true) && n.rect().bottom() < 45.0)
        .expect("the ribbon's shown tab")
        .rect();
    assert!(window.contains_rect(shown), "the shown tab is inside the window: {shown:?}");
    for tab in h.query_all_by_role(Role::Tab).filter(|n| n.rect().bottom() < 45.0) {
        assert!(!file.intersects(tab.rect().shrink(1.0)), "{:?} lies under File", tab.accesskit_node().label());
    }
    // No tab's text shows over the bar's buttons after the tabs: the tabs keep to their room.
    let buttons: Vec<egui::Rect> = h
        .query_all_by_role(Role::Button)
        .filter(|n| {
            n.rect().bottom() < 45.0
                && n.accesskit_node()
                    .label()
                    .is_some_and(|l| ["Tools panel", "Keyboard shortcuts", "Display theme", "Preferences…"].iter().any(|b| l.starts_with(b)))
        })
        .map(|n| n.rect())
        .collect();
    assert!(!buttons.is_empty());
    for clipped in &h.output().shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            let shown = clipped.clip_rect.intersect(text.visual_bounding_rect());
            for button in &buttons {
                assert!(!shown.intersects(*button), "text {:?} shows over a button of the bar at {button:?}", text.galley.text());
            }
        }
    }
    // The bar's Tools panel button takes its click, not a tab under it.
    let tools = h.get_by_role_and_label(Role::Button, "Tools panel").rect();
    assert!(window.contains_rect(tools), "Tools panel is inside the window: {tools:?}");
    let open = h.state().left_open();
    let mut h = h;
    h.hover_at(tools.center());
    h.run_steps(1);
    h.drag_at(tools.center());
    h.run_steps(1);
    h.drop_at(tools.center());
    h.run_steps(4);
    assert_ne!(h.state().left_open(), open, "the click reached Tools panel");
    assert!(
        h.query_all_by_role(Role::Tab)
            .any(|n| n.accesskit_node().is_selected() == Some(true) && n.accesskit_node().label().is_some_and(|l| l.starts_with("1 "))),
        "the shown tab stays Home"
    ); // The ribbon's row scrolls sideways to its command search.
    h.get_by_label("Find tools and commands…").scroll_to_me();
    h.run_steps(4);
    let search = h.get_by_label("Find tools and commands…").rect();
    assert!(window.expand(1.0).contains_rect(search), "the ribbon scrolls to the command search: {search:?}");
}

fn fixture(n: usize) -> Vec<u8> {
    let mut objs: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} /MediaBox [0 0 200 300] >>", kids.join(" ")));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for i in 0..n {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>", 5 + 2 * i));
        let body = format!("BT /F1 24 Tf 20 150 Td (Page {}) Tj ET", i + 1);
        objs.push(format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()));
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn protected(user: &str, owner: &str, permissions: i32) -> Vec<u8> {
    protected_with(pdfcraft_cos::Algorithm::Aes256, user, owner, permissions)
}

fn protected_with(algorithm: pdfcraft_cos::Algorithm, user: &str, owner: &str, permissions: i32) -> Vec<u8> {
    let mut doc = pdfcraft_cos::Document::open(std::sync::Arc::new(fixture(2))).unwrap();
    doc.set_encryption(&pdfcraft_cos::NewEncryption {
        algorithm,
        user_password: user,
        owner_password: owner,
        permissions,
        encrypt_metadata: true,
        seed: [4; 32],
    })
    .unwrap();
    pdfcraft_cos::write_full(&doc, &Default::default()).unwrap()
}

#[test]
fn word_count_refusal_hides_options_when_copying_is_forbidden() {
    let mut h = harness(egui::vec2(1200.0, 900.0));
    let ctx = h.ctx.clone();
    h.state_mut().open_bytes(&ctx, "locked.pdf", None, protected("", "owner", 0b0100)).unwrap();
    h.state_mut().run_command(&ctx, "file.word_count");
    h.run_steps(4);
    assert!(h.query_by_label("Current page only").is_none(), "options are unavailable when copying is forbidden");
    assert!(h.query_by_label_contains("security settings don't allow copying").is_some(), "the refusal explains why");
}

/// A narrow window: the stacked notice bar keeps both buttons inside the window and apart.
#[test]
fn the_stacked_notice_keeps_its_buttons_in_view() {
    fn message_rect(shape: &egui::Shape) -> Option<egui::Rect> {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().find_map(message_rect),
            egui::Shape::Text(text) if text.galley.text().starts_with("This document is secured") => {
                Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
            }
            _ => None,
        }
    }
    let mut h = Harness::builder().with_size(egui::vec2(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1])).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = crate::control::new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            app.open_bytes(&egui::Context::default(), "locked.pdf", None, protected("", "owner", 0b0100)).unwrap();
            app
        }
    });
    h.run_steps(8);
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]));
    let msg = h.output().shapes.iter().find_map(|shape| message_rect(&shape.shape)).expect("the notice message is painted");
    let (unlock, settings) = (h.get_by_label("Unlock…").rect(), h.get_by_label("Security settings").rect());
    for (name, r) in [("unlock", unlock), ("settings", settings)] {
        assert!(window.contains_rect(r), "{name} stays inside the window: {r:?}");
        assert!(r.left() >= msg.left() - 30.0, "{name} is not cut off at the bar's left edge: {r:?} vs {msg:?}");
        assert!(r.top() >= msg.bottom() - 0.5 || r.bottom() <= msg.top() + 0.5, "{name} does not cover the message");
    }
    assert!(!unlock.intersects(settings), "the buttons do not overlap: {unlock:?} {settings:?}");
}
