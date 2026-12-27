//! A button and the ∨ beside it are one button to the eye, on every ribbon tab and in the title
//! bar (owner, 2026-12-23): pointing at either half lights one shape behind both.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::{Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use krub_icons::one_button::{Look, PAD, look, margins};
use serde_json::json;

use crate::{Services, SheetApp};

/// A workbook with a step to undo.
fn harness() -> Harness<'static, SheetApp> {
    let mut s = gridcraft_engine::Session::new();
    s.new_workbook();
    s.execute("cell.set", json!({"cell": "A1", "input": "1"})).unwrap();
    let mut app = SheetApp::new(s, Services::default());
    app.use_prepared_fonts();
    app.ui.show_draw_tab = true;
    let h = Harness::builder()
        .with_size(vec2(2400.0, 700.0))
        .with_context_setup(|ctx| {
            ctx.set_fonts(crate::theme::pinned_font_definitions());
            crate::theme::apply(ctx, false);
        })
        .build_ui_state(
            |ui, app: &mut SheetApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    // The accounting menu has signs the pinned fonts lack.
    h.ctx.set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
    h
}

/// Every narrow button right beside another one in the bars at the top: (the button's name, its
/// place, the strip's place).
fn pairs(h: &Harness<'static, SheetApp>) -> Vec<(String, Rect, Rect)> {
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
    for tab in super::TABS {
        h.state_mut().ui.ribbon_tab = tab.to_string();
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
    for name in ["Undo", "Paste", "Merge", "AutoSum"] {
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
    for tab in super::TABS {
        h.state_mut().ui.ribbon_tab = tab.to_string();
        h.remove_cursor();
        h.run_steps(4);
        let mut buttons: Vec<_> = pairs(&h).into_iter().filter(|p| p.1.min.y > 40.0).collect();
        // Buttons that only open a menu.
        let menus = ["Fill", "Clear", "Margins"];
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
    for name in ["Paste", "Underline", "Borders", "Fill Color", "Font Color", "AutoSum", "Fill", "Clear", "Margins"] {
        assert!(seen.iter().any(|s| s.starts_with(name)), "{name} was measured: {seen:?}");
    }
}

/// Presses and lets go of the mouse at `at`.
fn click(h: &mut Harness<'static, SheetApp>, at: egui::Pos2) {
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
    for tab in super::TABS {
        let mut h = harness();
        h.state_mut().ui.ribbon_tab = tab.to_string();
        h.run_steps(4);
        for (name, main, strip) in pairs(&h).into_iter().filter(|p| p.1.min.y > 40.0) {
            let opens = [main, strip].map(|half| {
                let mut h = harness();
                h.state_mut().ui.ribbon_tab = tab.to_string();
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
        "Borders",
        "Fill Color",
        "Font Color",
        "Merge & Center",
        "Accounting Number Format",
        "AutoSum",
        "Equation",
        "Error Checking",
        "Data Validation",
    ] {
        assert!(found.iter().any(|f| f.1 == name), "{name} was looked at: {list:?}");
    }
}

/// Clicks the icon of the ribbon button `name`.
fn icon(h: &mut Harness<'static, SheetApp>, name: &str) {
    let at = pairs(h).into_iter().find(|p| p.0 == name && p.1.min.y > 40.0).unwrap_or_else(|| panic!("no {name}")).1.center();
    click(h, at);
}

#[test]
fn icons_toggle_and_apply_what_they_show() {
    let mut h = harness();
    h.run_steps(4);
    let style = |h: &Harness<'static, SheetApp>| {
        let d = h.state().session.active().unwrap();
        let sheet = d.wb.sheet(0).unwrap();
        d.wb.styles.get(sheet.style_id(gridcraft_engine::core::CellRef::new(0, 0))).clone()
    };
    use gridcraft_engine::model::Underline;
    icon(&mut h, "Underline");
    assert_eq!(style(&h).font.underline, Underline::Single);
    icon(&mut h, "Underline");
    assert_eq!(style(&h).font.underline, Underline::None);
    h.state_mut().grid.last_border = "top".into();
    h.run_steps(2);
    icon(&mut h, "Borders");
    assert!(!style(&h).borders.top.is_none() && style(&h).borders.bottom.is_none(), "the border its picture shows");
    let plain = style(&h).fill;
    icon(&mut h, "Fill Color");
    assert_ne!(style(&h).fill, plain);
}

/// The ring in the fill menu: the selected cells' colour, and none when they differ.
#[test]
fn the_fill_menu_knows_the_colour_of_all_the_selected_cells() {
    let mut s = gridcraft_engine::Session::new();
    s.new_workbook();
    s.execute("home.fillColor", json!({"range": "A1:A2", "color": "#FF0000"})).unwrap();
    s.execute("home.fillColor", json!({"range": "A3", "color": "#00FF00"})).unwrap();
    let mut app = SheetApp::new(s, Services::default());
    let mut now = |range: &str| {
        app.run("selection.set", json!({"range": range})).unwrap();
        super::fill_now(&app)
    };
    assert_eq!(now("A1:A2"), Some(egui::Color32::from_rgb(255, 0, 0)));
    assert_eq!(now("A3"), Some(egui::Color32::from_rgb(0, 255, 0)));
    assert_eq!(now("A1:A3"), None);
    assert_eq!(now("C1:C3"), None);
}
