//! Text-box editing through real pointer and keyboard input, including document boundaries.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::{Shape, Workbook};
use gridcraft_ui_egui::{SheetApp, grid::Geo};
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

const ORIGINAL: &str = "First line\nSecond line";

fn at(s: &str) -> CellRef {
    CellRef::parse(s).unwrap()
}

fn fixture() -> (Harness, u32) {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("cell.set", json!({"cell": "B2", "input": "cell stays"})).unwrap();
    session.execute("selection.set", json!({"cell": "B2"})).unwrap();
    let id = session.execute("insert.textBox", json!({"at": "B2", "width": 240, "height": 120, "text": ORIGINAL})).unwrap()["shape"].as_u64().unwrap()
        as u32;
    let h = crate::common::harness_with(
        crate::common::builder().with_size(vec2(1200.0, 800.0)).with_step_dt(1.0 / 60.0).with_os(egui::os::OperatingSystem::Mac),
        crate::common::app(session),
        4,
    );
    (h, id)
}

fn shape(h: &Harness, id: u32) -> &Shape {
    h.state().session.doc().unwrap().wb.active().unwrap().shapes.iter().find(|s| s.id == id).unwrap()
}

fn shape_text(wb: &Workbook, sheet: usize, id: u32) -> &str {
    &wb.sheet(sheet).unwrap().shapes.iter().find(|s| s.id == id).unwrap().text
}

fn shape_rect(h: &Harness, id: u32) -> Rect {
    let app = h.state();
    let sh = app.session.doc().unwrap().wb.active().unwrap();
    let geo = Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll);
    let a = shape(h, id).anchor;
    Rect::from_min_size(pos2(geo.x(sh, a.cell.col) + a.dx * geo.z, geo.y(sh, a.cell.row) + a.dy * geo.z), vec2(a.width, a.height) * geo.z)
}

fn cell_center(h: &Harness, address: &str) -> Pos2 {
    let app = h.state();
    let sh = app.session.doc().unwrap().wb.active().unwrap();
    Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll).cell_rect(sh, at(address)).center()
}

fn pointer(h: &mut Harness, p: Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerMoved(p));
    h.input_mut().events.push(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.step();
}

fn click(h: &mut Harness, p: Pos2) {
    pointer(h, p, true);
    pointer(h, p, false);
    h.run_steps(2);
}

fn edit_box(h: &mut Harness, id: u32) {
    // Separate this gesture from egui's 600 ms triple-click window as well.
    h.run_steps(45);
    let p = shape_rect(h, id).center();
    click(h, p);
    click(h, p);
}

fn key(h: &mut Harness, key: Key, modifiers: Modifiers) {
    h.input_mut().events.push(Event::ModifiersChanged(modifiers));
    h.input_mut().events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.input_mut().events.push(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    h.step();
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

fn event(h: &mut Harness, event: Event) {
    h.input_mut().events.push(event);
    h.run_steps(2);
}

fn replace(h: &mut Harness, text: &str) {
    key(h, Key::A, Modifiers::COMMAND);
    event(h, Event::Paste(text.into()));
}

fn assert_cell_unchanged(h: &Harness) {
    assert_eq!(h.state().session.doc().unwrap().wb.active().unwrap().value(at("B2")), Value::text("cell stays"));
    assert!(h.state().editor.is_none(), "text-box input must not start a cell editor");
}

#[test]
/// Dragging inside the editor selects text and does not move the box; copy/cut/paste and Enter work, and an outside click commits the multiline text.
fn double_click_edits_multiline_text_and_commits_on_outside_click() {
    let (mut h, id) = fixture();
    edit_box(&mut h, id);
    h.check_accessibility();
    assert_eq!(h.state().selected_object.map(|o| o.id), Some(id));
    let anchor = shape(&h, id).anchor;
    let start = shape_rect(&h, id).min + vec2(5.0, 10.0);
    drag(&mut h, start, start + vec2(60.0, 0.0));
    assert_eq!(shape(&h, id).anchor, anchor, "dragging inside the editor selects text instead of moving the box");
    h.input_mut().events.push(Event::Copy);
    h.step();
    assert!(h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(text) if !text.is_empty())));
    key(&mut h, Key::A, Modifiers::COMMAND);
    h.input_mut().events.push(Event::Copy);
    h.step();
    assert!(h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(text) if text == ORIGINAL)));
    event(&mut h, Event::Cut);
    event(&mut h, Event::Paste("New first line".into()));
    key(&mut h, Key::Enter, Modifiers::NONE);
    event(&mut h, Event::Text("New second line".into()));
    assert_cell_unchanged(&h);
    assert_eq!(h.state().session.doc().unwrap().selection.active, at("B2"));

    let outside = cell_center(&h, "J15");
    click(&mut h, outside);
    h.check_accessibility();
    assert_eq!(shape(&h, id).text, "New first line\nNew second line");
    assert_cell_unchanged(&h);
}

