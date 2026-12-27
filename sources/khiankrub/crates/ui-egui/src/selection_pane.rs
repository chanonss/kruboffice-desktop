//! The Selection pane (Layout › Selection Pane): the list the three KrubOffice apps share
//! (`krub_icons::selection_pane`; owner, 2026-12-22) with the document's floating objects. Tables
//! and bookmarks stay in Navigation › Objects. It neither hides nor renames.

use egui::Ui;
use krub_icons::selection_pane::{self, Action, Can, Caps, Row, State};
use serde_json::json;
use wordcraft_doc::{InlineObject, StoryRef};
use wordcraft_engine::cmd::objects::{all_objects, object_lock_refuses, picked_objects};

use crate::WordApp;

pub(crate) fn show(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Selection") {
        app.selection_pane = false;
        return;
    }
    let all = all_objects(&app.session);
    let picked = picked_objects(&app.session);
    let mut rows: Vec<Row> = Vec::new();
    // Front-most first: what is over the text, then what is behind it. A row's key is the number
    // the select commands know the object by.
    for behind in [false, true] {
        for pos in app.session.doc.float_stack(StoryRef::Body, behind, true).iter().rev() {
            let Some((i, (_, o))) = all.iter().enumerate().find(|(_, (p, _))| p == pos) else { continue };
            let frame = o.frame().map(|(_, _, f)| f);
            rows.push(Row {
                key: i as u64,
                name: name(i, o),
                dimmed: frame.is_some_and(|f| f.hidden),
                locked: frame.is_some_and(|f| f.locked),
                selected: picked.contains(pos),
                ..Row::default()
            });
        }
    }
    let on = |id: &str| !object_lock_refuses(&app.session, id) && crate::widgets::enabled(app, id);
    let some = rows.iter().any(|r| r.selected);
    let can = Can {
        order: some && on("arrange.bringToFront"),
        group: some && on("arrange.group"),
        ungroup: some && on("arrange.ungroup"),
        delete: some && !rows.iter().any(|r| r.selected && r.locked),
    };
    let state_id = egui::Id::new("selection_pane_state");
    let mut st: State = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();
    st.bind(app.session.document_id());
    let caps = Caps { many: true, group: true, ..Caps::default() };
    let empty = tl!("There are no floating objects in this document.");
    let actions =
        egui::ScrollArea::vertical().show(ui, |ui| selection_pane::show(ui, &rows, caps, can, &mut st, empty, &|s| tl!(s).to_string())).inner;
    ui.data_mut(|d| d.insert_temp(state_id, st));
    for action in actions {
        match action {
            Action::Select { keys, toggle, add } => {
                if !toggle
                    && !add
                    && let Some(first) = keys.first()
                {
                    select(app, *first);
                }
                let rest: Vec<u64> = match (toggle, add) {
                    (true, _) => keys,
                    // Adding an object that is selected would take it out.
                    (_, true) => keys.into_iter().filter(|k| !rows.iter().any(|r| r.key == *k && r.selected)).collect(),
                    _ => keys.into_iter().skip(1).collect(),
                };
                if !rest.is_empty() {
                    let _ = app.run("select.addObject", json!({"objects": rest}));
                }
            }
            // The commands act on the selection, so the row's object is selected first.
            Action::Lock(key, on) => {
                select(app, key);
                let _ = app.run("shape.lock", json!({"locked": on}));
            }
            Action::Order(order, key) => {
                if let Some(key) = key {
                    select(app, key);
                }
                let _ = app.run(order.command(), json!({}));
            }
            Action::Group => {
                let _ = app.run("arrange.group", json!({}));
            }
            Action::Ungroup => {
                let _ = app.run("arrange.ungroup", json!({}));
            }
            Action::Delete => {
                let _ = app.run("object.delete", json!({}));
            }
            _ => {}
        }
    }
}

/// Selects one object and brings its page into view.
fn select(app: &mut WordApp, key: u64) {
    if app.run("select.objects", json!({"index": key})).is_ok() {
        app.canvas.scroll_to_caret = true;
    }
}

