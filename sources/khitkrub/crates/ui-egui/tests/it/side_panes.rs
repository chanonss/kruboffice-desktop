//! The right-hand dock (owner, 2026-11-16, as in KhianKrub and PhutKrub): a cell in a table opens
//! the Table pane instead of the Table Design tab; the dock stays open once used so the sheet
//! keeps still; an open task pane stays in front; the sheet keeps the keyboard.

use egui::Event;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_ui_egui::panes::active_pane;
use serde_json::json;

use crate::support::harness;

type Harness = egui_kittest::Harness<'static, gridcraft_ui_egui::SheetApp>;

fn with_table() -> Session {
    let mut session = crate::support::blank_session();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Name", "Qty"], ["a", 1], ["b", 2]]})).unwrap();
    session.execute("insert.table", json!({"range": "A1:B3", "header": true})).unwrap();
    session.execute("selection.set", json!({"range": "D10"})).unwrap();
    session
}

fn select(h: &mut Harness, cell: &str) {
    h.state_mut().session.execute("selection.set", json!({"range": cell})).unwrap();
    h.run_steps(3);
}

fn value(h: &Harness, a: &str) -> Value {
    h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(CellRef::parse(a).unwrap_or_default()))).unwrap_or_default()
}

#[test]
fn a_cell_in_a_table_opens_the_table_pane_and_the_sheet_keeps_still() {
    let mut h = harness(with_table(), 4);
    assert_eq!(active_pane(&h.ctx), None, "no pane outside the table at first");
    select(&mut h, "A2");
    assert_eq!(active_pane(&h.ctx), Some("obj:table"));
    assert_eq!(h.state().ui.ribbon_tab, "Home", "no Table Design tab");
    let grid = h.state().grid.rect;
    select(&mut h, "D10");
    assert_eq!(active_pane(&h.ctx), Some("fmtCells"), "the panel stays, with the side pane last used");
    assert_eq!(h.state().grid.rect, grid, "the sheet didn't move");
    select(&mut h, "B3");
    assert_eq!(active_pane(&h.ctx), Some("obj:table"));
    assert_eq!(h.state().grid.rect, grid);
}

#[test]
fn an_open_task_pane_stays_in_front_and_the_title_menu_switches() {
    let mut h = harness(with_table(), 4);
    h.state_mut().grid.pane = Some("watch".into());
    h.run_steps(3);
    select(&mut h, "A2");
    assert_eq!(active_pane(&h.ctx), Some("watch"), "the Watch Window stays in front");
    // No strip of pane buttons (owner, 2026-12-06): the pane's title is a menu of the panes.
    h.get_by_label("Watch Window, panel menu").click();
    h.run_steps(3);
    h.get_all_by_label("Table").last().expect("the menu lists the Table pane").click();
    h.run_steps(3);
    assert_eq!(active_pane(&h.ctx), Some("obj:table"));
}

