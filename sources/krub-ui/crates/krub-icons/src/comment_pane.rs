//! The Comments pane, the same in every KrubOffice app (owner, 2026-12-22): New Comment, a strip
//! that filters by open or resolved, and a card for each thread with its replies under it. The
//! selected card is gold and holds the reply box and the actions. The app gives its comments as
//! [`Card`]s and runs the [`Action`]s; what is being typed is kept here until it is done.

use egui::{Color32, CornerRadius, FontId, Key, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::compat::Role;
use crate::kit::{self, Colors, Pill, Slot};

/// The English names the module shows, for the apps' translation tables.
pub const NAMES: [&str; 17] = [
    "New Comment",
    "All comments",
    "Unresolved",
    "Resolved",
    "Cell note",
    "Edit",
    "Mark as resolved",
    "Reopen",
    "Delete",
    "Save",
    "Cancel",
    "Reply",
    "Reply…",
    "Write a comment…",
    "No comments yet.",
    "No unresolved comments.",
    "No resolved comments.",
];

/// A reply under a thread. One with a `key` can be edited and deleted by itself.
#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub key: Option<u64>,
    pub author: String,
    pub when: String,
    pub text: String,
}

/// A thread, or a note.
#[derive(Clone, Debug, Default)]
pub struct Card {
    /// What the app knows the thread by; the actions carry it.
    pub key: u64,
    pub author: String,
    /// Empty: made from the author's name.
    pub initials: String,
    /// When it was written, as shown; empty when unknown.
    pub when: String,
    /// Where it is: a page, a cell or a slide.
    pub badge: String,
    pub text: String,
    pub resolved: bool,
    /// A note: marked as one, without replies and not to be resolved.
    pub note: bool,
    pub editable: bool,
    pub replies: Vec<Reply>,
}

/// What the person did. A `key` is a card's or a reply's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// New Comment was clicked.
    New,
    /// The new comment that [`Pane::draft`] asked for: its text, or `None` when given up.
    Drafted(Option<String>),
    /// Select the card and go to its place.
    Select(u64),
    Edit(u64, String),
    Reply(u64, String),
    Resolve(u64, bool),
    Delete(u64),
}

/// Which threads show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Unresolved,
    Resolved,
}

impl Filter {
    const ALL: [Filter; 3] = [Filter::All, Filter::Unresolved, Filter::Resolved];

    fn shows(self, resolved: bool) -> bool {
        match self {
            Filter::All => true,
            Filter::Unresolved => !resolved,
            Filter::Resolved => resolved,
        }
    }
}

/// What the pane shows.
#[derive(Clone, Copy, Default)]
pub struct Pane<'a> {
    pub cards: &'a [Card],
    pub selected: Option<u64>,
    /// A new comment is being written, for the place this badge names.
    pub draft: Option<&'a str>,
}

fn id(what: &str) -> egui::Id {
    crate::pane_ui::id(("krub_comments", what))
}

fn text_id(what: &str, key: u64) -> egui::Id {
    crate::pane_ui::id(("krub_comments", what, key))
}

pub fn filter(ctx: &egui::Context) -> Filter {
    ctx.data(|d| d.get_temp::<Filter>(id("filter"))).unwrap_or_default()
}

pub fn set_filter(ctx: &egui::Context, f: Filter) {
    ctx.data_mut(|d| d.insert_temp(id("filter"), f));
}

/// Starts editing the comment or reply `key`, with the keyboard in its box. What was being typed in
/// another one is saved.
pub fn start_edit(ctx: &egui::Context, key: u64, text: &str) {
    leave_edit(ctx);
    ctx.data_mut(|d| {
        d.insert_temp(id("editing"), key);
        d.insert_temp(text_id("text", key), text.to_string());
    });
    ask_keyboard(ctx, text_id("text", key));
}

/// Whether a box of the pane is about to take the keyboard, so that a page that takes it back after
/// a click elsewhere waits. (Only for a moment: the pane may have closed with the box unseen.)
pub fn wants_keyboard(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(egui::Id, u64)>(id("focus"))).is_some_and(|(_, asked)| now.saturating_sub(asked) < 4)
}

/// Has the box `field` take the keyboard when it is next drawn.
fn ask_keyboard(ctx: &egui::Context, field: egui::Id) {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(id("focus"), (field, now)));
}

