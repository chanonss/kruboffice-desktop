//! The Slides pane: its layouts, and Background (the former Format Background pane) with every kind
//! of fill, on the slide and in the master views.

use deckcraft_engine::{Session, Target};
use deckcraft_model::style::PictureMode;
use deckcraft_model::{Background, Fill};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::pane_tools::{boxes, choose, chosen, click, type_in};
use crate::{Services, SlideApp};

/// 1×1 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

fn harness(mut app: SlideApp) -> Harness<'static, SlideApp> {
    app.ui.tab = "Design".into();
    app.ui.pane = Some("background".into());
    let mut h = Harness::builder().with_size(egui::vec2(1800.0, 1100.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

fn picture_mode(h: &Harness<'_, SlideApp>) -> PictureMode {
    match &h.state().session.active().unwrap().doc.slides[0].background {
        Some(Background::Fill { fill: Fill::Picture(pf) }) => pf.mode.clone(),
        other => panic!("expected a picture background, got {other:?}"),
    }
}

#[test]
fn picture_fill_shows_transparency_and_tiling() {
    let mut s = Session::with_new();
    s.execute("design.background", &json!({"picture": PNG, "name": "dot.png"})).unwrap();
    let mut h = harness(SlideApp::new(s, Services::default()));
    assert_eq!(crate::panes::active_pane(&h.ctx), Some("slides"), "the pane that took Format Background over is open");
    assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Picture or texture fill"));
    assert_eq!(boxes(&h, "Transparency").len(), 1);
    h.get_by_label("Tile picture as texture").click();
    h.run_steps(2);
    assert!(matches!(picture_mode(&h), PictureMode::Tile { .. }));
    type_in(&mut h, "Offset X", 0, "12");
    type_in(&mut h, "Offset Y", 0, "-4");
    type_in(&mut h, "Scale X", 0, "50");
    type_in(&mut h, "Scale Y", 0, "200");
    choose(&mut h, "Alignment", "Bottom right");
    choose(&mut h, "Mirror type", "Both");
    let want = PictureMode::Tile { tx: 12.0, ty: -4.0, sx: 0.5, sy: 2.0, flip: "xy".into(), align: "br".into() };
    assert_eq!(picture_mode(&h), want);
    type_in(&mut h, "Transparency", 0, "30");
    match &h.state().session.active().unwrap().doc.slides[0].background {
        Some(Background::Fill { fill: Fill::Picture(pf) }) => assert!(pf.alpha.is_some_and(|a| (a - 0.7).abs() < 1e-9), "{:?}", pf.alpha),
        other => panic!("{other:?}"),
    }
}

#[test]
fn solid_fill_shows_transparency_without_tile_options() {
    let mut s = Session::with_new();
    s.execute("design.background", &json!({"color": "accent1"})).unwrap();
    let h = harness(SlideApp::new(s, Services::default()));
    assert_eq!(boxes(&h, "Transparency").len(), 1);
    assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Solid fill"));
    assert!(h.query_by_label("Tile picture as texture").is_none());
}

#[test]
fn apply_to_all_copies_the_picture() {
    let mut s = Session::with_new();
    s.execute("design.background", &json!({"picture": PNG, "name": "dot.png"})).unwrap();
    s.execute("slide.new", &json!({})).unwrap();
    s.execute("slide.go", &json!({"index": 0})).unwrap();
    let mut h = harness(SlideApp::new(s, Services::default()));
    h.get_by_label("Apply to All").click();
    h.run_steps(2);
    let doc = &h.state().session.active().unwrap().doc;
    assert!(matches!(doc.slides[1].background, Some(Background::Fill { fill: Fill::Picture(_) })));
    assert_eq!(doc.slides[1].background, doc.slides[0].background);
    assert_eq!(doc.masters[0].background, doc.slides[0].background);
}

fn doc<'a>(h: &'a Harness<'_, SlideApp>) -> &'a deckcraft_model::Presentation {
    &h.state().session.active().unwrap().doc
}

fn fill_of(bg: &Option<Background>) -> &'static str {
    match bg {
        None => "none",
        Some(Background::Fill { fill: Fill::Solid { .. } }) => "solid",
        Some(Background::Fill { fill: Fill::Gradient(_) }) => "gradient",
        Some(Background::Fill { fill: Fill::Pattern(_) }) => "pattern",
        Some(_) => "other",
    }
}

#[test]
fn each_kind_of_fill_is_one_pick_and_reset_takes_it_away() {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({})).unwrap();
    s.execute("slide.go", &json!({"index": 0})).unwrap();
    let mut h = harness(SlideApp::new(s, Services::default()));
    assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Follow the layout"));
    let greyed = |h: &Harness<'_, SlideApp>, l: &str| h.get_by_role_and_label(Role::Button, l).accesskit_node().is_disabled();
    assert!(greyed(&h, "Apply to All") && greyed(&h, "Reset Background"));
    for (name, kind) in [("Solid fill", "solid"), ("Gradient fill", "gradient"), ("Pattern fill", "pattern")] {
        let undo = h.state().session.active().unwrap().history.undo.len();
        choose(&mut h, "Fill type", name);
        assert_eq!(fill_of(&doc(&h).slides[0].background), kind);
        assert_eq!(h.state().session.active().unwrap().history.undo.len(), undo + 1, "one undo step");
    }
    assert_eq!(fill_of(&doc(&h).slides[1].background), "none", "only this slide");
    click(&mut h, Role::Button, "Reset Background");
    assert_eq!(fill_of(&doc(&h).slides[0].background), "none");
    click(&mut h, Role::CheckBox, "Hide background graphics");
    assert!(!doc(&h).slides[0].show_master_shapes && doc(&h).slides[1].show_master_shapes);
}

