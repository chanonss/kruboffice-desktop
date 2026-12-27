//! The Text pane as a person uses it: its fields show what the selection has, and its controls run
//! this app's commands.
#![allow(clippy::unwrap_used)]

use deckcraft_engine::Session;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::{Services, SlideApp};

/// The app with one text box (selected when `select`) and the Text pane open at `page`.
fn harness(select: bool, page: usize) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("insert.textBox", &json!({"rect": [40, 40, 400, 80], "text": "Hello pane"})).unwrap();
    if !select {
        s.execute("edit.deselect", &json!({})).unwrap();
    }
    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        SlideApp::new(s, Services::default()),
    );
    let ctx = h.ctx.clone();
    super::open_side_pane(h.state_mut(), &ctx, super::TEXT_PANE, page);
    h.run_steps(3);
    h
}

fn state(h: &mut Harness<'_, SlideApp>) -> Value {
    h.state_mut().session.execute("format.state", &json!({})).unwrap()
}

/// What the field called `name` in the pane (not the ribbon's box of the same name) shows.
fn shown(h: &Harness<'_, SlideApp>, name: &str) -> String {
    let all: Vec<_> = h.query_all_by_role_and_label(Role::ComboBox, name).collect();
    all.iter().max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).and_then(|n| n.value()).unwrap_or_default()
}

/// Clicks the pane's own button called `name`.
fn press(h: &mut Harness<'_, SlideApp>, name: &str) {
    let all: Vec<_> = h.query_all_by_role_and_label(Role::Button, name).collect();
    all.iter().max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(3);
}

#[test]
fn the_fields_show_what_the_selection_has() {
    let mut h = harness(true, 1);
    assert_eq!(
        (shown(&h, "Line Spacing"), shown(&h, "Columns"), shown(&h, "Text Direction")),
        ("1.0".into(), "1 Column".into(), "Horizontal".into())
    );
    for (id, p) in [
        ("format.lineSpacing", json!({"lines": 1.5})),
        ("format.columns", json!({"count": 2, "spacing": 18})),
        ("format.direction", json!({"dir": "stacked"})),
        ("format.color", json!({"color": "#FF0000"})),
        ("format.size", json!({"size": 28})),
    ] {
        h.state_mut().run(id, p).unwrap();
    }
    h.run_steps(3);
    assert_eq!((shown(&h, "Line Spacing"), shown(&h, "Columns"), shown(&h, "Text Direction")), ("1.5".into(), "2 Columns".into(), "Stacked".into()));
    let ctx = h.ctx.clone();
    super::open_side_pane(h.state_mut(), &ctx, super::TEXT_PANE, 0);
    h.run_steps(3);
    assert_eq!((shown(&h, "Font Size"), shown(&h, "Font Color"), shown(&h, "Text Highlight Color")), ("28".into(), "Red".into(), "None".into()));
}

#[test]
fn the_controls_run_the_commands() {
    let mut h = harness(true, 0);
    press(&mut h, "Bold");
    assert_eq!(state(&mut h)["bold"], true);
    let ctx = h.ctx.clone();
    super::open_side_pane(h.state_mut(), &ctx, super::TEXT_PANE, 1);
    h.run_steps(3);
    press(&mut h, "Thai Distribution");
    press(&mut h, "Bottom");
    let st = state(&mut h);
    assert_eq!((&st["align"], &st["anchor"]), (&json!("thaiDist"), &json!("b")));
    press(&mut h, "Tabs…");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("tabs"));
}

#[test]
fn with_nothing_selected_only_replace_fonts_works() {
    let mut h = harness(false, 0);
    assert!(h.query_by_label("Select text or a text box first").is_some());
    assert_eq!((shown(&h, "Font"), shown(&h, "Font Color")), ("–".into(), "–".into()));
    press(&mut h, "Font…");
    assert!(h.state().dialog.is_none());
    press(&mut h, "Replace Fonts…");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("replaceFonts"));
}