/// The comment being edited and the text typed so far.
pub fn editing(ctx: &egui::Context) -> Option<(u64, String)> {
    ctx.data(|d| {
        let key = d.get_temp::<u64>(id("editing"))?;
        Some((key, d.get_temp::<String>(text_id("text", key))?))
    })
}

/// Stops editing, dropping what was typed.
pub fn stop_edit(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        if let Some(key) = d.get_temp::<u64>(id("editing")) {
            d.remove::<String>(text_id("text", key));
        }
        d.remove::<u64>(id("editing"));
    });
}

/// Stops editing and hands what was typed to the next [`show`], which saves it.
fn leave_edit(ctx: &egui::Context) {
    if let Some(edit) = editing(ctx) {
        stop_edit(ctx);
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<(u64, String)>>(id("left")).push(edit));
    }
}

/// `2026-10-12T04:44:00Z` as `2026-10-12 04:44`.
pub fn stamp(iso: &str) -> String {
    iso.chars().take(16).map(|c| if c == 'T' { ' ' } else { c }).collect()
}

/// A Thai vowel written before the consonant it follows in speech.
fn leading_vowel(c: char) -> bool {
    ('\u{0E40}'..='\u{0E44}').contains(&c)
}

/// Up to two letters for the circle: the first of the first two words. A Thai word gives its first
/// consonant, not a vowel written before it.
pub fn initials(author: &str) -> String {
    let first = |w: &str| w.chars().find(|c| c.is_alphanumeric() && !leading_vowel(*c));
    author.split_whitespace().filter_map(first).take(2).flat_map(char::to_uppercase).collect()
}

/// The pane. Returns what the person did in this frame.
pub fn show(ui: &mut Ui, p: &Pane, tr: &dyn Fn(&str) -> String) -> Vec<Action> {
    let mut out = Vec::new();
    if Pill::new(&tr("New Comment")).icon("newComment").centred().show(ui).clicked() {
        out.push(Action::New);
    }
    // A card selected from outside (a marker, Next) must be on the list.
    let picked = p.cards.iter().find(|c| Some(c.key) == p.selected);
    let before = ui.data(|d| d.get_temp::<Option<u64>>(id("selected"))).flatten();
    let moved = p.selected != before;
    if moved {
        // The person went to another card: its edit is saved, not lost.
        let still = |k: u64| picked.is_some_and(|c| c.key == k || c.replies.iter().any(|r| r.key == Some(k)));
        if editing(ui.ctx()).is_some_and(|(k, _)| !still(k)) {
            leave_edit(ui.ctx());
        }
        ui.data_mut(|d| d.insert_temp(id("selected"), p.selected));
        if picked.is_some_and(|c| !filter(ui.ctx()).shows(c.resolved)) {
            set_filter(ui.ctx(), Filter::All);
        }
    }
    for (key, text) in ui.data_mut(|d| d.remove_temp::<Vec<(u64, String)>>(id("left"))).unwrap_or_default() {
        let all = p.cards.iter().flat_map(|c| std::iter::once((Some(c.key), &c.text)).chain(c.replies.iter().map(|r| (r.key, &r.text))));
        if all.into_iter().any(|(k, old)| k == Some(key) && *old != text) {
            out.push(Action::Edit(key, text));
        }
    }
    let f = filter(ui.ctx());
    let names = ["All comments", "Unresolved", "Resolved"].map(tr);
    let slots: Vec<Slot> = Filter::ALL.iter().zip(&names).map(|(k, n)| Slot::text(n, f == *k)).collect();
    let w = ui.available_width();
    if let Some(k) = kit::strip(ui, id("strip"), w, &slots).and_then(|i| Filter::ALL.get(i)) {
        set_filter(ui.ctx(), *k);
    }
    ui.add_space(2.0);
    if let Some(badge) = p.draft {
        crate::parts::card(ui, "draft", true, None, |ui| {
            if !badge.is_empty() {
                kit::caption(ui, badge);
            }
            match write(ui, text_id("draft", 0), &tr("New Comment"), &tr("Write a comment…"), &tr("Save"), &tr("Cancel")) {
                Typed::Done(text) => out.push(Action::Drafted((!text.trim().is_empty()).then_some(text))),
                Typed::Cancelled => out.push(Action::Drafted(None)),
                Typed::No => {}
            }
        });
    }
    let shown: Vec<&Card> = p.cards.iter().filter(|c| f.shows(c.resolved)).collect();
    if shown.is_empty() && p.draft.is_none() {
        ui.add_space(6.0);
        kit::caption(
            ui,
            &tr(match f {
                _ if p.cards.is_empty() => "No comments yet.",
                Filter::Resolved => "No resolved comments.",
                _ => "No unresolved comments.",
            }),
        );
    }
    for c in shown {
        let on = p.selected == Some(c.key);
        let resp = card(ui, c, on, tr, &mut out);
        if on && moved {
            ui.scroll_to_rect(resp.rect, None);
        }
        if resp.clicked() && !on {
            out.push(Action::Select(c.key));
        }
    }
    out
}