/// An object's name: a picture's alternative text, or its kind with its number in the document.
fn name(i: usize, o: &InlineObject) -> String {
    let alt = match o {
        InlineObject::Image { alt, .. } | InlineObject::Graphic { alt, .. } => alt.trim(),
        _ => "",
    };
    if !alt.is_empty() {
        return alt.to_string();
    }
    let kind = match o {
        InlineObject::Image { .. } => "Picture".to_string(),
        InlineObject::Shape { kind: wordcraft_doc::para::ShapeKind::Preset(p), .. } => p.label().to_string(),
        InlineObject::Shape { kind, .. } => selection_pane::words(&format!("{kind:?}")),
        InlineObject::Graphic { graphic, .. } => selection_pane::words(&format!("{:?}", graphic.kind)),
        InlineObject::Group { .. } => "Group of objects".to_string(),
        _ => "Drawing".to_string(),
    };
    format!("{} {}", tl!(kind.as_str()), i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    type Harness = egui_kittest::Harness<'static, WordApp>;

    fn harness() -> Harness {
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        for x in [100, 260, 420] {
            a.run("insert.shape", json!({"kind": "rectangle"})).unwrap();
            a.run("arrange.bounds", json!({"x": x, "y": 200, "width": 80, "height": 40})).unwrap();
            a.run("select.collapse", json!({"end": true})).unwrap();
        }
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        h
    }

    fn names(h: &Harness) -> Vec<String> {
        // As listed, top to bottom.
        let mut v: Vec<(f32, String)> =
            (1..=3).filter_map(|n| h.query_by_label(&format!("Rectangle {n}")).map(|r| (r.rect().top(), format!("Rectangle {n}")))).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }

    fn press(h: &mut Harness, label: &str) {
        h.get_all_by_label(label).max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
        h.run_steps(4);
    }

    /// The ribbon's button opens the pane; it lists the floating objects front-most first, and
    /// selects, orders, locks, groups and deletes them.
    #[test]
    fn the_pane_selects_orders_locks_groups_and_deletes() {
        let mut h = harness();
        h.state_mut().run("ui.selectionPane", json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("selection"));
        assert_eq!(names(&h).len(), 3);
        let first = names(&h);
        press(&mut h, &first[2]);
        assert_eq!(picked_objects(&h.state().session).len(), 1);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("selection"), "the Shape pane doesn't take its place");
        press(&mut h, "Bring to Front");
        assert_eq!(names(&h)[0], first[2]);
        // Locked: Arrange is greyed and the object stays.
        press(&mut h, &format!("Lock {}", first[2]));
        assert!(wordcraft_engine::cmd::objects::selection_locked(&h.state().session));
        press(&mut h, "Delete");
        assert_eq!(all_objects(&h.state().session).len(), 3);
        press(&mut h, &format!("Unlock {}", first[2]));
        // Two objects with Ctrl make a group, which comes apart again.
        h.get_by_label(first[0].as_str()).click_modifiers(egui::Modifiers::COMMAND);
        h.run_steps(4);
        assert_eq!(picked_objects(&h.state().session).len(), 2);
        press(&mut h, "Group");
        assert_eq!(all_objects(&h.state().session).len(), 2);
        press(&mut h, "Ungroup");
        assert_eq!(all_objects(&h.state().session).len(), 3);
        // Delete takes out every selected object.
        let rows = names(&h);
        press(&mut h, &rows[0]);
        h.get_by_label(rows[1].as_str()).click_modifiers(egui::Modifiers::COMMAND);
        h.run_steps(4);
        press(&mut h, "Delete");
        assert_eq!(all_objects(&h.state().session).len(), 1);
        h.state_mut().run("ui.selectionPane", json!({"value": false})).unwrap();
        h.run_steps(4);
        assert_ne!(crate::panes::right_active(&h.ctx), Some("selection"));
    }
}
