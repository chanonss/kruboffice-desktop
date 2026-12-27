//! The Table of Contents pane (owner, 2026-11-22): one place for the table of contents, the
//! list of figures and the list of tables. References › Manage Table of Contents opens it. At
//! the top, which of the three the document has and on which page; then the one to work on,
//! its layout (general, or the Thai academic report layout) and its settings. A change to a list
//! in the document rebuilds it where it is at once (`references.list`), as the Styles and Table
//! panes change the document; for one not in the document yet the settings wait for Insert at
//! Cursor. It has the shared pane width and section headings.

use egui::{Ui, vec2};
use krub_icons::kit::{self, Choice, Pic, Pill};
use krub_icons::parts;
use serde_json::{Value, json};
use wordcraft_engine::cmd::citations::LabelMode;
use wordcraft_engine::cmd::ref_lists::{Kind, ListInfo, leader_name, list_info};

use crate::WordApp;

/// A section of the pane that folds.
fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, egui::Id::new(("lists_pane_section", title)), tl!(title), true, add);
}

/// The pane's state: whether it is open, the list it shows, settings chosen for lists not in
/// the document yet (the parameters `references.list` will insert them with), and the list the
/// cursor was last in (the pane turns to a list when the cursor goes into it).
#[derive(Default)]
pub struct ListsPane {
    pub open: bool,
    pub kind: usize,
    pending: [serde_json::Map<String, Value>; 3],
    caret: Option<(usize, Option<Kind>)>,
}

impl ListsPane {
    /// Turn to the list the cursor has gone into (body block `block`): only when it enters one,
    /// so another list picked while the cursor stays put keeps showing.
    fn follow_caret(&mut self, session: &wordcraft_engine::Session) {
        let focus = &session.sel.focus;
        let block = (focus.story == wordcraft_doc::StoryRef::Body).then(|| focus.path.0.first().copied().map(|b| b as usize)).flatten();
        let Some(block) = block else {
            self.caret = None;
            return;
        };
        if self.caret.is_some_and(|(b, _)| b == block) {
            return;
        }
        let at = wordcraft_engine::cmd::ref_lists::list_at(session, block);
        let before = self.caret.and_then(|(_, k)| k);
        if let Some(k) = at.filter(|k| Some(*k) != before) {
            self.kind = Kind::ALL.iter().position(|x| *x == k).unwrap_or(self.kind);
        }
        self.caret = Some((block, at));
    }
}

impl ListsPane {
    /// Open on `kind` (or on the one it showed last).
    pub fn open_on(&mut self, kind: Option<Kind>) {
        self.open = true;
        if let Some(k) = kind {
            self.kind = Kind::ALL.iter().position(|x| *x == k).unwrap_or(0);
        }
    }
}

fn kind_icon(k: Kind) -> &'static str {
    match k {
        Kind::Contents => "toc",
        Kind::Figures => "tableOfFigures",
        Kind::Tables => "tableOfTables",
    }
}

/// The settings shown: the list's own, with any chosen for one not inserted yet on top.
fn shown(info: &ListInfo, pending: &serde_json::Map<String, Value>) -> ListInfo {
    let mut v = info.clone();
    if info.block.is_some() {
        return v;
    }
    let s = |k: &str| pending.get(k).and_then(Value::as_str);
    if let Some(l) = s("layout") {
        v.report = l == "report";
        if v.report && v.kind != Kind::Contents {
            v.mode = LabelMode::Number;
            v.column_heading = true;
        }
        v.leader = if v.report { wordcraft_doc::props::TabLeader::None } else { wordcraft_doc::props::TabLeader::Dot };
    }
    if let Some(l) = s("leader") {
        v.leader = wordcraft_engine::cmd::references::leader(l);
    }
    if let Some(n) = pending.get("levels").and_then(Value::as_u64) {
        v.levels = n.clamp(1, 9) as u8;
    }
    if let Some(l) = s("label") {
        v.label = l.to_string();
    }
    if let Some(m) = s("show").and_then(LabelMode::from_name) {
        v.mode = m;
    }
    if let Some(c) = pending.get("columnHeading").and_then(Value::as_bool) {
        v.column_heading = c;
    }
    v
}

