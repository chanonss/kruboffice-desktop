//! A button and the ∨ beside it are one button to the eye, on every ribbon tab and in the title
//! bar (owner, 2026-12-23): pointing at either half lights one shape behind both.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::{Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use krub_icons::one_button::{Look, PAD, look, margins};
use serde_json::json;

use crate::{Services, SlideApp};

/// A deck with a selected shape, so the text and arrange buttons are on and there is a step to undo.
fn harness() -> Harness<'static, SlideApp> {
    let mut s = deckcraft_engine::Session::with_new();
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [100.0, 100.0, 80.0, 60.0]})).unwrap()["id"].clone();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let mut app = SlideApp::new(s, Services::default());
    app.ui.show_draw_tab = true;
    Harness::builder().with_size(vec2(2400.0, 700.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    )
}

/// Every narrow button right beside another one in the bars at the top: (the button's name, its
/// place, the strip's place).
fn pairs(h: &Harness<'static, SlideApp>) -> Vec<(String, Rect, Rect)> {
    let nodes: Vec<(String, Rect)> = h
        .root()
        .children_recursive()
        .filter_map(|n| {
            let n = n.accesskit_node();
            let b = n.raw_bounds()?;
            let r = Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            (r.max.y < 140.0 && r.height() >= 18.0 && r.height() <= 40.0).then(|| (n.label().unwrap_or_default(), r))
        })
        .collect();
    let mut found = Vec::new();
    for (_, strip) in nodes.iter().filter(|(_, r)| (6.0..=19.0).contains(&r.width())) {
        let beside = |r: &Rect| (-1.0..=4.0).contains(&(strip.min.x - r.max.x)) && (r.center().y - strip.center().y).abs() < 3.0;
        if let Some((name, main)) = nodes.iter().find(|(_, r)| r.width() > 20.0 && beside(r)) {
            found.push((name.clone(), *main, *strip));
        }
    }
    found
}

#[test]
fn a_button_and_its_menu_arrow_look_like_one_button() {
    let mut h = harness();
    let (mut seen, mut apart) = (Vec::new(), Vec::new());
    for tab in crate::ribbon::TABS {
        h.state_mut().ui.tab = tab.to_string();
        h.remove_cursor();
        h.run_steps(4);
        for (name, main, strip) in pairs(&h) {
            for half in [main, strip] {
                h.hover_at(half.center());
                h.run_steps(3);
                match look(&h.output().shapes, main, strip) {
                    Look::One => seen.push(name.clone()),
                    Look::Apart => apart.push(format!("{tab} › {name}")),
                    Look::Unlit => {}
                }
            }
        }
    }
    apart.dedup();
    assert!(apart.is_empty(), "the ∨ is a button of its own: {apart:?}");
    for name in ["Undo", "Paste", "New Slide", "Layout", "Bullets", "Numbering", "Zoom"] {
        assert_eq!(seen.iter().filter(|s| s.starts_with(name)).count() % 2, 0, "{name}: both halves light it");
        assert!(seen.iter().any(|s| s.starts_with(name)), "{name} was looked at: {seen:?}");
    }
}

/// Owner, 2026-12-23: the lit shape is a little wider than the icon and the ∨ in it, the same
/// room at both ends of every such button on the ribbon.
#[test]
fn the_lit_shape_leaves_room_at_both_ends() {
    let mut h = harness();
    let (mut seen, mut tight) = (Vec::new(), Vec::new());
    for tab in crate::ribbon::TABS {
        h.state_mut().ui.tab = tab.to_string();
        h.remove_cursor();
        h.run_steps(4);
        let buttons: Vec<_> = pairs(&h).into_iter().filter(|p| p.1.min.y > 40.0).collect();
        for (name, main, strip) in buttons {
            h.hover_at(main.center());
            h.run_steps(3);
            // A button that is off does not light.
            let Some(room) = margins(&h.output().shapes, main, strip) else { continue };
            println!("{tab} › {name}: {room:?}");
            // The shape is drawn 1 pt inside the button, and a line's soft edge takes some.
            if room.iter().any(|r| *r < PAD - 2.0) {
                tight.push(format!("{tab} › {name}: {room:?}"));
            }
            seen.push(name);
        }
    }
    assert!(tight.is_empty(), "{tight:#?}");
    for name in ["Paste", "New Slide", "Layout", "Text Highlight Color", "Font Color", "Bullets", "Numbering", "Zoom"] {
        assert!(seen.iter().any(|s| s.starts_with(name)), "{name} was measured: {seen:?}");
    }
}