fn drag(h: &mut Harness, from: Pos2, to: Pos2) {
    pointer(h, from, true);
    // Cross egui's drag threshold while still inside the object/resize handle.
    h.input_mut().events.push(Event::PointerMoved(from + vec2(5.0, 5.0)));
    h.step();
    h.input_mut().events.push(Event::PointerMoved(to));
    h.step();
    pointer(h, to, false);
    h.run_steps(2);
}

#[test]
fn escape_keeps_text_and_the_box_still_moves_and_resizes() {
    let (mut h, id) = fixture();
    edit_box(&mut h, id);
    replace(&mut h, "kept by Esc");
    // Esc ends typing and keeps the text, with the box still selected, as in Excel.
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().text_box_editor.is_none());
    assert_eq!(shape(&h, id).text, "kept by Esc");
    assert_eq!(h.state().selected_object.map(|o| o.id), Some(id));
    assert_cell_unchanged(&h);
    // Undo takes it back in one step.
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(shape(&h, id).text, ORIGINAL);
    h.run_steps(30);

    let before = shape_rect(&h, id);
    drag(&mut h, before.center(), before.center() + vec2(40.0, 30.0));
    let moved = shape_rect(&h, id);
    assert!(moved.left() > before.left() && moved.top() > before.top(), "ordinary dragging still moves the box");
    assert!((moved.size() - before.size()).abs().max_elem() < 0.1);

    let handle = moved.right_bottom() - vec2(7.0, 7.0);
    drag(&mut h, handle, handle + vec2(45.0, 25.0));
    let resized = shape_rect(&h, id);
    assert!(resized.width() > moved.width() && resized.height() > moved.height(), "the corner still resizes the box");
    assert_eq!(shape(&h, id).text, ORIGINAL);
    assert_cell_unchanged(&h);

    edit_box(&mut h, id);
    replace(&mut h, "Offscreen draft");
    h.state_mut().view_mut().unwrap().scroll = vec2(900.0, 700.0);
    h.run_steps(2);
    assert_eq!(h.state().text_box_editor.as_ref().unwrap().text, "Offscreen draft");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(shape(&h, id).text, "Offscreen draft");
    assert_cell_unchanged(&h);
}

#[test]
fn saving_and_switching_context_commit_to_the_original_text_box() {
    let (mut h, id) = fixture();
    edit_box(&mut h, id);
    replace(&mut h, "Saved draft\nSecond paragraph");
    h.state_mut().run("sheet.read", json!({})).unwrap();
    assert_eq!(shape(&h, id).text, ORIGINAL, "inspecting the sheet must not commit a draft");
    assert!(h.state().text_box_editor.is_some());
    let saved = h.state_mut().run("file.saveBytes", json!({"format": "xlsx"})).unwrap();
    let bytes = gridcraft_engine::io::base64_decode(saved["base64"].as_str().unwrap()).unwrap();
    let (reopened, _) = gridcraft_engine::io::open_bytes("edited.xlsx", &bytes).unwrap();
    assert_eq!(shape_text(&reopened, 0, id), "Saved draft\nSecond paragraph");
    assert_eq!(reopened.sheet(0).unwrap().value(at("B2")), Value::text("cell stays"));

    // Save and Save As must work while the editor still owns keyboard focus.
    let downloaded = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = downloaded.clone();
    h.state_mut().services.download = Some(Box::new(move |_, bytes| *sink.lock().unwrap() = bytes.to_vec()));
    for modifiers in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
        edit_box(&mut h, id);
        replace(&mut h, "Saved from the text editor");
        key(&mut h, Key::S, modifiers);
        let (saved, _) = gridcraft_engine::io::open_bytes("shortcut.xlsx", &downloaded.lock().unwrap()).unwrap();
        assert_eq!(shape_text(&saved, 0, id), "Saved from the text editor");
        downloaded.lock().unwrap().clear();
    }

    h.state_mut().run("home.insertSheet", json!({"name": "Other"})).unwrap();
    let other_id = h.state_mut().run("insert.textBox", json!({"at": "B2", "text": "Other sheet"})).unwrap()["shape"].as_u64().unwrap() as u32;
    h.state_mut().run("sheet.activate", json!({"sheet": 0})).unwrap();
    h.run_steps(3);
    edit_box(&mut h, id);
    replace(&mut h, "Original sheet only");
    h.state_mut().run("sheet.activate", json!({"sheet": 1})).unwrap();
    let wb = &h.state().session.doc().unwrap().wb;
    assert_eq!(shape_text(wb, 0, id), "Original sheet only");
    assert_eq!(shape_text(wb, 1, other_id), "Other sheet");

    h.state_mut().run("file.new", json!({})).unwrap();
    let other_doc_id = h.state_mut().run("insert.textBox", json!({"at": "B2", "text": "Other workbook"})).unwrap()["shape"].as_u64().unwrap() as u32;
    h.state_mut().run("window.activate", json!({"index": 0})).unwrap();
    h.state_mut().run("sheet.activate", json!({"sheet": 0})).unwrap();
    h.run_steps(3);
    edit_box(&mut h, id);
    replace(&mut h, "Original workbook only");
    h.state_mut().run("window.activate", json!({"index": 1})).unwrap();
    let docs = h.state().session.documents();
    assert_eq!(shape_text(&docs[0].wb, 0, id), "Original workbook only");
    assert_eq!(shape_text(&docs[1].wb, 0, other_doc_id), "Other workbook");
    assert_eq!(docs[0].wb.sheet(0).unwrap().value(at("B2")), Value::text("cell stays"));
}

