use krub_icons::kit::{self, Pill};
use krub_icons::parts::{self, Tone};

use super::{SlideApp, Ui, Value, json, run};

/// Review › Compare: the revised copy's slide-level changes; click to go there, Accept to take it,
/// Reject to drop it.
pub(super) fn revisions(app: &mut SlideApp, ui: &mut Ui) {
    let Ok(v) = app.session.execute("review.revisions", &json!({})) else {
        kit::caption(ui, tl!("Compare this presentation with a revised copy from Review › Compare."));
        return;
    };
    let changes = v["changes"].as_array().cloned().unwrap_or_default();
    kit::caption(ui, &crate::i18n::fmtp(tl!("Compared with {}"), &[&(v["name"].as_str().unwrap_or("?"))]));
    if v["byPosition"].as_bool() == Some(true) {
        kit::caption(ui, tl!("Not a copy of this presentation: slides are matched by position."));
    }
    ui.add_space(4.0);
    if changes.is_empty() {
        kit::text(ui, tl!("No differences left."));
    } else {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            for (icon, label, id) in [("check", tl!("Accept All ({})"), "review.accept"), ("close", tl!("Reject All ({})"), "review.reject")] {
                if Pill::new(&crate::i18n::fmtp(label, &[&changes.len()])).icon(icon).width(w).show(ui).clicked() {
                    run(app, id, json!({"all": true}));
                }
            }
        });
        ui.add_space(4.0);
    }
    let here = app.session.active().map(|d| d.selection.slide as u64);
    for (i, c) in changes.iter().enumerate() {
        change_card(app, ui, i, c, here);
        ui.add_space(2.0);
    }
    ui.add_space(6.0);
    let w = ui.available_width();
    if Pill::new(tl!("End Review")).centred().width(w).show(ui).clicked() {
        run(app, "review.endCompare", json!({}));
        app.ui.pane = None;
    }
}

/// One change: a click on its card goes to the slide, gold while that is the slide shown.
fn change_card(app: &mut SlideApp, ui: &mut Ui, i: usize, c: &Value, here: Option<u64>) {
    let slide = c["slide"].as_u64().unwrap_or(0);
    let number = slide.saturating_add(1);
    let kind = c["kind"].as_str().unwrap_or("");
    let (head, tone) = match kind {
        "inserted" => (crate::i18n::fmtp(tl!("Slide inserted after {}"), &[&slide]), Tone::Good),
        "deleted" => (crate::i18n::fmtp(tl!("Slide {} deleted"), &[&number]), Tone::Bad),
        _ => (crate::i18n::fmtp(tl!("Slide {} changed"), &[&number]), Tone::Info),
    };
    let bar = tone.color(ui);
    let mut open = false;
    let mut answer = None;
    let card = parts::card(ui, ("revision", i), kind != "inserted" && here == Some(slide), Some(bar), |ui| {
        let ink = kit::Colors::of(ui).text;
        let title = egui::RichText::new(&head).size(12.5).strong().color(ink);
        open = ui.add(egui::Label::new(title).selectable(false).sense(egui::Sense::click())).clicked();
        for d in c["details"].as_array().into_iter().flatten().filter_map(Value::as_str).take(8) {
            // A slide added or gone tells its title there.
            let d = if matches!(kind, "inserted" | "deleted") { d.to_string() } else { detail(d) };
            kit::caption(ui, &format!("• {d}"));
        }
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            for (icon, label, id) in [("check", tl!("Accept"), "review.accept"), ("close", tl!("Reject"), "review.reject")] {
                if Pill::new(label).icon(icon).width(w).show(ui).clicked() {
                    answer = Some(id);
                }
            }
        });
    });
    if let Some(id) = answer {
        run(app, id, json!({"index": i}));
    } else if open || card.clicked() {
        let max = app.session.active().map(|d| d.doc.slides.len().saturating_sub(1)).unwrap_or(0);
        run(app, "slide.go", json!({"index": (slide as usize).min(max)}));
    }
}

/// A change's detail as the engine words it ("Title 1: text, moved"), in the interface's language;
/// the object's name stays as it is.
fn detail(d: &str) -> String {
    for (end, said) in [
        (" deleted (only in the deck)", tl!("{} deleted (only in the deck)")),
        (" inserted (only in the file)", tl!("{} inserted (only in the file)")),
    ] {
        if let Some(name) = d.strip_suffix(end) {
            return crate::i18n::fmtp(said, &[&name]);
        }
    }
    match d.rsplit_once(": ") {
        Some((name, what)) => format!("{name}: {}", what.split(", ").map(change_word).collect::<Vec<_>>().join(", ")),
        None => change_word(d).to_string(),
    }
}