/// The whole Home tab shows in a window 1440 pt wide, without the ribbon's scroll arrows.
#[test]
fn home_fits_a_1440_window() {
    let mut h = harness();
    h.set_size(vec2(1440.0, 700.0));
    h.run_steps(6);
    let names: Vec<String> = h.root().children_recursive().filter_map(|n| n.accesskit_node().label()).collect();
    assert!(names.iter().any(|n| n == "Paste") && !names.iter().any(|n| n == "Scroll ribbon right"), "Home is too wide");
}

/// Presses and lets go of the mouse at `at`.
fn click(h: &mut Harness<'static, SlideApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(3);
}

/// What a click on each half of every button with a ∨ does, on every ribbon tab: (tab, button,
/// the icon opens a menu, the ∨ opens one).
fn clicks() -> Vec<(String, String, bool, bool)> {
    let mut found = Vec::new();
    for tab in crate::ribbon::TABS {
        let mut h = harness();
        h.state_mut().ui.tab = tab.to_string();
        h.run_steps(4);
        for (name, main, strip) in pairs(&h).into_iter().filter(|p| p.1.min.y > 40.0) {
            let opens = [main, strip].map(|half| {
                let mut h = harness();
                h.state_mut().ui.tab = tab.to_string();
                h.run_steps(4);
                click(&mut h, half.center());
                egui::Popup::is_any_open(&h.ctx)
            });
            found.push((tab.to_string(), name, opens[0], opens[1]));
        }
    }
    found
}

/// Owner, 2026-12-23: the icon does its work at once and the ∨ opens the menu, in all three apps.
#[test]
fn the_icon_acts_and_the_arrow_opens_the_menu() {
    let found = clicks();
    let list: Vec<String> = found.iter().map(|f| format!("{} › {}", f.0, f.1)).collect();
    println!("{list:#?}");
    let menu_only = ["Layout", "Themes", "Transition Effects", "Animation Effects"];
    for (tab, name, icon, arrow) in &found {
        assert!(arrow, "{tab} › {name}: the ∨ opens the menu");
        assert_eq!(*icon, menu_only.contains(&name.as_str()), "{tab} › {name}: whether the icon opens a menu");
    }
    for name in ["Paste", "New Slide", "Layout", "Text Highlight Color", "Font Color", "Bullets", "Numbering", "Photo Album…", "Zoom"] {
        assert!(found.iter().any(|f| f.1 == name), "{name} was looked at: {list:?}");
    }
}

/// Clicks the icon of the ribbon button `name`.
fn icon(h: &mut Harness<'static, SlideApp>, name: &str) {
    let at = pairs(h).into_iter().find(|p| p.0 == name && p.1.min.y > 40.0).unwrap_or_else(|| panic!("no {name}")).1.center();
    click(h, at);
}

#[test]
fn icons_toggle_and_apply_what_they_show() {
    let mut h = harness();
    h.state_mut().run("text.set", json!({"text": "One"})).unwrap();
    h.run_steps(4);
    for (name, key) in [("Bullets", "bullets"), ("Numbering", "numbering")] {
        for on in [true, false] {
            icon(&mut h, name);
            assert_eq!(crate::ribbon::fmt_state(h.state_mut())[key], json!(on), "{name}");
        }
    }
    h.state_mut().ui.font_color = deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(0x11, 0x22, 0x33));
    icon(&mut h, "Font Color");
    let rgb = crate::ribbon::fmt_state(h.state_mut())["color"]["base"]["rgb"].clone();
    assert_eq!([&rgb["r"], &rgb["g"], &rgb["b"]], [0x11, 0x22, 0x33], "the colour it shows");
    let slides = |h: &Harness<'static, SlideApp>| h.state().session.active().unwrap().doc.slides.len();
    let before = slides(&h);
    icon(&mut h, "New Slide");
    assert_eq!(slides(&h), before + 1);
}