#[test]
fn typing_after_the_pane_opens_goes_into_the_cell() {
    let mut h = harness(with_table(), 4);
    select(&mut h, "A2");
    assert_eq!(active_pane(&h.ctx), Some("obj:table"));
    for c in "Zed".chars() {
        h.input_mut().events.push(Event::Text(c.to_string()));
        h.run_steps(1);
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(value(&h, "A2"), Value::text("Zed"));
}

/// A shape's pane is the one shared by the three apps (`krub_icons::shape_pane`): Fill, Line,
/// Effects, Size and Arrange in that order, then KhitKrub's With the cells. A change applies at once:
/// a shadow picked from the tiles, the fill transparency typed in.
#[test]
fn a_shape_pane_has_the_shared_sections() {
    use gridcraft_engine::model::{ObjKind, ObjRef};
    let mut session = crate::support::blank_session();
    let r = session.execute("insert.shape", json!({"kind": "rectangle", "at": "C5", "width": 120, "height": 60})).unwrap();
    let id = r["shape"].as_u64().unwrap() as u32;
    let mut h = harness(session, 3);
    let shape = ObjRef::new(ObjKind::Shape, id);
    h.state_mut().selected_object = Some(shape);
    h.run_steps(3);
    assert_eq!(active_pane(&h.ctx), Some("obj:shape"));
    // Three sub-panels (owner, 2026-11-18): Fill and Line, Effects, Size and Arrange.
    use krub_icons::shape_pane::Tab;
    let top = |h: &Harness, label: &str| h.get_by_label(label).rect().top();
    for tab in ["Fill and Line", "Effects", "Size and Arrange"] {
        assert!(h.query_by_label(tab).is_some(), "the {tab} slot");
    }
    let order = ["Fill color", "Line style"].map(|l| h.get_all_by_label(l).last().map(|n| n.rect().top()));
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    for row in ["Fill color", "Line color"] {
        assert!(h.query_by_label(row).is_some(), "{row}");
    }
    crate::support::show_shape_tab(&mut h, Tab::SizePosition);
    let order = ["Size", "Arrange", "With the cells"].map(|l| top(&h, l));
    assert!(order.windows(2).all(|w| w[0] < w[1]), "Size, Arrange, then KhitKrub's With the cells: {order:?}");
    for row in ["Arrange", "Flip", "Keep ratio", "Lock"] {
        assert!(h.query_by_label(row).is_some(), "{row}");
    }
    crate::support::show_shape_tab(&mut h, Tab::Effects);
    for row in ["Shadow", "Soft Edges", "Glow"] {
        assert!(h.query_by_label(row).is_some(), "{row}");
    }
    // The Shadow tiles set and remove the shadow.
    h.get_by_label("Bottom shadow").click();
    h.run_steps(2);
    let fmt = |h: &Harness| h.state().session.active().unwrap().wb.active().unwrap().shapes[0].format.clone();
    assert_eq!(fmt(&h).shadow.map(|s| s.dir), Some(90.0));
    h.get_by_label("No Shadow").click();
    h.run_steps(2);
    assert_eq!(fmt(&h).shadow, None);
    crate::support::show_shape_tab(&mut h, Tab::SizePosition);
    h.get_by_label("Bring to Front").click();
    h.run_steps(2);
    h.state_mut().run("shape.format", json!({"id": id, "fillTransparency": 30})).unwrap();
    h.run_steps(2);
    let f = &h.state().session.active().unwrap().wb.active().unwrap().shapes[0].format;
    assert_eq!(f.fill_transparency, 30.0);
}

/// Enter commits a number typed into the pane and stays there: it doesn't also reach the sheet
/// and move the active cell (seen in the browser, 2026-11-16).
#[test]
fn enter_in_a_pane_box_does_not_move_the_active_cell() {
    use gridcraft_engine::model::{ObjKind, ObjRef};
    let mut session = crate::support::blank_session();
    let r = session.execute("insert.shape", json!({"kind": "rectangle", "at": "C5", "width": 120, "height": 60})).unwrap();
    let id = r["shape"].as_u64().unwrap() as u32;
    session.execute("selection.set", json!({"range": "E8"})).unwrap();
    let mut h = harness(session, 3);
    h.state_mut().selected_object = Some(ObjRef::new(ObjKind::Shape, id));
    h.run_steps(3);
    let boxes: Vec<_> = h.get_all_by_label("Thickness").filter(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput).collect();
    boxes[0].focus();
    h.run_steps(2);
    h.input_mut().events.push(Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    h.run_steps(1);
    h.input_mut().events.push(Event::Text("3".into()));
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let d = h.state().session.active().unwrap();
    assert_eq!(d.selection.active, CellRef::parse("E8").unwrap(), "the active cell stayed");
    assert_eq!(d.wb.active().unwrap().shapes[0].format.line_width, Some(3.0));
}

/// Text typed with the Enter that commits a pane box stays in the box: when the box lets go of
/// the keyboard, the sheet must not pick up that typing, in the same frame or handed over again
/// just after, and start editing the active cell with it (seen in the browser, 2026-11-16).
#[test]
fn typing_and_enter_in_one_frame_stay_in_the_pane_box() {
    use gridcraft_engine::model::{ObjKind, ObjRef};
    let mut session = crate::support::blank_session();
    let r = session.execute("insert.shape", json!({"kind": "rectangle", "at": "C5", "width": 120, "height": 60})).unwrap();
    let id = r["shape"].as_u64().unwrap() as u32;
    session.execute("selection.set", json!({"range": "E8"})).unwrap();
    let mut h = crate::support::stepped_harness(session);
    h.state_mut().selected_object = Some(ObjRef::new(ObjKind::Shape, id));
    h.run_steps(3);
    let boxes: Vec<_> = h.get_all_by_label("Thickness").filter(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput).collect();
    boxes[0].focus();
    h.run_steps(2);
    let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    h.input_mut().events.extend([key(egui::Key::A, egui::Modifiers::COMMAND), Event::Text("4".into()), key(egui::Key::Enter, egui::Modifiers::NONE)]);
    h.run_steps(1);
    // The web can hand the same text over again just after the box let go.
    h.input_mut().events.push(Event::Text("4".into()));
    h.run_steps(3);
    let d = h.state().session.active().unwrap();
    assert_eq!(d.selection.active, CellRef::parse("E8").unwrap(), "the active cell stayed");
    assert_eq!(d.selection.ranges, vec![gridcraft_engine::core::RangeRef::parse("E8").unwrap()], "Cmd+A stayed in the box");
    assert!(h.state().editor.is_none(), "no cell edit started");
    assert_eq!(value(&h, "E8"), Value::Empty);
    assert_eq!(d.wb.active().unwrap().shapes[0].format.line_width, Some(4.0));
}

/// Pick side pane `title` from the panel title's menu (the ribbon has no pane buttons: the bar's
/// panel button shows the panel, owner 2026-12-06).
fn pick_pane(h: &mut crate::common::Harness, title: &str) {
    if active_pane(&h.ctx).is_none() {
        h.get_by_label("Show Side Panel").click();
        h.run_steps(3);
    }
    let menu = h.get_by_label_contains(", panel menu");
    menu.click_accesskit();
    h.run_steps(3);
    h.get_by_label(title).click();
    h.run_steps(3);
}

/// The ribbon carries no pane buttons (owner, 2026-12-06: the bar's panel button is enough); the
/// panel title's menu switches between the side panes and the bar's button hides the panel.
#[test]
fn the_panel_menu_switches_the_side_panes() {
    let mut h = harness(crate::support::blank_session(), 4);
    assert_eq!(active_pane(&h.ctx), None);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Rows, Columns & Sheets").is_none(), "no pane button on the ribbon");
    for (title, pane) in [("Styles", "cellStyles"), ("Rows, Columns & Sheets", "rowsCols"), ("Data Tools", "dataTools"), ("Format Cells", "fmtCells")]
    {
        pick_pane(&mut h, title);
        assert_eq!(active_pane(&h.ctx), Some(pane), "{title} from the menu");
    }
    h.get_by_label("Hide Side Panel").click();
    h.run_steps(3);
    assert_eq!(active_pane(&h.ctx), None);
}

#[test]
fn the_format_cells_pane_formats_the_selection() {
    let mut h = harness(crate::support::blank_session(), 4);
    // The Border page (the Number page previews Thai dates, which the test fonts can't draw).
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("format_cells_pane_page"), "Border".to_string()));
    h.state_mut().open_default_pane();
    h.run_steps(3);
    assert_eq!(active_pane(&h.ctx), Some("fmtCells"), "open from the start in the app");
    h.get_by_label("All Borders").click();
    h.run_steps(3);
    let d = h.state().session.active().unwrap();
    let sh = d.wb.active().unwrap();
    let style = d.wb.styles.get(sh.style_id(CellRef::parse("A1").unwrap()));
    assert!(!style.borders.top.is_none() && !style.borders.left.is_none(), "All Borders from the pane borders the cell");
}

