//! Several sheet tabs chosen together (⌘/Ctrl-click, Shift-click, Select All Sheets) are deleted or
//! renamed together, each behind two warnings (owner, 2026-11-30).

use egui::Modifiers;
use egui_kittest::kittest::{NodeT, Queryable};
use gridcraft_engine::Session;
use gridcraft_ui_egui::{SheetApp, sheet_group};
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// Sheets Jan, Feb, Mar, Sum, Jan active; Sum!A1 uses the three months.
fn harness() -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("sheet.rename", json!({"sheet": 0, "name": "Jan"})).unwrap();
    for n in ["Feb", "Mar", "Sum"] {
        s.execute("home.insertSheet", json!({"name": n, "before": 99})).unwrap();
    }
    s.execute("sheet.activate", json!({"sheet": "Sum"})).unwrap();
    s.execute("cell.set", json!({"cell": "A1", "input": "=Jan!A1+Feb!A1+Mar!A1"})).unwrap();
    s.execute("sheet.activate", json!({"sheet": "Jan"})).unwrap();
    crate::common::harness_with(crate::common::builder().with_size(egui::vec2(1200.0, 800.0)), crate::common::app(s), 6)
}

fn names(h: &Harness) -> Vec<String> {
    h.state().session.active().unwrap().wb.sheets.iter().map(|s| s.name.clone()).collect()
}

fn group(h: &Harness) -> Vec<usize> {
    sheet_group::grouped(h.state())
}

/// Clicks the tab named `name` with `modifiers` held.
fn click_tab(h: &mut Harness, name: &str, modifiers: Modifiers) {
    h.get_by(|n| n.role() == egui::accesskit::Role::Tab && n.label().as_deref() == Some(name)).click_modifiers(modifiers);
    h.run_steps(4);
}

/// Clicks the gold "{n} sheets selected" badge (a button that also holds the label's text).
fn press_badge(h: &mut Harness, label: &str) {
    h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(label)).click();
    h.run_steps(4);
}

fn press(h: &mut Harness, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

#[test]
fn ctrl_and_shift_click_build_the_group_and_a_plain_click_ends_it() {
    let mut h = harness();
    click_tab(&mut h, "Mar", Modifiers::COMMAND);
    assert_eq!(group(&h), [0, 2]);
    click_tab(&mut h, "Mar", Modifiers::COMMAND);
    assert_eq!(group(&h), Vec::<usize>::new(), "a second ⌘/Ctrl-click takes it out again");
    click_tab(&mut h, "Mar", Modifiers::SHIFT);
    assert_eq!(group(&h), [0, 1, 2]);
    assert_eq!(h.state().session.active().unwrap().wb.active_sheet(), 0, "the active sheet stays");
    click_tab(&mut h, "Sum", Modifiers::NONE);
    assert_eq!(group(&h), Vec::<usize>::new());
    assert_eq!(h.state().session.active().unwrap().wb.active_sheet(), 3);
}

#[test]
fn deleting_the_group_asks_twice_and_undoes_in_one_step() {
    let mut h = harness();
    click_tab(&mut h, "Feb", Modifiers::COMMAND);
    h.state_mut().run_or_alert("home.deleteSheet", json!({}));
    h.run_steps(4);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name.as_str()), Some("deleteSheets"));
    // Step 1 lists the sheets and warns about the formula on Sum.
    h.get_by_label_contains("Sum!A1");
    press(&mut h, "Next");
    // Step 2 starts with Back focused: a stray Enter goes back, it doesn't delete.
    assert!(h.get_by_label("Back").is_focused(), "Back has the focus");
    press(&mut h, "Back");
    press(&mut h, "Next");
    press(&mut h, "Delete 2 Sheets");
    assert_eq!(names(&h), ["Mar", "Sum"]);
    assert!(group(&h).is_empty());
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(names(&h), ["Jan", "Feb", "Mar", "Sum"]);
}

#[test]
fn cancel_deletes_nothing() {
    let mut h = harness();
    click_tab(&mut h, "Feb", Modifiers::COMMAND);
    sheet_group::open_delete(h.state_mut());
    h.run_steps(4);
    // The formula bar has a Cancel of its own; the dialog's is drawn last.
    h.query_all_by_label("Cancel").last().unwrap().click();
    h.run_steps(4);
    assert!(h.state().dialog.is_none());
    assert_eq!(names(&h).len(), 4);
}