#[test]
fn protected_sheet_refuses_to_open_the_text_box_editor() {
    let (mut h, id) = fixture();
    h.state_mut().session.execute("review.protectSheet", json!({})).unwrap();
    edit_box(&mut h, id);
    assert!(h.state().text_box_editor.is_none(), "a protected sheet's text box must not open an editor");
    assert!(h.state().message.as_ref().is_some_and(|(_, m)| m.contains("protected sheet")));
    assert_eq!(shape(&h, id).text, ORIGINAL);
    assert_cell_unchanged(&h);
}

fn cell_font(h: &Harness) -> (String, f32) {
    let d = h.state().session.doc().unwrap();
    let f = &d.wb.styles.get(d.wb.active().unwrap().style_id(at("B2"))).font;
    (f.name.clone(), f.size)
}

#[test]
/// Home › Font with a text box selected, after typing in it, changes the box's typeface and size
/// (both, one after the other) and leaves the cell under it alone (owner, 2026-11-28).
fn home_font_and_size_format_the_selected_text_box() {
    let (mut h, id) = fixture();
    let cell = cell_font(&h);
    edit_box(&mut h, id);
    replace(&mut h, "Hello there");
    // The ribbon click lands outside the box: the draft is kept, the box stays selected.
    let outside = cell_center(&h, "J15");
    click(&mut h, outside);
    h.state_mut().selected_object = Some(gridcraft_engine::model::ObjRef::new(gridcraft_engine::model::ObjKind::Shape, id));
    h.state_mut().run("home.fontName", json!({"name": "TH Sarabun New"})).unwrap();
    h.state_mut().run("home.fontSize", json!({"size": 24})).unwrap();
    h.state_mut().run("home.bold", json!({})).unwrap();
    h.state_mut().run("home.increaseFontSize", json!({})).unwrap();
    h.run_steps(2);
    let f = &shape(&h, id).format;
    assert_eq!((f.font.as_deref(), f.font_size, f.bold), (Some("TH Sarabun New"), Some(28.0), true));
    assert_eq!(shape(&h, id).text, "Hello there");
    assert_eq!(cell_font(&h), cell, "the cell under the box keeps its font");
    // With no object selected the same buttons format cells again.
    h.state_mut().selected_object = None;
    h.state_mut().session.execute("selection.set", json!({"cell": "B2"})).unwrap();
    h.state_mut().run("home.fontSize", json!({"size": 18})).unwrap();
    assert_eq!(cell_font(&h).1, 18.0);
    assert_eq!(shape(&h, id).format.font_size, Some(28.0));
}