#[test]
fn the_data_tab_keeps_its_less_used_tools_in_the_data_tools_pane() {
    let mut h = harness(crate::support::blank_session(), 4);
    h.state_mut().ui.ribbon_tab = "Data".into();
    h.run_steps(3);
    assert!(h.query_by_label("Solver").is_none(), "Solver is not on the line");
    pick_pane(&mut h, "Data Tools");
    assert_eq!(active_pane(&h.ctx), Some("dataTools"));
    h.get_by_label("Solver");
    h.get_by_label("Flash Fill");
}

/// The bar's panel button hides and shows the side panel; every pane is the same width.
#[test]
fn the_bar_button_shows_and_hides_the_side_panel_at_one_width() {
    let mut h = harness(with_table(), 4);
    h.get_by_label("Show Side Panel").click();
    h.run_steps(3);
    assert_eq!(active_pane(&h.ctx), Some("fmtCells"));
    let grid = h.state().grid.rect;
    select(&mut h, "A2");
    assert_eq!(active_pane(&h.ctx), Some("obj:table"), "the selection's pane comes to the front");
    assert_eq!(h.state().grid.rect, grid, "at the same width");
    h.get_by_label("Hide Side Panel").click();
    h.run_steps(3);
    assert_eq!(active_pane(&h.ctx), None);
}

/// The Rows, Columns & Sheets pane scrolls to its last row (it stopped halfway before).
#[test]
fn a_long_side_pane_scrolls_to_its_end() {
    let mut h = harness(crate::support::blank_session(), 4);
    h.state_mut().grid.pane = Some("rowsCols".into());
    h.run_steps(3);
    let last = "Move or Copy Sheet…";
    let bottom = h.ctx.content_rect().bottom();
    let at = h.get_by_label("Insert Cells…").rect().center();
    for _ in 0..6 {
        h.input_mut().events.push(Event::PointerMoved(at));
        h.run_steps(2);
        h.input_mut().events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(20);
    }
    let r = h.get_by_label(last).rect();
    let grid = h.state().grid.rect.expect("the sheet");
    assert!(r.bottom() <= grid.bottom() + 1.0 && r.bottom() <= bottom, "{last} at {r:?} is in view (sheet ends {})", grid.bottom());
}