#[test]
fn every_visible_sheet_chosen_cannot_be_deleted() {
    let mut h = harness();
    sheet_group::select_all(h.state_mut());
    assert_eq!(group(&h), [0, 1, 2, 3]);
    sheet_group::open_delete(h.state_mut());
    h.run_steps(4);
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().message.as_ref().map(|m| m.0.as_str()), Some("Can't Delete These Sheets"));
}

#[test]
fn renaming_the_group_shows_the_new_names_then_asks() {
    let mut h = harness();
    click_tab(&mut h, "Mar", Modifiers::SHIFT);
    sheet_group::open_rename(h.state_mut());
    h.run_steps(4);
    // Nothing typed yet: nothing to rename.
    assert!(h.get_by_label("Next").accesskit_node().is_disabled(), "Next waits for a change");
    h.state_mut().dialog.as_mut().unwrap().values.insert("prefix".into(), json!("2569 "));
    h.run_steps(4);
    h.get_by_label("2569 Feb");
    press(&mut h, "Next");
    press(&mut h, "Rename 3 Sheets");
    assert_eq!(names(&h), ["2569 Jan", "2569 Feb", "2569 Mar", "Sum"]);
    assert_eq!(group(&h), [0, 1, 2], "the group stays under its new names");
    let wb = &h.state().session.active().unwrap().wb;
    let f = wb.sheet(3).unwrap().cell(gridcraft_engine::core::CellRef::parse("A1").unwrap()).unwrap().formula.clone().unwrap();
    assert_eq!(f.text, "'2569 Jan'!A1+'2569 Feb'!A1+'2569 Mar'!A1");
}

#[test]
fn a_name_already_taken_keeps_next_off() {
    let mut h = harness();
    click_tab(&mut h, "Feb", Modifiers::COMMAND);
    sheet_group::open_rename(h.state_mut());
    let d = h.state_mut().dialog.as_mut().unwrap();
    d.values.insert("mode".into(), json!("number"));
    d.values.insert("pattern".into(), json!("Su{n}"));
    d.values.insert("start".into(), json!("m"));
    h.run_steps(4);
    // "Su{n}" from "m" is not a number: counting starts at 1, so no clash.
    h.get_by_label("Su1");
    let d = h.state_mut().dialog.as_mut().unwrap();
    d.values.insert("mode".into(), json!("replace"));
    d.values.insert("find".into(), json!("Jan"));
    d.values.insert("replace".into(), json!("Sum"));
    h.run_steps(4);
    h.get_by_label_contains("already exists");
    assert!(h.get_by_label("Next").accesskit_node().is_disabled());
}

/// On a Mac, Control-click is the right-click: on a grouped tab it opens the group's menu and keeps the group
/// (owner, 2026-12-03: it used to take the tab out). ⌘-click still adds and removes tabs.
#[test]
fn control_click_on_a_mac_opens_the_menu_and_keeps_the_group() {
    let mut h = harness();
    h.ctx.set_os(egui::os::OperatingSystem::Mac);
    let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };
    click_tab(&mut h, "Feb", cmd);
    click_tab(&mut h, "Mar", cmd);
    assert_eq!(group(&h), [0, 1, 2]);
    click_tab(&mut h, "Feb", Modifiers::CTRL);
    assert_eq!(group(&h), [0, 1, 2], "Control-click keeps the group");
    press(&mut h, "Delete 3 Sheets…");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name.as_str()), Some("deleteSheets"));
}

/// The gold badge opens the group's commands with a plain click, so no right-click is needed.
#[test]
fn the_selected_sheets_badge_holds_the_group_commands() {
    let mut h = harness();
    click_tab(&mut h, "Feb", Modifiers::COMMAND);
    press_badge(&mut h, "2 sheets selected");
    press(&mut h, "Rename 2 Sheets…");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name.as_str()), Some("renameSheets"));
    h.state_mut().dialog = None;
    h.run_steps(2);
    press_badge(&mut h, "2 sheets selected");
    press(&mut h, "Ungroup Sheets");
    assert!(group(&h).is_empty());
}
