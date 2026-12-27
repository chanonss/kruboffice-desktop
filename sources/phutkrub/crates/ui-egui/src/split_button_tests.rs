//! Split controls on real ribbon callers: a dropdown-only control must not expose a dead named
//! half, while Group and Rotate keep a real main action beside their options arrow.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::ShapeId;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

/// Two rectangles selected on a blank slide, so all the arrange controls are enabled.
fn harness(tab: &str) -> (Harness<'static, SlideApp>, [ShapeId; 2]) {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let mut ids = [ShapeId(0); 2];
    for (i, x) in [100.0, 300.0].iter().enumerate() {
        let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [x, 100.0, 80.0, 60.0]})).unwrap();
        ids[i] = ShapeId(r["id"].as_u64().unwrap() as u32);
    }
    s.execute("selection.select", &json!({"ids": [ids[0].0, ids[1].0]})).unwrap();
    // "Shape Format" is the Shape pane now (the View tab shows no shape controls of its own);
    // for "Home" the Shape pane is closed, so each control named here is the ribbon's.
    let in_pane = tab == "Shape Format";
    let mut app = SlideApp::new(s, Services::default());
    app.ui.tab = if in_pane { "View".into() } else { tab.into() };
    let mut h = Harness::builder().with_size(egui::vec2(1800.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    if !in_pane {
        crate::panes::close_object_pane(&h.ctx, "shape");
    }
    h.run_steps(3);
    (h, ids)
}

/// Click the accessible button or chevron with the given name and run three harness steps.
fn click(h: &mut Harness<'static, SlideApp>, name: &str) {
    // A control low in the Shape pane is scrolled into view first; the scroll glides.
    h.get_by_role_and_label(Role::Button, name).scroll_to_me();
    h.run_steps(12);
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(3);
}

/// Click each named half, see the same menu, toggle it closed from that same half, then repeat on
/// the other half. The old callers wired only one half, so one full click produced no menu.
fn both_halves_open_same_menu(tab: &str, name: &str, item: &str) {
    let (mut h, _) = harness(tab);
    for half in [name.to_string(), format!("{name} options")] {
        assert!(h.query_by_label(item).is_none(), "{tab}: the {half} menu starts closed");
        click(&mut h, &half);
        assert!(h.query_by_label(item).is_some(), "{tab}: clicking {half} opens the shared menu");
        click(&mut h, &half);
        assert!(h.query_by_label(item).is_none(), "{tab}: clicking {half} again closes the same menu");
    }
}

/// Both the Home Layout label and chevron open and toggle the same layout menu.
#[test]
fn home_layout_opens_the_layout_menu_from_its_label_and_arrow() {
    both_halves_open_same_menu("Home", "Layout", "Title Slide");
}

/// Keyboard entry must recognize either named half as the menu's origin. In particular, Up
/// enters at the last item rather than letting spatial focus navigation escape into the ribbon.
#[test]
fn home_section_menu_enters_wraps_and_closes_from_either_keyboard_trigger() {
    let (mut h, _) = harness("Home");
    // Section is in the Slides side panel now (owner, 2026-12-06): one button opens its menu.
    let ctx = h.ctx.clone();
    crate::ribbon::open_side_pane(h.state_mut(), &ctx, crate::ribbon::SLIDES_PANE, 0);
    h.run_steps(3);
    for trigger in ["Section"] {
        for (entry, first, wrapped) in
            [(egui::Key::ArrowUp, "Remove All Sections", "Add Section"), (egui::Key::ArrowDown, "Add Section", "Remove All Sections")]
        {
            h.get_by_role_and_label(Role::Button, trigger).focus();
            h.run_steps(1);
            assert!(h.get_by_role_and_label(Role::Button, trigger).is_focused(), "{trigger}: the named half has focus");
            h.key_press(egui::Key::Enter);
            h.run_steps(3);
            assert!(h.query_by_role_and_label(Role::Button, "Add Section").is_some(), "{trigger}: Enter opens the menu");

            h.key_press(entry);
            h.run_steps(2);
            assert!(h.get_by_role_and_label(Role::Button, first).is_focused(), "{trigger}: {entry:?} enters the menu");
            // The opposite direction wraps at the edge, then the entry direction wraps back.
            h.key_press(if entry == egui::Key::ArrowUp { egui::Key::ArrowDown } else { egui::Key::ArrowUp });
            h.run_steps(2);
            assert!(h.get_by_role_and_label(Role::Button, wrapped).is_focused(), "{trigger}: focus wraps inside the menu");
            h.key_press(entry);
            h.run_steps(2);
            assert!(h.get_by_role_and_label(Role::Button, first).is_focused(), "{trigger}: focus wraps back");

            h.key_press(egui::Key::Escape);
            h.run_steps(3);
            assert!(h.query_by_role_and_label(Role::Button, "Add Section").is_none(), "{trigger}: Escape closes the menu");
        }
    }
}

/// What Shape Effects' menu held is on the Shape pane's Effects: a shadow and a reflection at one
/// click, and the bevels in a list (3-D Format, folded at first).
#[test]
fn the_effects_menu_is_the_shape_panes_effects_now() {
    use crate::panels::pane_tools::{choose, chosen, click as click_in_pane};
    let (mut h, ids) = harness("Shape Format");
    crate::panels::show_shape_tab(&h.ctx, krub_icons::shape_pane::Tab::Effects);
    h.run_steps(3);
    let effects = |h: &Harness<'static, SlideApp>| h.state().session.active().unwrap().shape(ids[0]).unwrap().effects.clone().unwrap_or_default();
    click_in_pane(&mut h, Role::Button, "Centered shadow");
    assert!(effects(&h).outer_shadow.is_some());
    click_in_pane(&mut h, Role::Button, "Half");
    assert!(effects(&h).reflection.is_some());
    assert!(h.query_by_role_and_label(Role::ComboBox, "Top bevel").is_none(), "3-D Format starts folded");
    crate::panels::pane_tools::fold(&mut h, "3-D Format");
    choose(&mut h, "Top bevel", "Circle");
    assert!(effects(&h).raw3d.is_some());
    assert_eq!(chosen(&h, "Top bevel").as_deref(), Some("Circle"));
    click_in_pane(&mut h, Role::Button, "Reset Effects");
    let fx = effects(&h);
    assert!(fx.outer_shadow.is_none() && fx.reflection.is_none() && fx.raw3d.is_none(), "{fx:?}");
}

/// Text Fill on the Shape pane's Text sub-panel opens its colour menu, and closes it again.
#[test]
fn the_shape_panes_text_fill_opens_its_colour_menu() {
    let (mut h, _) = harness("Shape Format");
    crate::panels::show_shape_tab(&h.ctx, krub_icons::shape_pane::Tab::Text);
    h.run_steps(3);
    let menu = "More Colors… #";
    assert!(h.query_by_label(menu).is_none(), "the menu starts closed");
    for open in [true, false] {
        h.get_by_role_and_label(Role::ComboBox, "Text Fill").click();
        h.run_steps(3);
        assert_eq!(h.query_by_label(menu).is_some(), open);
    }
}
