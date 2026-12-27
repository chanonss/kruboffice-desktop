//! The Diagram pane's text driven like a person would: type in a line, Enter for a new line, Tab
//! to demote.

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::{Services, SlideApp};

fn levels(h: &Harness<'_, SlideApp>) -> Vec<(String, u8)> {
    let st = h.state().session.active().unwrap();
    let (_, d) = deckcraft_engine::cmd::smartart::selected(st).unwrap();
    d.nodes.into_iter().map(|n| (n.text, n.level)).collect()
}

fn line<'a>(h: &'a Harness<'_, SlideApp>, v: &'a str) -> egui_kittest::Node<'a> {
    h.get_all_by_value(v).find(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput).unwrap()
}

#[test]
fn text_pane_types_adds_and_demotes() {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("insert.smartArt", &json!({"kind": "list", "items": ["Plan", "Build"]})).unwrap();
    let mut app = SlideApp::new(s, Services::default());
    app.ui.pane = Some("smartart".into());
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    assert!(h.query_by_label("Items").is_some(), "the Diagram pane is open at its text");

    line(&h, "Build").click();
    h.run_steps(2);
    h.key_press(egui::Key::End);
    line(&h, "Build").type_text(" it");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(levels(&h), [("Plan".into(), 0), ("Build it".into(), 0), (String::new(), 0)]);

    // The new line has the focus: type, then Tab demotes it under "Build it".
    h.event(egui::Event::Text("Test".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(4);
    assert_eq!(levels(&h), [("Plan".into(), 0), ("Build it".into(), 0), ("Test".into(), 1)]);
}

#[test]
fn home_convert_to_smartart_gallery_converts_the_text() {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("insert.textBox", &json!({"text": "Goals\nRevenue\nGrowth"})).unwrap();
    let app = SlideApp::new(s, Services::default());
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    // Convert to Diagram is on the Text panel's Paragraph page (owner, 2026-12-06).
    let ctx = h.ctx.clone();
    crate::ribbon::open_side_pane(h.state_mut(), &ctx, crate::ribbon::TEXT_PANE, 1);
    h.run_steps(3);
    h.get_by_label("Convert to Diagram").click();
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Basic Block List").click();
    h.run_steps(3);
    let st = h.state().session.active().unwrap();
    let (_, d) = deckcraft_engine::cmd::smartart::selected(st).expect("the text became a Diagram graphic");
    assert_eq!(d.kind, "blockList");
    assert_eq!(d.nodes.len(), 3);
}

#[test]
fn layout_gallery_shows_cached_pictures_and_previews_on_hover() {
    let _gpu = crate::gpu_lock::gpu_lock();
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("insert.smartArt", &json!({"kind": "process", "items": ["Plan", "Build", "Ship"]})).unwrap();
    let app = SlideApp::new(s, Services::default());
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h.get_by_label("More Layouts").click();
    h.run_steps(3);
    let first = h.state().textures.smartart_cached();
    assert!(first >= deckcraft_engine::cmd::smartart::LAYOUTS.len().min(8), "gallery pictures were drawn: {first}");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Vertical Box List").hover();
    h.run_steps(3);
    if let Ok(path) = std::env::var("SMARTART_GALLERY_PNG") {
        h.render().expect("render").save(path).unwrap();
    }
    let hovered = h.state().textures.smartart_cached();
    assert!(hovered > first, "hovering drew a preview of the graphic's own outline");
    h.run_steps(3);
    assert_eq!(h.state().textures.smartart_cached(), hovered, "pictures are cached, not redrawn every frame");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Vertical Box List").click();
    h.run_steps(3);
    let st = h.state().session.active().unwrap();
    assert_eq!(deckcraft_engine::cmd::smartart::selected(st).unwrap().1.kind, "verticalBoxList");
}

fn window(app: SlideApp) -> Harness<'static, SlideApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn with_diagram(kind: &str, items: &[&str]) -> SlideApp {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("insert.smartArt", &json!({"kind": kind, "items": items})).unwrap();
    SlideApp::new(s, Services::default())
}

fn press(h: &mut Harness<'_, SlideApp>, label: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label).click();
    h.run_steps(4);
}

#[test]
fn a_new_diagram_opens_on_its_text_with_the_first_line_ready() {
    let mut app = SlideApp::new(Session::with_new(), Services::default());
    app.run("app.dialog", json!({"id": "smartart"})).unwrap();
    let mut h = window(app);
    press(&mut h, "OK");
    h.run_steps(4);
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("obj:smartart"));
    let first = levels(&h)[0].0.clone();
    assert!(line(&h, &first).accesskit_node().is_focused(), "the first line has the keyboard");
    h.event(egui::Event::Text("Goal ".into()));
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(levels(&h)[0].0.contains("Goal "), "{:?}", levels(&h));
}

