//! The Selection pane: the list the three KrubOffice apps share (`krub_icons::selection_pane`;
//! owner, 2026-12-22) with the active sheet's objects. One object is selected at a time, and the
//! engine neither hides, renames nor groups them, so the pane doesn't offer it.

use egui::Ui;
use gridcraft_engine::model::{ObjKind, ObjRef, ShapeKind, Sheet};
use krub_icons::selection_pane::{self, Action, Can, Caps, Order, Row, State};
use serde_json::{Value as Json, json};

use crate::SheetApp;

pub(crate) fn show(app: &mut SheetApp, ui: &mut Ui) {
    let lang = crate::i18n::current(ui.ctx());
    let list = app.session.run("arrange.selectionPane", json!({})).unwrap_or(Json::Null);
    let Some(d) = app.session.active() else { return };
    let (uid, sheet) = (d.uid, d.wb.active());
    let mut objects: Vec<ObjRef> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    // Front-most first.
    for it in list.as_array().into_iter().flatten().rev() {
        let id = it["id"].as_u64().and_then(|id| u32::try_from(id).ok());
        let Some(o) = it["kind"].as_str().and_then(ObjKind::parse).zip(id).map(|(k, id)| ObjRef::new(k, id)) else { continue };
        rows.push(Row {
            key: objects.len() as u64,
            name: name(it, o, sheet, lang),
            locked: sheet.and_then(|sh| sh.object_anchor(o)).is_some_and(|a| a.locked),
            selected: app.selected_object == Some(o),
            ..Row::default()
        });
        objects.push(o);
    }
    let live = rows.iter().any(|r| r.selected && !r.locked);
    let can = Can { order: live, delete: live, ..Can::default() };
    let state_id = egui::Id::unique("gridcraft.selection_pane");
    let mut st: State = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();
    st.bind(uid);
    let empty = lang.tr("There are no shapes, pictures or charts on this sheet.");
    let actions = selection_pane::show(ui, &rows, Caps::default(), can, &mut st, empty, &|s| lang.tr(s).to_string());
    ui.data_mut(|d| d.insert_temp(state_id, st));
    let of = |key: u64| usize::try_from(key).ok().and_then(|i| objects.get(i)).copied();
    for action in actions {
        match action {
            Action::Select { keys, .. } => app.selected_object = keys.first().copied().and_then(of),
            Action::Lock(key, on) => {
                if let Some(o) = of(key) {
                    app.run_or_alert("shape.lock", json!({"kind": o.kind.name(), "id": o.id, "locked": on}));
                }
            }
            Action::Order(order, key) => {
                if let Some(o) = key.map_or(app.selected_object, of) {
                    let (id, extreme) = match order {
                        Order::Front => ("arrange.bringForward", "toFront"),
                        Order::Forward => ("arrange.bringForward", ""),
                        Order::Backward => ("arrange.sendBackward", ""),
                        Order::Back => ("arrange.sendBackward", "toBack"),
                    };
                    let mut params = json!({"kind": o.kind.name(), "id": o.id});
                    if !extreme.is_empty() {
                        params[extreme] = json!(true);
                    }
                    app.run_or_alert(id, params);
                }
            }
            Action::Delete => {
                app.delete_selected_object();
            }
            _ => {}
        }
    }
}

/// An object's name in the interface's language: its kind with its number ("Rounded Rectangle 3"),
/// a slicer's caption or a control's name, and a chart's title after its name.
fn name(it: &Json, o: ObjRef, sheet: Option<&Sheet>, lang: crate::i18n::Language) -> String {
    let given = it["name"].as_str().unwrap_or("").to_string();
    let shape = sheet.and_then(|sh| sh.shapes.iter().find(|s| s.id == o.id)).map(|s| s.kind);
    let kind = match (o.kind, shape) {
        (ObjKind::Image, _) => "Picture".to_string(),
        (ObjKind::Chart, _) => "Chart".to_string(),
        (ObjKind::Shape | ObjKind::Equation, Some(ShapeKind::Preset(p))) => p.label().to_string(),
        (ObjKind::Shape | ObjKind::Equation, Some(k)) => selection_pane::words(&format!("{k:?}")),
        _ => return given,
    };
    let shown = format!("{} {}", lang.tr(&kind), o.id);
    match it["title"].as_str().filter(|t| !t.trim().is_empty()) {
        Some(title) => format!("{shown}: {title}"),
        None => shown,
    }
}