fn change_word(word: &str) -> &str {
    match word {
        "text" => tl!("text"),
        "text formatting" => tl!("text formatting"),
        "moved" => tl!("moved"),
        "resized" => tl!("resized"),
        "rotated" => tl!("rotated"),
        "flipped" => tl!("flipped"),
        "shape" => tl!("shape"),
        "formatting" => tl!("formatting"),
        "picture" => tl!("picture"),
        "properties" => tl!("properties"),
        "order of objects" => tl!("order of objects"),
        "layout" => tl!("layout"),
        "notes" => tl!("notes"),
        "transition" => tl!("transition"),
        "animations" => tl!("animations"),
        "background" => tl!("background"),
        "hidden" => tl!("hidden"),
        "shown" => tl!("shown"),
        other => other,
    }
}

/// What a thread is known by in the pane: its slide and its place on it.
fn key(slide: usize, index: usize) -> u64 {
    ((slide as u64) << 32) | (index as u64 & 0xFFFF_FFFF)
}

fn place(key: u64) -> (usize, usize) {
    ((key >> 32) as usize, (key & 0xFFFF_FFFF) as usize)
}

/// Where the slide of the comment being written is kept.
fn draft_id() -> egui::Id {
    egui::Id::unique("comment-draft-slide")
}

/// The Comments pane: the list the three KrubOffice apps share (`krub_icons::comment_pane`; owner,
/// 2026-12-22) with every slide's comments.
pub(super) fn comments(app: &mut SlideApp, ui: &mut Ui) {
    use krub_icons::comment_pane::{self, Action, Card, Pane, Reply};
    let Some(st) = app.session.active() else { return };
    let (here, slides) = (st.selection.slide, st.doc.slides.len());
    let badge = |slide: usize| crate::i18n::fmtp(tl!("Slide {}"), &[&(slide + 1)]);
    let mut cards = Vec::new();
    for (si, sl) in st.doc.slides.iter().enumerate() {
        cards.extend(sl.comments.iter().enumerate().map(|(i, c)| {
            Card {
                key: key(si, i),
                author: c.author.clone(),
                initials: c.initials.clone(),
                when: comment_pane::stamp(&c.date),
                badge: badge(si),
                text: c.text.clone(),
                resolved: c.resolved,
                replies: c
                    .replies
                    .iter()
                    .map(|r| Reply { key: None, author: r.author.clone(), when: comment_pane::stamp(&r.date), text: r.text.clone() })
                    .collect(),
                ..Card::default()
            }
        }));
    }
    let draft = ui.data(|d| d.get_temp::<usize>(draft_id())).filter(|s| *s < slides);
    let draft_badge = draft.map(badge);
    let pane = Pane { cards: &cards, selected: app.ui.comment_focus.map(|(s, i)| key(s, i)), draft: draft_badge.as_deref() };
    for action in comment_pane::show(ui, &pane, &|s| crate::i18n::t(s).to_string()) {
        match action {
            Action::New => {
                ui.data_mut(|d| d.insert_temp(draft_id(), here));
                comment_pane::start_draft(ui.ctx(), "");
            }
            Action::Drafted(text) => {
                ui.data_mut(|d| d.remove::<usize>(draft_id()));
                if let (Some(slide), Some(text)) = (draft, text) {
                    let _ = app.run("slide.go", json!({"index": slide}));
                    if let Ok(v) = app.run("comment.add", json!({"text": text}))
                        && let Some(index) = v.get("index").and_then(Value::as_u64)
                    {
                        app.ui.comment_focus = Some((slide, index as usize));
                    }
                }
            }
            Action::Select(k) => {
                let (slide, index) = place(k);
                focus_comment(app, slide, index);
            }
            // The engine has no command that edits a comment, so no card offers it.
            Action::Edit(..) => {}
            Action::Reply(k, text) => {
                let (slide, index) = place(k);
                focus_comment(app, slide, index);
                run(app, "comment.reply", json!({"index": index, "text": text}));
            }
            Action::Resolve(k, on) => {
                let (slide, index) = place(k);
                focus_comment(app, slide, index);
                run(app, "comment.resolve", json!({"index": index, "resolved": on}));
            }
            Action::Delete(k) => {
                let (slide, index) = place(k);
                let _ = app.run("slide.go", json!({"index": slide}));
                if app.run("comment.delete", json!({"index": index})).is_ok() {
                    app.ui.comment_focus = match app.ui.comment_focus {
                        Some((s, i)) if s == slide && i == index => None,
                        Some((s, i)) if s == slide && i > index => Some((s, i - 1)),
                        other => other,
                    };
                }
            }
        }
    }
}

fn focus_comment(app: &mut SlideApp, slide: usize, index: usize) {
    let _ = app.run("slide.go", json!({"index": slide}));
    app.ui.comment_focus = Some((slide, index));
}