fn card(ui: &mut Ui, c: &Card, on: bool, tr: &dyn Fn(&str) -> String, out: &mut Vec<Action>) -> Response {
    let resp = crate::parts::card(ui, ("card", c.key), on, None, |ui| {
        head(ui, c, tr);
        body(ui, c.key, &c.text, false, tr, out);
        for (i, r) in c.replies.iter().enumerate() {
            reply(ui, i, r, on, tr, out);
        }
        if !on || editing(ui.ctx()).is_some_and(|(k, _)| k == c.key || c.replies.iter().any(|r| r.key == Some(k))) {
            return;
        }
        if !c.note {
            answer(ui, c.key, tr, out);
        }
        let (edit, settle, delete) = (tr("Edit"), tr(if c.resolved { "Reopen" } else { "Mark as resolved" }), tr("Delete"));
        let n = 1 + usize::from(c.editable) + usize::from(!c.note);
        let w = kit::col_w(ui, n);
        kit::grid(ui, |ui| {
            if c.editable && Pill::new(&edit).centred().width(w).show(ui).clicked() {
                start_edit(ui.ctx(), c.key, &c.text);
            }
            if !c.note && Pill::new(&settle).centred().width(w).show(ui).clicked() {
                out.push(Action::Resolve(c.key, !c.resolved));
            }
            if Pill::new(&delete).centred().width(w).show(ui).clicked() {
                out.push(Action::Delete(c.key));
            }
        });
    });
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(Role::Button, enabled, on, format!("{}: {}", c.author, c.text)));
    resp
}

/// The circle, the author over the date, and the badge on the right.
fn head(ui: &mut Ui, c: &Card, tr: &dyn Fn(&str) -> String) {
    let k = Colors::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    // Stored initials may start with a Thai vowel written before its consonant.
    let bad = c.initials.trim().is_empty() || c.initials.chars().any(leading_vowel);
    let letters = if bad { initials(&c.author) } else { c.initials.chars().take(2).collect() };
    let at = pos2(r.left() + 13.0, r.center().y);
    ui.painter().circle(at, 13.0, k.gold, Stroke::new(1.0, k.gold_border));
    ui.painter().text(at, egui::Align2::CENTER_CENTER, letters, FontId::proportional(11.0), k.text);
    let mut right = r.right();
    if !c.badge.is_empty() {
        let g = ui.painter().layout_no_wrap(c.badge.clone(), FontId::proportional(11.0), k.text);
        let b = Rect::from_min_max(pos2(right - g.size().x - 14.0, r.top() + 1.0), pos2(right, r.top() + 19.0));
        ui.painter().rect_filled(b, CornerRadius::same(9), k.track);
        ui.painter().galley(b.center() - g.size() / 2.0, g, k.text);
        right = b.left() - 6.0;
    }
    let left = r.left() + 33.0;
    let line = |text: &str, size: f32, ink: Color32, y: f32, to: f32| {
        let rich = egui::RichText::new(text).size(size).color(ink);
        let room = (to - left).max(0.0);
        let g = egui::WidgetText::from(rich).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, FontId::proportional(size));
        ui.painter().galley(pos2(left, y - g.size().y / 2.0), g, ink);
    };
    let mut under: Vec<String> = Vec::new();
    if c.note {
        under.push(tr("Cell note"));
    }
    if !c.when.is_empty() {
        under.push(c.when.clone());
    }
    if c.resolved {
        under.push(tr("Resolved"));
    }
    if under.is_empty() {
        line(&c.author, 12.5, k.text, r.center().y, right);
    } else {
        line(&c.author, 12.5, k.text, r.top() + 7.0, right);
        line(&under.join(" · "), 10.5, k.muted, r.top() + 22.0, r.right());
    }
}