/// Every pane, side or tool, keeps the panel at the one width (owner, 2026-12-06).
#[test]
fn every_pane_keeps_the_panel_at_one_width() {
    let mut h = harness(with_table(), 4);
    h.state_mut().grid.pane = Some("fmtCells".into());
    h.run_steps(3);
    let grid = h.state().grid.rect;
    for page in ["Number", "Alignment", "Font", "Border", "Fill", "Protection"] {
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("format_cells_pane_page"), page.to_string()));
        h.run_steps(3);
        assert_eq!(h.state().grid.rect, grid, "Format Cells, {page} page");
    }
    for pane in ["cellStyles", "rowsCols", "dataTools", "watch", "comments", "selection"] {
        h.state_mut().grid.pane = Some(pane.into());
        h.run_steps(3);
        assert_eq!(active_pane(&h.ctx), Some(pane));
        assert_eq!(h.state().grid.rect, grid, "{pane}");
    }
}

/// The Border page draws with its pen (KhianKrub's): a thick line style, then Top Border.
#[test]
fn the_border_page_draws_lines_with_the_pen() {
    let mut h = harness(crate::support::blank_session(), 4);
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("format_cells_pane_page"), "Border".to_string()));
    h.state_mut().grid.pane = Some("fmtCells".into());
    h.run_steps(3);
    h.get_by_label("Line style: Thin").click();
    h.run_steps(3);
    h.get_by_label("Thick").click();
    h.run_steps(3);
    h.get_by_label("Top Border").click();
    h.run_steps(3);
    let d = h.state().session.active().unwrap();
    let sh = d.wb.active().unwrap();
    let style = d.wb.styles.get(sh.style_id(CellRef::parse("A1").unwrap()));
    assert_eq!(style.borders.top.style, gridcraft_engine::model::BorderStyle::Thick);
    assert!(style.borders.bottom.is_none());
}

/// A pane's commands are buttons of one width, two to a row when their names fit (owner, 2026-12-06).
#[test]
fn merge_buttons_are_one_width_two_to_a_row() {
    let mut h = harness(crate::support::blank_session(), 4);
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("format_cells_pane_page"), "Alignment".to_string()));
    h.state_mut().grid.pane = Some("fmtCells".into());
    h.run_steps(3);
    // The pane's button, not the ribbon's of the same name (the lowest one).
    let r = |h: &Harness, l: &str| {
        h.get_all_by_role_and_label(egui::accesskit::Role::Button, l).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap()
    };
    let (a, b, c) = (r(&h, "Merge & Center"), r(&h, "Merge Across"), r(&h, "Merge Cells"));
    assert_eq!(a.width(), b.width());
    assert_eq!(a.top(), b.top(), "two to a row");
    assert_eq!(a.left(), c.left(), "the next row starts under the first");
}

/// The Rows, Columns & Sheets pane sets the row height with its ▲ and folds a section by its
/// heading (owner, 2026-12-06: Numbers-like rows).
#[test]
fn the_rows_pane_steps_the_row_height_and_folds() {
    let mut h = harness(crate::support::blank_session(), 4);
    h.state_mut().grid.pane = Some("rowsCols".into());
    h.run_steps(3);
    let height = |h: &Harness| h.state().session.active().unwrap().wb.active().unwrap().row_height(0);
    let before = height(&h);
    h.get_by_label("Increase Row height").click();
    h.run_steps(3);
    assert!((height(&h) - before - 4.0 / 3.0).abs() < 0.05, "one point up: {before} -> {}", height(&h));
    assert!(h.query_by_label("Insert Sheet Rows").is_some());
    // The pane's heading, right of the ribbon's Insert tab.
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Insert").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(3);
    assert!(h.query_by_label("Insert Sheet Rows").is_none(), "the Insert section folds");
}

/// The Format Cells pane on `page`.
fn format_page(page: &str) -> Harness {
    let mut h = harness(crate::support::blank_session(), 4);
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("format_cells_pane_page"), page.to_string()));
    h.state_mut().grid.pane = Some("fmtCells".into());
    h.run_steps(3);
    h
}

/// The pane's control called `label`, not the ribbon's of the same name (the lowest one).
fn press_in_pane(h: &mut Harness, label: &str) {
    h.get_all_by_label(label).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    h.run_steps(3);
}

