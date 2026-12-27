//! The Comments pane: one Show Comments button, and a pane that keeps its width (#710).

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

const WIDTH: f32 = 1200.0;

fn harness() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    let mut h = crate::common::builder().with_step_dt(1.0 / 60.0).with_size(vec2(WIDTH, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    h
}

fn grid_right(h: &Harness) -> f32 {
    h.state().grid.rect.unwrap().right()
}

/// A comment whose author line and reply row are wide enough to push the pane if they don't wrap.
fn open_pane_on_long_comment(h: &mut Harness) {
    let text = "A long comment that should wrap inside the pane instead of pushing it wider. ".repeat(6);
    let author = "Someone With A Rather Long Display Name, Finance Department, Head Office";
    h.state_mut().run("review.newComment", json!({"cell": "B2", "text": text, "author": author})).unwrap();
    h.state_mut().run("review.showComments", json!({"on": true})).unwrap();
    h.run_steps(3);
}

fn drag(h: &mut Harness, from: Pos2, to: Pos2) {
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    h.input_mut().events.extend([Event::PointerMoved(from), press(from, true)]);
    h.step();
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        h.input_mut().events.push(Event::PointerMoved(from + (to - from) * t));
        h.step();
    }
    h.input_mut().events.push(press(to, false));
    h.run_steps(3);
}

/// The panel is one fixed width for every pane (owner, 2026-12-06, as in KhianKrub): a long comment
/// doesn't widen it, and its edge doesn't drag.
#[test]
fn the_pane_does_not_grow_on_its_own_and_keeps_its_width() {
    let mut h = harness();
    // Between the grid and the right edge of the window, before any pane is open.
    let gutter = WIDTH - grid_right(&h);
    open_pane_on_long_comment(&mut h);
    let opened = grid_right(&h);
    assert!(WIDTH - opened < WIDTH / 2.0, "the pane opens at its width, got {}", WIDTH - opened);
    h.run_steps(60);
    assert_eq!(grid_right(&h), opened, "the pane must not widen itself frame after frame");

    let edge = pos2(opened + gutter, 450.0);
    drag(&mut h, edge, edge - vec2(150.0, 0.0));
    assert_eq!(grid_right(&h), opened, "the edge doesn't drag");
}

/// How many separate ribbon buttons show `tip` when hovered, scanning the big-button row.
fn buttons_with_tip(h: &mut Harness, tip: &str) -> usize {
    h.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
    let (mut count, mut inside) = (0, false);
    let mut x = 2.0;
    while x < WIDTH {
        h.input_mut().events.push(Event::PointerMoved(pos2(x, RIBBON_Y)));
        h.run_steps(6);
        let shown = h.query_all_by_value(tip).next().is_some();
        if shown && !inside {
            count += 1;
        }
        inside = shown;
        x += 8.0;
    }
    count
}

/// The middle of the ribbon's buttons: the one bar, then half the ribbon.
const RIBBON_Y: f32 = krub_icons::chrome::ONE_BAR_H + krub_icons::chrome::RIBBON_H / 2.0;

#[test]
fn review_has_a_single_show_comments_button() {
    let mut h = harness();
    h.state_mut().ui.ribbon_tab = "Review".into();
    h.run_steps(2);
    // The scan has to find a known single button, or a count of one below would prove nothing.
    assert_eq!(buttons_with_tip(&mut h, "New Comment"), 1);
    assert_eq!(buttons_with_tip(&mut h, "Comments pane"), 1);
}

fn text(h: &Harness, cell: &str) -> Option<gridcraft_engine::model::Comment> {
    let c = gridcraft_engine::core::CellRef::parse(cell).unwrap();
    h.state().session.active().unwrap().wb.active().unwrap().comments.get(&c).cloned()
}

fn press(h: &mut Harness, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn type_text(h: &mut Harness, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.run_steps(2);
}

/// The panel writes, edits, answers, resolves and deletes comments; an edit keeps the replies and a
/// note stays a note (owner, 2026-12-22).
#[test]
fn comments_are_written_and_edited_in_the_pane() {
    let mut h = harness();
    h.state_mut().run("review.newNote", json!({"cell": "D4", "text": "a note", "author": "Somchai"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "B2"})).unwrap();
    h.state_mut().run("review.showComments", json!({"on": true})).unwrap();
    h.run_steps(3);

    // New Comment writes on the active cell; Escape gives it up.
    let new = |h: &mut Harness| {
        h.get_all_by_label("New Comment").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
        h.run_steps(3);
    };
    new(&mut h);
    type_text(&mut h, "never mind");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(text(&h, "B2").is_none());
    new(&mut h);
    type_text(&mut h, "check this");
    press(&mut h, "Save");
    assert_eq!(text(&h, "B2").map(|c| (c.text, c.threaded)), Some(("check this".into(), true)));

    // Its card is selected, as the active cell's: reply, then edit.
    press(&mut h, "Reply…");
    type_text(&mut h, "done");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(text(&h, "B2").unwrap().replies.iter().map(|r| r.1.clone()).collect::<Vec<_>>(), ["done"]);
    press(&mut h, "Edit");
    type_text(&mut h, " again");
    press(&mut h, "Save");
    let c = text(&h, "B2").unwrap();
    assert!(c.text.contains(" again") && c.replies.len() == 1, "{c:?}");
    press(&mut h, "Mark as resolved");
    assert!(text(&h, "B2").unwrap().resolved);
    // Typing in the panel never reaches the sheet.
    let v = h.state().session.active().unwrap().wb.active().unwrap().value(gridcraft_engine::core::CellRef::parse("B2").unwrap()).clone();
    assert!(v.is_empty(), "{v:?}");

    // The filter, and a click on a card goes to its cell.
    press(&mut h, "Unresolved");
    assert!(h.query_by_label_contains("check this").is_none());
    press(&mut h, "Somchai: a note");
    assert_eq!(h.state().session.active().unwrap().selection.active.a1(), "D4");
    assert!(h.query_by_label("Mark as resolved").is_none(), "a note is not resolved");
    press(&mut h, "Edit");
    type_text(&mut h, "!");
    press(&mut h, "Save");
    assert!(text(&h, "D4").is_some_and(|c| !c.threaded && c.text.contains('!') && c.author == "Somchai"));
    let delete = h.get_all_by_label("Delete").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap();
    delete.click();
    h.run_steps(3);
    assert!(text(&h, "D4").is_none() && text(&h, "B2").is_some());
}
