//! A button and the ∨ beside it are one button to the eye, on every ribbon tab and in the title
//! bar (owner, 2026-12-23): pointing at either half lights one shape behind both.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::{Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use krub_icons::one_button::{Look, PAD, look, margins};
use serde_json::json;

use crate::{Services, WordApp};

/// A document with a step to undo, and with every button on the lines of Home and Draw.
fn harness() -> Harness<'static, WordApp> {
    let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Services::default());
    app.execute("text.insert", json!({"text": "One"})).unwrap();
    for (tab, more) in [("Home", ["para.shading", "para.borders"].as_slice()), ("Draw", &["draw.pen"])] {
        let keys = crate::ribbon::line_keys(tab).iter().chain(more).map(|k| k.to_string());
        app.ui.ribbon_line.insert(tab.to_string(), keys.collect());
    }
    app.run("tools.customizeRibbon", json!({"show": "Draw"})).unwrap();
    Harness::builder().with_size(vec2(2400.0, 700.0)).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    )
}

/// Every narrow button right beside another one in the bars at the top: (the button's name, its
/// place, the strip's place).
fn pairs(h: &Harness<'static, WordApp>) -> Vec<(String, Rect, Rect)> {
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
    for tab in crate::ribbon::TABS.into_iter().filter(|t| *t != "File") {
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
    // Undo (it has no name here) and the ribbon's buttons.
    for name in ["", "Paste", "Bullets", "Equation", "Ruler"] {
        assert!(seen.iter().filter(|s| *s == name).count() >= 2, "{name}: both halves were looked at: {seen:?}");
    }
}

/// Owner, 2026-12-23: the lit shape is a little wider than the icon and the ∨ in it, the same
/// room at both ends of every such button on the ribbon.
#[test]
fn the_lit_shape_leaves_room_at_both_ends() {
    let mut h = harness();
    let (mut seen, mut tight) = (Vec::new(), Vec::new());
    for tab in crate::ribbon::TABS.into_iter().filter(|t| *t != "File") {
        h.state_mut().ui.tab = tab.to_string();
        h.remove_cursor();
        h.run_steps(4);
        let mut buttons: Vec<_> = pairs(&h).into_iter().filter(|p| p.1.min.y > 40.0).collect();
        // Buttons that only open a menu.
        let menus = ["Margins", "Themes", "Symbol"];
        let alone = h.root().children_recursive().filter_map(|n| {
            let n = n.accesskit_node();
            let (name, b) = (n.label()?, n.raw_bounds()?);
            let r = Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            (r.min.y > 40.0 && r.max.y < 140.0 && r.width() > 40.0 && r.height() <= 40.0 && menus.contains(&name.as_str())).then_some((name, r, r))
        });
        buttons.extend(alone.collect::<Vec<_>>());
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
    for name in ["Paste", "Underline", "Text Highlight Color", "Font Color", "Bullets", "Borders", "Margins", "Themes", "Symbol"] {
        assert!(seen.iter().any(|s| s.starts_with(name)), "{name} was measured: {seen:?}");
    }
}

/// Presses and lets go of the mouse at `at`.
fn click(h: &mut Harness<'static, WordApp>, at: egui::Pos2) {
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
    for tab in crate::ribbon::TABS.into_iter().filter(|t| *t != "File") {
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
    let menu_only = [""; 0];
    for (tab, name, icon, arrow) in &found {
        assert!(arrow, "{tab} › {name}: the ∨ opens the menu");
        assert_eq!(*icon, menu_only.contains(&name.as_str()), "{tab} › {name}: whether the icon opens a menu");
    }
    for name in [
        "Paste",
        "Underline",
        "Superscript",
        "Text Highlight Color",
        "Font Color",
        "Bullets",
        "Numbering",
        "Multilevel List",
        "Shading",
        "Borders",
        "Find",
        "Equation",
        "Color",
        "Ruler",
    ] {
        assert!(found.iter().any(|f| f.1 == name), "{name} was looked at: {list:?}");
    }
}

/// Clicks the icon of the ribbon button `name`.
fn icon(h: &mut Harness<'static, WordApp>, name: &str) {
    let at = pairs(h).into_iter().find(|p| p.0 == name && p.1.min.y > 40.0).unwrap_or_else(|| panic!("no {name}")).1.center();
    click(h, at);
}

#[test]
fn icons_toggle_and_apply_what_they_show() {
    let mut h = harness();
    h.state_mut().run("select.all", json!({})).unwrap();
    h.run_steps(4);
    let state = |h: &mut Harness<'static, WordApp>, key: &str| h.state_mut().run("format.state", json!({})).unwrap()[key].clone();
    for (name, key) in [("Underline", "underline"), ("Superscript", "superscript")] {
        for on in [true, false] {
            icon(&mut h, name);
            assert_eq!(state(&mut h, key), json!(on), "{name}");
        }
    }
    let list =
        |h: &Harness<'static, WordApp>| h.state().session.doc.para_at(&h.state().session.sel.focus).unwrap().props.numbering.filter(|n| n.num != 0);
    for name in ["Bullets", "Numbering", "Multilevel List"] {
        icon(&mut h, name);
        assert!(list(&h).is_some(), "{name} puts a list on");
        icon(&mut h, name);
        assert!(list(&h).is_none(), "{name} takes it off");
    }
}