#[test]
fn keys_and_buttons_move_and_remove_the_lines() {
    let mut app = with_diagram("list", &["Plan", "Build", "Ship"]);
    app.ui.pane = Some("smartart".into());
    let mut h = window(app);
    line(&h, "Build").click();
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(4);
    assert_eq!(levels(&h)[1], ("Build".into(), 1));
    assert!(line(&h, "Build").accesskit_node().is_focused(), "the keyboard stays in the line");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    h.run_steps(4);
    assert_eq!(levels(&h)[1], ("Build".into(), 0));
    press(&mut h, "Demote");
    assert_eq!(levels(&h)[1], ("Build".into(), 1));
    press(&mut h, "Promote");
    assert_eq!(levels(&h)[1], ("Build".into(), 0));
    // A new, empty line goes away again with Backspace.
    press(&mut h, "Add");
    assert_eq!(levels(&h).len(), 4);
    h.key_press(egui::Key::Backspace);
    h.run_steps(4);
    assert_eq!(levels(&h).len(), 3);
    line(&h, "Ship").click();
    h.run_steps(2);
    press(&mut h, "Remove");
    assert_eq!(levels(&h).into_iter().map(|l| l.0).collect::<Vec<_>>(), ["Plan", "Build"]);
    // Where the new shape goes.
    line(&h, "Plan").click();
    h.run_steps(2);
    press(&mut h, "Add Shape");
    press(&mut h, "Add Shape Before");
    assert_eq!(levels(&h).into_iter().map(|l| l.0).collect::<Vec<_>>(), ["", "Plan", "Build"]);
}

#[test]
fn typing_a_line_is_one_undo_step() {
    let mut app = with_diagram("list", &["Plan", "Build"]);
    app.ui.pane = Some("smartart".into());
    let mut h = window(app);
    let undo = |h: &Harness<'_, SlideApp>| h.state().session.active().unwrap().history.undo.len();
    let before = undo(&h);
    line(&h, "Plan").click();
    h.run_steps(2);
    for t in ["a", "b", "c"] {
        h.event(egui::Event::Text(t.into()));
        h.run_steps(2);
    }
    line(&h, "Build").click();
    h.run_steps(3);
    assert_eq!(undo(&h), before + 1);
}

#[test]
fn layout_and_style_changes_the_diagram() {
    let ctx_tab = |h: &Harness<'_, SlideApp>| krub_icons::diagram_pane::set_tab(&h.ctx, krub_icons::diagram_pane::Tab::Layout);
    let mut h = window(with_diagram("pictureList", &["Plan", "Build"]));
    ctx_tab(&h);
    h.run_steps(4);
    let look = |h: &Harness<'_, SlideApp>| {
        let d = deckcraft_engine::cmd::smartart::selected(h.state().session.active().unwrap()).unwrap().1;
        (d.kind, d.style, d.colors)
    };
    press(&mut h, "Cartoon");
    assert_eq!(look(&h).1, "cartoon");
    press(&mut h, "More Colors");
    press(&mut h, "Gradient Range - Accent 3");
    assert_eq!(look(&h).2, "accent3Grad");
    press(&mut h, "Basic Block List");
    assert_eq!(look(&h).0, "blockList");
    for name in ["Lock", "Alt Text"] {
        assert!(h.query_all_by_label_contains(name).next().is_some(), "{name}");
    }
    press(&mut h, "Convert to Shapes");
    assert!(deckcraft_engine::cmd::smartart::selected(h.state().session.active().unwrap()).is_none());
}

#[test]
fn a_picture_diagram_takes_pictures_from_its_text() {
    let mut app = with_diagram("pictureList", &["Plan"]);
    app.ui.pane = Some("smartart".into());
    let mut h = window(app);
    let insert = |h: &Harness<'_, SlideApp>| h.get_by_role_and_label(egui::accesskit::Role::Button, "Insert Picture").accesskit_node().is_disabled();
    assert!(!insert(&h));
    let id = deckcraft_engine::cmd::smartart::selected(h.state().session.active().unwrap()).unwrap().0.0;
    h.state_mut().run("smartArt.layout", json!({"id": id, "kind": "process"})).unwrap();
    h.run_steps(3);
    assert!(insert(&h), "only a layout with pictures");
}