/// The text of a comment or reply, or the box it is edited in.
fn body(ui: &mut Ui, key: u64, text: &str, small: bool, tr: &dyn Fn(&str) -> String, out: &mut Vec<Action>) {
    if editing(ui.ctx()).is_some_and(|(k, _)| k == key) {
        match write(ui, text_id("text", key), &tr("Edit"), &tr("Write a comment…"), &tr("Save"), &tr("Cancel")) {
            Typed::Done(new) => {
                stop_edit(ui.ctx());
                if new != text {
                    out.push(Action::Edit(key, new));
                }
            }
            Typed::Cancelled => stop_edit(ui.ctx()),
            Typed::No => {}
        }
        return;
    }
    let ink = Colors::of(ui).text;
    let font = crate::word_wrap::body(ui, if small { 12.0 } else { 12.5 });
    crate::word_wrap::plain(ui, text, font, ink);
}

/// A reply, set in under its thread with a line on its left.
fn reply(ui: &mut Ui, i: usize, r: &Reply, on: bool, tr: &dyn Fn(&str) -> String, out: &mut Vec<Action>) {
    let k = Colors::of(ui);
    let shown = ui.push_id(("reply", i), |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin { left: 12, ..Default::default() }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            let head = if r.when.is_empty() { r.author.clone() } else { format!("{} · {}", r.author, r.when) };
            kit::caption(ui, &head);
            let key = r.key.unwrap_or(u64::MAX);
            body(ui, key, &r.text, true, tr, out);
            if let Some(key) = r.key.filter(|k| on && editing(ui.ctx()).is_none_or(|(e, _)| e != *k)) {
                let (edit, delete) = (tr("Edit"), tr("Delete"));
                let (edit_name, delete_name) = (format!("{edit}: {}", r.text), format!("{delete}: {}", r.text));
                let w = kit::col_w(ui, 2);
                kit::grid(ui, |ui| {
                    if Pill::new(&edit).name(&edit_name).centred().width(w).show(ui).clicked() {
                        start_edit(ui.ctx(), key, &r.text);
                    }
                    if Pill::new(&delete).name(&delete_name).centred().width(w).show(ui).clicked() {
                        out.push(Action::Delete(key));
                    }
                });
            }
        });
    });
    let at = shown.response.rect;
    ui.painter().vline(at.left() + 3.0, at.y_range(), Stroke::new(2.0, k.hairline));
}

/// The reply box of the selected card: Enter or the button sends.
fn answer(ui: &mut Ui, key: u64, tr: &dyn Fn(&str) -> String, out: &mut Vec<Action>) {
    let field = text_id("reply", key);
    let mut text = ui.data(|d| d.get_temp::<String>(field)).unwrap_or_default();
    let w = ui.available_width();
    let r = kit::text_box(ui, field, &tr("Reply…"), &tr("Reply…"), &mut text, w);
    let entered = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let some = !text.trim().is_empty();
    let sent = some && Pill::new(&tr("Reply")).centred().show(ui).clicked();
    if some && (entered || sent) {
        out.push(Action::Reply(key, std::mem::take(&mut text)));
    }
    ui.data_mut(|d| d.insert_temp(field, text));
}

enum Typed {
    No,
    Done(String),
    Cancelled,
}

/// A box of several lines with Save and Cancel; Escape cancels and Ctrl/Cmd+Enter saves. The text
/// is kept under `field`.
fn write(ui: &mut Ui, field: egui::Id, name: &str, hint: &str, save: &str, cancel: &str) -> Typed {
    let focused = ui.memory(|m| m.has_focus(field));
    // Read before the box, which takes the keys it uses; egui drops the focus itself on Escape.
    let saves = |e: &egui::Event| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.command);
    let (escape, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.events.iter().any(saves)));
    if focused && enter {
        ui.input_mut(|i| i.events.retain(|e| !saves(e)));
    }
    let mut text = ui.data(|d| d.get_temp::<String>(field)).unwrap_or_default();
    let box_ = kit::text_area(ui, field, name, hint, &mut text, 3);
    if ui.data(|d| d.get_temp::<(egui::Id, u64)>(id("focus"))).is_some_and(|(f, _)| f == field) {
        ui.data_mut(|d| d.remove::<(egui::Id, u64)>(id("focus")));
        ui.memory_mut(|m| m.request_focus(field));
    }
    let w = kit::col_w(ui, 2);
    let (mut done, mut gone) = (focused && enter, box_.lost_focus() && escape);
    kit::grid(ui, |ui| {
        done |= Pill::new(save).centred().width(w).show(ui).clicked();
        gone |= Pill::new(cancel).centred().width(w).show(ui).clicked();
    });
    if done || gone {
        ui.data_mut(|d| d.remove::<String>(field));
        return if done { Typed::Done(text) } else { Typed::Cancelled };
    }
    ui.data_mut(|d| d.insert_temp(field, text));
    Typed::No
}