/// In every master view the tab changes what is shown there, never the slide behind it.
#[test]
fn background_works_on_the_master_layout_or_page_shown() {
    for (cmd, params) in
        [("view.slideMaster", json!({"master": 0})), ("view.notesMaster", json!({})), ("view.handoutMaster", json!({})), ("layout", json!({}))]
    {
        let mut s = Session::with_new();
        s.execute("design.background", &json!({"gradient": {"stops": [[0, "accent1"], [1, "accent2"]], "angle": 90}})).unwrap();
        if cmd == "layout" {
            s.execute("view.slideMaster", &json!({"master": 0, "layout": 1})).unwrap();
            assert_eq!(s.active().unwrap().selection.target, Target::Layout { master: 0, layout: 1 });
        } else {
            s.execute(cmd, &params).unwrap();
            if cmd == "view.slideMaster" {
                assert_eq!(s.active().unwrap().selection.target, Target::Master { master: 0 });
            }
        }
        let mut app = SlideApp::new(s, Services::default());
        // As the master tabs' Background Styles button opens it.
        app.run("view.pane", json!({"pane": "background"})).unwrap();
        let mut h = harness(app);
        assert_ne!(chosen(&h, "Fill type").as_deref(), Some("Gradient fill"), "{cmd}: not the slide's");
        choose(&mut h, "Fill type", "Pattern fill");
        assert_eq!(chosen(&h, "Fill type").as_deref(), Some("Pattern fill"), "{cmd}");
        let d = doc(&h);
        assert_eq!(fill_of(&d.slides[0].background), "gradient", "{cmd}: the slide keeps its own");
        let changed = match cmd {
            "view.slideMaster" => &d.masters[0].background,
            "layout" => &d.masters[0].layouts[1].background,
            "view.notesMaster" => &d.notes_master.as_ref().unwrap().background,
            _ => &d.handout_master.as_ref().unwrap().background,
        };
        assert_eq!(fill_of(changed), "pattern", "{cmd}");
        assert!(h.get_by_role_and_label(Role::Button, "Apply to All").accesskit_node().is_disabled(), "{cmd}: only slides have others");
        let hide = h.query_by_role_and_label(Role::CheckBox, "Hide background graphics").is_some();
        assert_eq!(hide, cmd == "layout", "{cmd}");
        if hide {
            click(&mut h, Role::CheckBox, "Hide background graphics");
            assert!(!doc(&h).masters[0].layouts[1].show_master_shapes && doc(&h).slides[0].show_master_shapes);
        }
        click(&mut h, Role::Button, "Reset Background");
        assert_eq!(fill_of(&doc(&h).slides[0].background), "gradient", "{cmd}");
    }
}

#[test]
fn the_layout_tab_changes_the_slides_and_their_layout() {
    let mut h = harness(SlideApp::new(Session::with_new(), Services::default()));
    super::set_slides_tab(&h.ctx, super::SlidesTab::Layout);
    h.run_steps(3);
    click(&mut h, Role::Button, "Duplicate Slide");
    assert_eq!(doc(&h).slides.len(), 2);
    let (name, id) = doc(&h).masters[0].layouts.get(5).map(|l| (l.name.clone(), l.id)).unwrap();
    click(&mut h, Role::Button, &name);
    let at = h.state().session.active().unwrap().selection.slide;
    assert_eq!(doc(&h).slides[at].layout, id);
    click(&mut h, Role::Button, "Hide Slide");
    assert!(doc(&h).slides[at].hidden);
    click(&mut h, Role::Button, "Delete Slide");
    assert_eq!(doc(&h).slides.len(), 1);
    for name in ["New Slide", "Reset", "Section", "Design Ideas", "Themes", "Slide Size"] {
        assert!(h.query_all_by_role_and_label(Role::Button, name).next().is_some(), "{name}");
    }
}
