//! Home › Find (Ctrl+F): "Find what:" has the keyboard as soon as the dialog opens (#951).

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

#[test]
fn ctrl_f_puts_the_caret_in_find_what() {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("insert.textBox", &json!({"rect": [40, 40, 400, 80], "text": "Hello there"})).unwrap();
    s.execute("text.exit", &json!({})).unwrap();
    s.doc_mut().unwrap().selection.shapes.clear();
    let app = SlideApp::new(s, Services::default());
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_steps(3);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("find"));
    // Typing right away goes into the field, without clicking it first.
    h.event(egui::Event::Text("there".into()));
    h.run_steps(3);
    let typed = h.state().dialog.as_ref().and_then(|d| d.fields.get("text").cloned());
    assert_eq!(typed.as_deref(), Some("there"));
    // Enter finds it.
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let status = h.state().dialog.as_ref().and_then(|d| d.fields.get("status").cloned());
    assert!(status.as_deref().is_some_and(|m| m.starts_with("Match 1 of 1")), "Enter didn't find the text: {status:?}");
    // The keyboard stays in the field afterwards: more typing adds to it.
    h.event(egui::Event::Text("!".into()));
    h.run_steps(3);
    let typed = h.state().dialog.as_ref().and_then(|d| d.fields.get("text").cloned());
    assert_eq!(typed.as_deref(), Some("there!"));
}

fn harness_with(texts: &[(&str, [f64; 4])]) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    for (text, rect) in texts {
        s.execute("insert.textBox", &json!({"rect": rect, "text": text})).unwrap();
        s.execute("text.exit", &json!({})).unwrap();
    }
    s.doc_mut().unwrap().selection.shapes.clear();
    let app = SlideApp::new(s, Services::default());
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

fn find(h: &mut Harness<'static, SlideApp>, what: &str) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_steps(3);
    h.event(egui::Event::Text(what.into()));
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
}

fn dialog_rect(h: &Harness<'static, SlideApp>) -> egui::Rect {
    let id = egui::Id::unique(("dialog", "find".to_string()));
    h.ctx.memory(|m| m.area_rect(id)).expect("Find and Replace is open")
}

#[test]
fn the_matches_on_the_slide_are_shaded_and_the_dialog_keeps_off_the_current_one() {
    // Text under where the dialog opens (the window's top right) and in the middle.
    let mut h = harness_with(&[("aurora one", [700.0, 30.0, 240.0, 60.0]), ("aurora two", [300.0, 300.0, 300.0, 60.0])]);
    find(&mut h, "aurora");
    let (cur, hit) = h.state().find_hits.current.clone().expect("the current match is shaded on the slide");
    assert_eq!(h.state().dialog.as_ref().and_then(|d| d.fields.get("cur")), Some(&cur));
    assert!(!dialog_rect(&h).intersects(hit), "the dialog covers the match it found: {:?} over {hit:?}", dialog_rect(&h));
    // Find Next moves the orange shade to the other match; the yellow ones stay on.
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    let (cur2, hit2) = h.state().find_hits.current.clone().expect("the next match is shaded");
    assert_ne!(cur, cur2);
    assert!(!dialog_rect(&h).intersects(hit2));
    // Closing the dialog takes the shading away.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().dialog.is_none());
    assert!(h.state().find_hits.current.is_none());
}

#[test]
fn find_and_replace_opens_at_the_side_and_can_be_dragged() {
    let mut h = harness_with(&[("Hello", [40.0, 40.0, 200.0, 60.0])]);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_steps(4);
    let r = dialog_rect(&h);
    assert!(r.center().x > 700.0, "it opens over the middle of the slide: {r:?}");
    // Drag it by its title bar.
    let grab = egui::pos2(r.center().x, r.top() + 12.0);
    h.event(egui::Event::PointerMoved(grab));
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: grab, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(1);
    for i in 1..=10 {
        h.event(egui::Event::PointerMoved(grab + egui::vec2(-30.0 * i as f32, 20.0 * i as f32)));
        h.run_steps(1);
    }
    let to = grab + egui::vec2(-300.0, 200.0);
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    let moved = dialog_rect(&h);
    assert!((moved.left() - (r.left() - 300.0)).abs() < 2.0 && (moved.top() - (r.top() + 200.0)).abs() < 2.0, "{r:?} → {moved:?}");
}

#[test]
fn the_dialog_dodges_below_above_or_beside_a_match() {
    use crate::dialogs::find::dodge;
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 800.0));
    let win = egui::Rect::from_min_size(egui::pos2(600.0, 100.0), egui::vec2(360.0, 200.0));
    // Room below.
    let hit = egui::Rect::from_min_size(egui::pos2(650.0, 150.0), egui::vec2(40.0, 20.0));
    assert_eq!(dodge(screen, win, hit), egui::pos2(600.0, 186.0));
    // Low on the screen: above.
    let hit = egui::Rect::from_min_size(egui::pos2(650.0, 700.0), egui::vec2(40.0, 20.0));
    assert_eq!(dodge(screen, win, hit), egui::pos2(600.0, 484.0));
    // A tall dialog on a short screen: beside it.
    let win = egui::Rect::from_min_size(egui::pos2(600.0, 0.0), egui::vec2(360.0, 700.0));
    let hit = egui::Rect::from_min_size(egui::pos2(650.0, 380.0), egui::vec2(40.0, 20.0));
    assert_eq!(dodge(screen, win, hit), egui::pos2(274.0, 0.0));
}

#[test]
fn replace_all_skips_exception_words_and_suggests_them() {
    // REPLEX.1 (feedback row 46): replacing ข้า with ฉัน must leave ข้าพเจ้า and ข้าว whole.
    let mut h = harness_with(&[("ข้าพเจ้าขอรับรองว่า ข้า กินข้าวแล้ว ข้าจะไปตลาด", [40.0, 40.0, 700.0, 60.0])]);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_steps(3);
    if let Some(d) = h.state_mut().dialog.as_mut() {
        for (k, v) in [("replace", "1"), ("text", "ข้า"), ("with", "ฉัน"), ("except", "ข้าพเจ้า")] {
            d.fields.insert(k.into(), v.into());
        }
    }
    h.run_steps(4);
    // The words of the presentation that contain ข้า: ข้าว is offered, ข้าพเจ้า is already in.
    h.get_by_label("+ Except").click();
    h.run_steps(3);
    let except = h.state().dialog.as_ref().map(crate::dialogs::find::except_list).unwrap_or_default();
    assert_eq!(except, vec!["ข้าพเจ้า".to_string(), "ข้าว".to_string()]);
    if let Ok(path) = std::env::var("PHUT_FIND_SHOT") {
        h.run_steps(2);
        if let Ok(img) = h.render() {
            let _ = img.save(path);
        }
    }
    h.get_by_label("Replace All").click();
    h.run_steps(3);
    let doc = &h.state().session.doc().unwrap().doc;
    let text = doc
        .slides
        .iter()
        .flat_map(|sl| sl.shapes.iter())
        .filter_map(|s| s.text.as_ref()?.paragraphs.first().map(|p| p.text()))
        .find(|t| t.contains("ข้า"))
        .unwrap();
    assert_eq!(text, "ข้าพเจ้าขอรับรองว่า ฉัน กินข้าวแล้ว ฉันจะไปตลาด");
    let status = h.state().dialog.as_ref().and_then(|d| d.fields.get("status").cloned()).unwrap_or_default();
    assert!(status.contains("skipped 2"), "{status}");
}