#[test]
/// Home › Alignment with a text box selected lines its text up inside the box, and leaves the
/// cell under it alone (feedback 2026-12-16: left/right did nothing to the box's text).
fn home_alignment_aligns_the_selected_text_box() {
    use gridcraft_engine::model::{HAlign, ShapeTextAlign, ShapeTextAnchor};
    let cell_h = |h: &Harness| {
        let d = h.state().session.doc().unwrap();
        d.wb.styles.get(d.wb.active().unwrap().style_id(at("B2"))).align.h
    };
    let (mut h, id) = fixture();
    let cell = cell_h(&h);
    h.state_mut().selected_object = Some(gridcraft_engine::model::ObjRef::new(gridcraft_engine::model::ObjKind::Shape, id));
    h.state_mut().run("home.alignRight", json!({})).unwrap();
    h.state_mut().run("home.alignBottom", json!({})).unwrap();
    h.run_steps(2);
    let f = &shape(&h, id).format;
    assert_eq!((f.align, f.anchor), (Some(ShapeTextAlign::Right), Some(ShapeTextAnchor::Bottom)));
    h.state_mut().run("home.alignCenter", json!({})).unwrap();
    assert_eq!(shape(&h, id).format.align, Some(ShapeTextAlign::Center));
    assert_eq!(cell_h(&h), cell, "the cell under the box keeps its alignment");
    h.state_mut().selected_object = None;
    h.state_mut().run("home.alignRight", json!({})).unwrap();
    assert_eq!(cell_h(&h), HAlign::Right);
    assert_eq!(shape(&h, id).format.align, Some(ShapeTextAlign::Center));
}

#[test]
/// A rectangle takes typed text on a double-click, and Home › Font formats it like a text box's.
fn shapes_take_typed_text_and_its_font() {
    let (mut h, _) = fixture();
    let rect = h.state_mut().session.execute("insert.shape", json!({"kind": "rectangle", "at": "F4", "width": 200, "height": 100})).unwrap()["shape"]
        .as_u64()
        .unwrap() as u32;
    h.run_steps(2);
    edit_box(&mut h, rect);
    assert_eq!(h.state().text_box_editor.as_ref().map(|ed| ed.id), Some(rect), "double-clicking a shape edits its text");
    event(&mut h, Event::Text("Text in a shape".into()));
    let outside = cell_center(&h, "J20");
    click(&mut h, outside);
    assert_eq!(shape(&h, rect).text, "Text in a shape");
    h.state_mut().selected_object = Some(gridcraft_engine::model::ObjRef::new(gridcraft_engine::model::ObjKind::Shape, rect));
    h.state_mut().run("home.fontName", json!({"name": "Sarabun"})).unwrap();
    h.state_mut().run("home.fontSize", json!({"size": 20})).unwrap();
    let f = &shape(&h, rect).format;
    assert_eq!((f.font.as_deref(), f.font_size), (Some("Sarabun"), Some(20.0)));
}

#[test]
/// Typing with a text box selected (not open for typing) adds the text to the box, as in Excel,
/// not to the active cell behind it (owner, 2026-11-28).
fn typing_on_a_selected_box_types_into_it() {
    let (mut h, id) = fixture();
    h.state_mut().selected_object = Some(gridcraft_engine::model::ObjRef::new(gridcraft_engine::model::ObjKind::Shape, id));
    h.run_steps(2);
    event(&mut h, Event::Text("X".into()));
    assert_eq!(h.state().text_box_editor.as_ref().map(|ed| ed.text.as_str()), Some("First line\nSecond lineX"));
    event(&mut h, Event::Text("Y".into()));
    let outside = cell_center(&h, "J15");
    click(&mut h, outside);
    assert_eq!(shape(&h, id).text, "First line\nSecond lineXY", "the caret stayed after the typed text");
    assert_cell_unchanged(&h);
}

#[test]
/// A double-click on a box that is not selected, with a key typed straight after it, adds the key
/// after the text: the key is not lost, and the word under the pointer is not selected and
/// replaced (owner, 2026-11-28).
fn fast_double_click_then_typing_appends_to_the_text() {
    let (mut h, id) = fixture();
    h.state_mut().selected_object = None;
    h.run_steps(45);
    let p = shape_rect(&h, id).min + vec2(20.0, 8.0);
    pointer(&mut h, p, true);
    pointer(&mut h, p, false);
    pointer(&mut h, p, true);
    h.input_mut().events.push(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.input_mut().events.push(Event::Text("Z".into()));
    h.step();
    h.run_steps(2);
    assert_eq!(h.state().text_box_editor.as_ref().map(|ed| ed.text.as_str()), Some("First line\nSecond lineZ"));
    let outside = cell_center(&h, "J15");
    click(&mut h, outside);
    assert_eq!(shape(&h, id).text, "First line\nSecond lineZ");
    assert_cell_unchanged(&h);
}