pub fn show(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Table of Contents") {
        app.lists_pane.open = false;
        return;
    }
    app.lists_pane.follow_caret(&app.session);
    let infos: Vec<ListInfo> = Kind::ALL.iter().map(|k| list_info(&mut app.session, *k)).collect();
    egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("lists_pane_scroll").show(ui, |ui| {
        section(ui, "In This Document", |ui| {
            for (i, info) in infos.iter().enumerate() {
                if list_row(ui, info, app.lists_pane.kind == i) {
                    app.lists_pane.kind = i;
                }
            }
        });
        app.lists_pane.kind = app.lists_pane.kind.min(2);
        let kind = Kind::ALL[app.lists_pane.kind];
        let info = infos.get(app.lists_pane.kind).cloned().unwrap_or_else(|| list_info(&mut app.session, kind));
        let cur = shown(&info, &app.lists_pane.pending[app.lists_pane.kind]);
        let mut change: Option<(&str, Value)> = None;
        section(ui, "Layout", |ui| {
            let w = kit::col_w(ui, 2);
            kit::grid(ui, |ui| {
                if layout_card(ui, "General", false, !cur.report, w) {
                    change = Some(("layout", json!("general")));
                }
                if layout_card(ui, "Thai Academic Report", true, cur.report, w) {
                    change = Some(("layout", json!("report")));
                }
            });
        });
        section(ui, "Settings", |ui| {
            if kind == Kind::Contents {
                let levels: Vec<String> = (1..=9u8).map(|n| n.to_string()).collect();
                let items: Vec<Choice<u8>> = (1..=9u8).zip(&levels).map(|(n, name)| Choice::new(n, name)).collect();
                if let Some(n) = pick(ui, "Show levels", cur.levels, "", &items) {
                    change = Some(("levels", json!(n)));
                }
            } else {
                let options: &[&str] = if kind == Kind::Tables { &["ตารางที่", "Table"] } else { &["ภาพที่", "Figure"] };
                let own = cur.label.as_str();
                let items: Vec<Choice<&str>> =
                    options.iter().copied().chain((!options.contains(&own)).then_some(own)).map(|o| Choice::new(o, o)).collect();
                if let Some(l) = pick(ui, "Label", own, own, &items) {
                    change = Some(("label", json!(l)));
                }
                kit::caption(ui, tl!("Each line"));
                let example = |mode: LabelMode| match mode {
                    LabelMode::Full => format!("{} 3.1", cur.label),
                    LabelMode::Number => "3.1".to_string(),
                    LabelMode::None => tl!("Title only").to_string(),
                };
                for (mode, name) in [(LabelMode::Full, "Label and number"), (LabelMode::Number, "Number only"), (LabelMode::None, "Neither")] {
                    let text = format!("{} ({})", tl!(name), example(mode));
                    if kit::radio(ui, cur.mode == mode, &text).clicked() && cur.mode != mode {
                        change = Some(("show", json!(mode.name())));
                    }
                }
                if cur.report {
                    let mut c = cur.column_heading;
                    let text = crate::i18n::fmt(tl!("{label} over the numbers"), &[("label", &cur.label)]);
                    if kit::check(ui, &mut c, &text).on_hover_text(tl!("Column heading")).changed() {
                        change = Some(("columnHeading", json!(c)));
                    }
                }
            }
            let now = leader_name(cur.leader);
            let names = [("none", "(none)"), ("dot", "Dots ……"), ("hyphen", "Dashes ------"), ("underscore", "Line ______")];
            let items = names.map(|(k, n)| Choice::new(k, tl!(n)));
            if let Some(k) = pick(ui, "Leader", now, now, &items) {
                change = Some(("leader", json!(k)));
            }
            if cur.report {
                let note = if kind == Kind::Contents {
                    tl!("A centred heading, หน้า over the page numbers, and the heading again with (ต่อ) on each further page. TOC 2 is indented 1.27 cm.")
                } else {
                    tl!("A centred heading, หน้า over the page numbers, and the heading again with (ต่อ) on each further page.")
                };
                kit::caption(ui, note);
            }
            // The styles the list is set in: each level of a table of contents, or the entries
            // of a list of figures or tables, in Modify Style.
            let styles: Vec<String> =
                if kind == Kind::Contents { (1..=cur.levels.max(1)).map(|l| format!("TOC{l}")).collect() } else { vec!["ListEntry".to_string()] };
            let mut modify = None;
            let mut pill = Pill::new(tl!("Modify Style…")).icon("properties");
            if styles.len() > 1 {
                pill = pill.menu();
            }
            let resp = pill.show(ui);
            if styles.len() > 1 {
                egui::Popup::menu(&resp).show(|ui| {
                    ui.set_min_width(180.0);
                    for st in &styles {
                        let name = app.session.doc.styles.get(st).map_or_else(|| st.clone(), crate::i18n::style_name);
                        if kit::list_row(ui, &name, None, false).clicked() {
                            modify = Some(st.clone());
                            ui.close();
                        }
                    }
                });
            } else if resp.clicked() {
                modify = styles.first().cloned();
            }
            if let Some(st) = modify
                && let Some(d) = crate::dialogs::Dialog::modify_style(app, &st)
            {
                app.dialog = Some(d);
            }
        });
        if let Some((k, v)) = change {
            if info.block.is_some() {
                let mut params = serde_json::Map::new();
                params.insert("kind".into(), json!(kind.name()));
                params.insert(k.into(), v);
                let _ = app.run("references.list", Value::Object(params));
            } else {
                let pending = &mut app.lists_pane.pending[app.lists_pane.kind];
                if k == "layout" {
                    pending.remove("leader");
                    pending.remove("show");
                    pending.remove("columnHeading");
                }
                pending.insert(k.into(), v);
            }
        }
        ui.add_space(8.0);
        // Update and Remove in two even columns; Insert at Cursor across the pane.
        let act = |app: &mut WordApp, ui: &mut Ui, icon: &str, label: &str, w: f32, id: &str, params: Value| {
            let on = crate::widgets::enabled(app, id);
            let r = ui.add_enabled(on, |ui: &mut Ui| Pill::new(tl!(label)).icon(icon).width(w).show(ui));
            crate::widgets::command_menu(&r, app, id);
            if r.clicked() {
                crate::widgets::run_from_ribbon(app, id, params);
            }
            r.clicked()
        };
        let (half, full) = (kit::col_w(ui, 2), ui.available_width().floor());
        kit::grid(ui, |ui| {
            if info.block.is_some() {
                act(app, ui, "update", "Update", half, "references.updateLists", json!({}));
                act(app, ui, "delete", "Remove", half, "references.list", json!({"kind": kind.name(), "remove": true}));
            } else {
                let mut params = app.lists_pane.pending[app.lists_pane.kind].clone();
                params.insert("kind".into(), json!(kind.name()));
                if act(app, ui, kind_icon(kind), "Insert at Cursor", full, "references.list", Value::Object(params)) {
                    app.lists_pane.pending[app.lists_pane.kind].clear();
                }
            }
        });
    });
}