/// Puts the keyboard in the new comment's box, which [`Pane::draft`] shows, with `text` in it.
pub fn start_draft(ctx: &egui::Context, text: &str) {
    let field = text_id("draft", 0);
    ctx.data_mut(|d| d.insert_temp(field, text.to_string()));
    ask_keyboard(ctx, field);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards() -> Vec<Card> {
        let one = |key, resolved, note| Card {
            key,
            author: "สมชาย ใจดี".into(),
            text: format!("text {key}"),
            badge: "B2".into(),
            resolved,
            note,
            editable: true,
            ..Card::default()
        };
        vec![one(1, false, false), one(2, true, false), one(3, false, true)]
    }

    /// One frame with `events`: the actions and every text painted.
    fn frame(ctx: &egui::Context, p: &Pane, events: Vec<egui::Event>) -> (Vec<Action>, Vec<String>) {
        let mut actions = Vec::new();
        let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(280.0, 900.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| actions = show(ui, p, &|s| s.to_string()));
        out.textures_delta.clear();
        let texts = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None });
        (actions, texts.collect())
    }

    #[test]
    fn initials_take_two_words_and_skip_a_leading_vowel() {
        assert_eq!(initials("เกษม แสงทอง คนที่สาม"), "กส");
        assert_eq!(initials("ada lovelace"), "AL");
        assert_eq!(initials(""), "");
        assert_eq!(stamp("2026-10-12T04:44:00Z"), "2026-10-12 04:44");
    }

    #[test]
    fn the_filter_hides_cards_and_a_selection_from_outside_shows_its_card() {
        let ctx = egui::Context::default();
        let list = cards();
        let p = Pane { cards: &list, ..Pane::default() };
        let has = |texts: &[String], t: &str| texts.iter().any(|x| x == t);
        let (_, all) = frame(&ctx, &p, vec![]);
        assert!(has(&all, "text 1") && has(&all, "text 2") && has(&all, "text 3"));
        set_filter(&ctx, Filter::Unresolved);
        let (_, open) = frame(&ctx, &p, vec![]);
        assert!(has(&open, "text 1") && !has(&open, "text 2") && has(&open, "text 3"));
        let (_, picked) = frame(&ctx, &Pane { selected: Some(2), ..p }, vec![]);
        assert!(has(&picked, "text 2"));
        assert_eq!(filter(&ctx), Filter::All);
        let empty = Pane::default();
        assert!(has(&frame(&ctx, &empty, vec![]).1, "No comments yet."));
    }

    #[test]
    fn a_note_has_no_reply_box_and_editing_replaces_the_text() {
        let ctx = egui::Context::default();
        let list = cards();
        let has = |texts: &[String], t: &str| texts.iter().any(|x| x == t);
        let (_, note) = frame(&ctx, &Pane { cards: &list, selected: Some(3), draft: None }, vec![]);
        assert!(!has(&note, "Mark as resolved") && has(&note, "Edit"));
        let p = Pane { cards: &list, selected: Some(1), draft: None };
        assert!(has(&frame(&ctx, &p, vec![]).1, "Mark as resolved"));
        start_edit(&ctx, 1, "text 1");
        frame(&ctx, &p, vec![]);
        frame(&ctx, &p, vec![egui::Event::Text("!".into())]);
        assert_eq!(editing(&ctx).map(|(k, t)| (k, t.len())), Some((1, 7)));
        let enter = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        let (done, _) = frame(&ctx, &p, vec![enter]);
        assert!(matches!(&done[..], [Action::Edit(1, t)] if t.contains('!')), "{done:?}");
        assert_eq!(editing(&ctx), None);
        // Going to another card saves what was being typed.
        start_edit(&ctx, 1, "typed");
        let (left, _) = frame(&ctx, &Pane { selected: Some(3), ..p }, vec![]);
        assert_eq!((left, editing(&ctx)), (vec![Action::Edit(1, "typed".into())], None));
    }
}
