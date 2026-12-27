//! Selection pane: every object on the slide, front-most first, groups expanded with their
//! children. The list and its Arrange section are the ones the KrubOffice apps share
//! (`krub_icons::selection_pane`); everything it changes goes through engine commands.

use std::collections::HashSet;

use deckcraft_model::Shape;
use egui::Ui;
use krub_icons::selection_pane::{self, Action, Can, Caps, Row};
use serde_json::json;

use crate::SlideApp;

pub use krub_icons::selection_pane::State;

/// The rows as listed: front-most first, children under their group unless it's folded.
pub fn rows(shapes: &[Shape], selected: &[u32], collapsed: &HashSet<u64>) -> Vec<Row> {
    fn rec(v: &[Shape], up: Option<&Row>, selected: &[u32], collapsed: &HashSet<u64>, out: &mut Vec<Row>) {
        let depth = up.map_or(0, |r| r.depth + 1);
        if depth > 64 {
            return;
        }
        for sh in v.iter().rev() {
            let row = Row {
                key: u64::from(sh.id.0),
                name: sh.name.clone(),
                depth,
                group: sh.is_group(),
                hidden: sh.hidden,
                dimmed: up.is_some_and(|r| r.dimmed || r.hidden),
                locked: sh.locked,
                selected: selected.contains(&sh.id.0),
                parent: up.map(|r| r.key),
            };
            out.push(row.clone());
            if row.group && !collapsed.contains(&row.key) {
                rec(sh.children(), Some(&row), selected, collapsed, out);
            }
        }
    }
    let mut out = vec![];
    rec(shapes, None, selected, collapsed, &mut out);
    out
}

/// Render the Selection Pane and route visibility, order, rename, and selection actions through
/// engine commands.
pub fn show(app: &mut SlideApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    app.selpane.bind(st.uid);
    let selected: Vec<u32> = st.selection.shapes.iter().map(|i| i.0).collect();
    let rows = rows(st.shapes(), &selected, &app.selpane.collapsed);
    let picked: Vec<&Shape> = st.selection.shapes.iter().filter_map(|i| st.shape(*i)).collect();
    let live = !picked.is_empty() && !picked.iter().any(|s| s.locked);
    let can = Can { order: live, group: live && picked.len() > 1, ungroup: live && picked.iter().any(|s| s.is_group()), delete: live };
    let caps = Caps { many: true, hide: true, rename: true, drag: true, group: true };
    let actions =
        selection_pane::show(ui, &rows, caps, can, &mut app.selpane, tl!("There is nothing on this slide."), &|s| crate::i18n::t(s).to_string());
    for action in actions {
        let (id, params) = match action {
            Action::Select { keys, toggle, add } => match (keys.as_slice(), toggle) {
                ([one], true) => ("selection.select", json!({"id": one, "toggle": true})),
                _ => ("selection.select", json!({"ids": keys, "add": add})),
            },
            Action::ShowAll => ("selection.showAll", json!({})),
            Action::HideAll => ("selection.hideAll", json!({})),
            Action::Visible(id, on) => ("shape.visible", json!({"id": id, "visible": on})),
            // The command turns the lock over.
            Action::Lock(id, _) => ("shape.lock", json!({"id": id})),
            Action::Rename(id, name) => ("shape.rename", json!({"id": id, "name": name})),
            Action::Reorder(id, index) => ("arrange.reorder", json!({"id": id, "index": index})),
            Action::Order(order, Some(id)) => (order.command(), json!({"ids": [id]})),
            Action::Order(order, None) => (order.command(), json!({})),
            Action::Group => ("arrange.group", json!({})),
            Action::Ungroup => ("arrange.ungroup", json!({})),
            Action::Delete => ("edit.delete", json!({})),
        };
        let _ = app.run(id, params);
    }
}

#[cfg(test)]
mod ui_tests;