/// A setting chosen from a list: `now` is the current one, called `other` when it isn't listed.
/// Returns another one picked.
fn pick<T: PartialEq + Copy>(ui: &mut Ui, label: &str, now: T, other: &str, items: &[Choice<T>]) -> Option<T> {
    let label = tl!(label);
    kit::row(ui, label, |ui, _, w| kit::choose(ui, label, w, Some(now), other, items).1).filter(|v| *v != now)
}

/// A row of "In This Document": the list's icon and name, and its page or "Not inserted";
/// `true` when clicked.
fn list_row(ui: &mut Ui, info: &ListInfo, selected: bool) -> bool {
    let name = tl!(match info.kind {
        Kind::Contents => "Table of Contents",
        Kind::Figures => "List of Figures",
        Kind::Tables => "List of Tables",
    });
    let status = match &info.page {
        Some(p) => crate::i18n::fmt(tl!("Page {page}"), &[("page", p)]),
        None => tl!("Not inserted").to_string(),
    };
    let said = format!("{name}: {status}");
    let row = parts::ListRow::new(name).said(&said).right(&status).pic(Pic::Named(kind_icon(info.kind))).on(selected);
    row.show(ui).response.clicked()
}

/// A layout choice as a tile: a hint of how its page numbers look, over its name; `true` when
/// another one is picked.
fn layout_card(ui: &mut Ui, name: &str, report: bool, on: bool, w: f32) -> bool {
    let hint = if report { "หน้า · (ต่อ)" } else { "1.1 ………… 5" };
    let resp = parts::preview_tile(ui, vec2(w, 58.0), tl!(name), tl!(name), on, |ui, r| {
        let c = kit::Colors::of(ui);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, hint, egui::FontId::proportional(11.5), c.muted);
    });
    resp.clicked() && !on
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::{Path, Pos, StoryRef};
    use wordcraft_engine::{Selection, Session};

    fn caret_at(s: &mut Session, block: usize) {
        s.sel = Selection::caret(Pos { story: StoryRef::Body, path: Path::top(block), off: 0 });
    }

    /// The pane turns to the list the cursor goes into, and keeps a list picked by hand while the
    /// cursor stays where it is.
    #[test]
    fn the_pane_follows_the_list_the_cursor_is_in() {
        let mut s = Session::new(wordcraft_doc::Document::from_text(""));
        for t in ["ตารางที่", "ภาพที่"] {
            s.run("references.caption", &json!({"label": t, "text": "ก"})).unwrap();
            s.run("text.newParagraph", &json!({})).unwrap();
        }
        s.run("caret.docStart", &json!({})).unwrap();
        s.run("references.list", &json!({"kind": "figures", "layout": "report"})).unwrap();
        s.run("caret.docStart", &json!({})).unwrap();
        s.run("references.list", &json!({"kind": "tables", "layout": "report"})).unwrap();
        let fig = list_info(&mut s, Kind::Figures).block.unwrap();
        let tab = list_info(&mut s, Kind::Tables).block.unwrap();
        let mut pane = ListsPane::default();
        let kind = |p: &ListsPane| Kind::ALL[p.kind];

        caret_at(&mut s, fig);
        pane.follow_caret(&s);
        assert_eq!(kind(&pane), Kind::Figures);
        // Picked by hand while the cursor stays in the list of figures: kept.
        pane.kind = 0;
        caret_at(&mut s, fig + 1);
        pane.follow_caret(&s);
        assert_eq!(kind(&pane), Kind::Contents);
        // Into the list of tables: turns to it.
        caret_at(&mut s, tab);
        pane.follow_caret(&s);
        assert_eq!(kind(&pane), Kind::Tables);
        // Out of the lists: unchanged.
        let last = s.doc.body.len() - 1;
        caret_at(&mut s, last);
        pane.follow_caret(&s);
        assert_eq!(kind(&pane), Kind::Tables);
    }
}
