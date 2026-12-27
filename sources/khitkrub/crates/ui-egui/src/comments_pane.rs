//! The Comments pane: the list the three KrubOffice apps share (`krub_icons::comment_pane`; owner,
//! 2026-12-22) with the active sheet's comments and notes. The selected card is the active cell's.

use egui::Ui;
use gridcraft_engine::core::CellRef;
use krub_icons::comment_pane::{self, Action, Card, Pane, Reply};
use serde_json::json;

use crate::SheetApp;

/// The cell a card stands for, as its key and back.
fn key(c: CellRef) -> u64 {
    (u64::from(c.row) << 32) | u64::from(c.col)
}

fn cell(key: u64) -> CellRef {
    CellRef::new((key >> 32) as u32, (key & 0xFFFF_FFFF) as u32)
}

/// Where the cell of the comment being written is kept: the workbook, the sheet and the cell.
fn draft_id() -> egui::Id {
    egui::Id::unique("gridcraft.comment_draft")
}

pub(crate) fn show(app: &mut SheetApp, ui: &mut Ui) {
    let lang = crate::i18n::current(ui.ctx());
    let Some(d) = app.session.active() else { return };
    let (at, place) = (d.selection.active, (d.uid, d.wb.active_sheet()));
    let Some(sh) = d.wb.active() else { return };
    let cards: Vec<Card> = sh
        .comments
        .iter()
        .map(|(c, m)| Card {
            key: key(*c),
            author: m.author.clone(),
            when: m.dates.first().map(|d| comment_pane::stamp(d)).unwrap_or_default(),
            badge: c.a1(),
            text: m.text.clone(),
            resolved: m.resolved,
            note: !m.threaded,
            editable: true,
            replies: m
                .replies
                .iter()
                .enumerate()
                .map(|(i, (author, text))| Reply {
                    key: None,
                    author: author.clone(),
                    when: m.dates.get(i + 1).map(|d| comment_pane::stamp(d)).unwrap_or_default(),
                    text: text.clone(),
                })
                .collect(),
            ..Card::default()
        })
        .collect();
    // A comment being written belongs to its sheet: it is put away on another one.
    let draft: Option<((u64, usize), CellRef)> = ui.data(|d| d.get_temp(draft_id()));
    let draft = draft.filter(|(p, _)| *p == place).map(|(_, c)| c);
    let badge = draft.map(|c| c.a1());
    let pane = Pane { cards: &cards, selected: sh.comments.contains_key(&at).then(|| key(at)), draft: badge.as_deref() };
    for action in comment_pane::show(ui, &pane, &|s| lang.tr(s).to_string()) {
        if !matches!(action, Action::Select(_)) {
            // The Enter that finished the box was the box's: it must not move the active cell.
            ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Ime(_))));
            crate::grid::hold_typing(ui.ctx());
        }
        let threaded = |k: u64| cards.iter().find(|c| c.key == k).is_none_or(|c| !c.note);
        match action {
            // A cell holds one comment: on a cell that has one, New Comment edits it.
            Action::New => match cards.iter().find(|c| c.key == key(at)) {
                Some(c) => comment_pane::start_edit(ui.ctx(), c.key, &c.text),
                None => {
                    ui.data_mut(|d| d.insert_temp(draft_id(), (place, at)));
                    comment_pane::start_draft(ui.ctx(), "");
                }
            },
            Action::Drafted(text) => {
                ui.data_mut(|d| d.remove::<((u64, usize), CellRef)>(draft_id()));
                if let (Some(c), Some(text)) = (draft, text) {
                    app.run_or_alert("review.newComment", json!({"cell": c.a1(), "text": text}));
                    go_to(app, c);
                }
            }
            Action::Select(k) => go_to(app, cell(k)),
            Action::Edit(k, text) => {
                // The command keeps the replies, the dates and the author.
                let id = if threaded(k) { "review.newComment" } else { "review.newNote" };
                app.run_or_alert(id, json!({"cell": cell(k).a1(), "text": text}));
            }
            Action::Reply(k, text) => app.run_or_alert("review.replyComment", json!({"cell": cell(k).a1(), "text": text})),
            Action::Resolve(k, on) => app.run_or_alert("review.resolveComment", json!({"cell": cell(k).a1(), "resolved": on})),
            Action::Delete(k) => app.run_or_alert("review.deleteComment", json!({"cell": cell(k).a1()})),
        }
    }
}

fn go_to(app: &mut SheetApp, c: CellRef) {
    let _ = app.run("selection.set", json!({"cell": c.a1()}));
    app.grid.ensure_visible = true;
}