fn style_of(h: &Harness, cell: &str) -> gridcraft_engine::model::Style {
    let d = h.state().session.active().unwrap();
    d.wb.styles.get(d.wb.active().unwrap().style_id(CellRef::parse(cell).unwrap())).clone()
}

#[test]
fn the_font_page_sets_size_and_underline() {
    use gridcraft_engine::model::Underline;
    let mut h = format_page("Font");
    press_in_pane(&mut h, "Double");
    assert_eq!(style_of(&h, "A1").font.underline, Underline::Double);
    press_in_pane(&mut h, "Double");
    assert_eq!(style_of(&h, "A1").font.underline, Underline::Double, "a choice, not a switch");
    press_in_pane(&mut h, "None");
    assert_eq!(style_of(&h, "A1").font.underline, Underline::None);
    press_in_pane(&mut h, "Font Size");
    h.get_by_label("26").click();
    h.run_steps(3);
    assert_eq!(style_of(&h, "A1").font.size, 26.0);
    // Typed, with Enter: the active cell stays.
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Size").click();
    h.run_steps(3);
    let key = |key, pressed, modifiers| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    h.input_mut().events.push(key(egui::Key::A, true, egui::Modifiers::COMMAND));
    h.run_steps(2);
    h.input_mut().events.push(Event::Text("33".into()));
    h.run_steps(2);
    h.input_mut().events.push(key(egui::Key::Enter, true, egui::Modifiers::NONE));
    h.run_steps(3);
    assert_eq!(style_of(&h, "A1").font.size, 33.0);
    assert_eq!(h.state().session.active().unwrap().selection.active.a1(), "A1");
}

#[test]
fn the_alignment_page_aligns_indents_and_wraps() {
    use gridcraft_engine::model::{HAlign, VAlign};
    let mut h = format_page("Alignment");
    press_in_pane(&mut h, "Center");
    press_in_pane(&mut h, "Top Align");
    assert_eq!((style_of(&h, "A1").align.h, style_of(&h, "A1").align.v), (HAlign::Center, VAlign::Top));
    press_in_pane(&mut h, "Increase Indent");
    assert_eq!(style_of(&h, "A1").align.indent, 1);
    press_in_pane(&mut h, "Wrap Text");
    assert!(style_of(&h, "A1").align.wrap);
    press_in_pane(&mut h, "Orientation");
    h.get_by_label("Rotate Text Up").click();
    h.run_steps(3);
    assert_eq!(style_of(&h, "A1").align.rotation, 90);
}

/// The Locked box shows the selection's real state: on, off or a dash, also for whole rows and
/// columns; a click on the dash locks everything, and a protected sheet only shows it.
#[test]
fn the_protection_page_shows_the_real_locked_state() {
    use egui::accesskit::{Role, Toggled};
    let mut h = format_page("Protection");
    let state = |h: &Harness| h.get_by_role_and_label(Role::CheckBox, "Locked").accesskit_node().toggled();
    assert_eq!(state(&h), Some(Toggled::True), "cells start locked");
    h.get_by_label("Locked").click();
    h.run_steps(3);
    assert!(!style_of(&h, "A1").protection.locked);
    assert_eq!(state(&h), Some(Toggled::False));
    for mixed in ["A1:B2", "A:A", "1:1", "A1:XFD1048576"] {
        h.state_mut().run("selection.set", json!({"range": mixed})).unwrap();
        h.run_steps(3);
        assert!(!matches!(state(&h), Some(Toggled::True | Toggled::False)), "{mixed}: {:?}", state(&h));
    }
    h.state_mut().run("selection.set", json!({"range": "B:C"})).unwrap();
    h.run_steps(3);
    assert_eq!(state(&h), Some(Toggled::True));
    h.get_by_label("Locked").click();
    h.run_steps(3);
    assert_eq!(state(&h), Some(Toggled::False), "whole columns");
    h.get_by_label("Locked").click();
    h.run_steps(3);
    assert_eq!(state(&h), Some(Toggled::True), "and back");
    h.state_mut().run("selection.set", json!({"range": "A1:B2"})).unwrap();
    h.run_steps(3);
    h.get_by_label("Locked").click();
    h.run_steps(3);
    assert_eq!(state(&h), Some(Toggled::True), "the dash locks everything");
    h.state_mut().run("review.protectSheet", json!({})).unwrap();
    h.run_steps(3);
    h.get_by_label("Locked").click();
    h.run_steps(3);
    assert!(style_of(&h, "A1").protection.locked && h.state().message.is_none(), "only shown on a protected sheet");
}
