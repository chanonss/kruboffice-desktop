//! The Accessibility pane (the checker's findings, grouped, each a jump and maybe a fix) and the
//! Alt Text pane (the selected object's or table's alternative text).

use egui::Ui;
use krub_icons::kit;
use krub_icons::parts::{self, Tone};
use serde_json::{Value, json};
use wordcraft_doc::Pos;

use crate::WordApp;

/// A section of these panes; folded or open as the person left it.
fn section(ui: &mut Ui, id: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, egui::Id::new(("a11y_pane_section", id)), title, true, add);
}

/// What a kind of drawing is called ([`wordcraft_engine::cmd::accessibility::kind_of`]).
fn kind_name(kind: &str) -> &'static str {
    tl!(match kind {
        "picture" => "Picture",
        "chart" => "Chart or diagram",
        "textBox" => "Text Box",
        "shape" => "Shape",
        "group" => "Group",
        _ => "Object",
    })
}

/// A finding in the interface's language: what is wrong, and how to put it right in plain words. The
/// engine's own words (`issue`, `fix`) are for agents and name commands.
fn wording(issue: &Value) -> (String, &'static str) {
    let n = |i: usize| issue["values"].get(i).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).unwrap_or_default();
    let what = kind_name(issue["what"].as_str().unwrap_or(""));
    let fill = |text: &str| crate::i18n::fmt(tl!(text), &[("what", what), ("a", &n(0)), ("b", &n(1))]);
    let (title, fix) = match issue["rule"].as_str().unwrap_or("") {
        "headingOrder" => {
            (fill("Heading {a} comes after Heading {b}: a level is skipped"), "Use the next heading level down, so the outline has no gaps")
        }
        "linkText" => (fill("A link says only “click here”"), "Say where the link goes, such as the name of the page"),
        "contrast" => {
            (fill("Text is hard to read: contrast {a}:1, {b}:1 needed"), "Use a darker or lighter text colour, or change the shading behind it")
        }
        "docTitle" => (fill("The document has no title"), "Give it a title in the document's properties"),
        "blankParagraphs" => {
            (fill("{a} empty paragraphs in a row"), "Use the space before or after a paragraph, or a page break, instead of empty lines")
        }
        "altText" => (fill("{what} has no alt text"), "Describe it for people who can't see it, or mark it as decorative"),
        "floating" => (fill("{what} isn't in line with the text, so its reading order is unclear"), "Place it in line with the text"),
        "tableAltText" => (fill("The table has no alt text"), "Give it a title or a description"),
        "tableHeader" => (fill("The table has no header row"), "Make its first row a header row"),
        "blankRow" => (fill("Row {a} of a table is empty: it looks like spacing"), "Delete the row and use cell margins or spacing instead"),
        "blankColumn" => (fill("Column {a} of a table is empty: it looks like spacing"), "Delete the column and use cell margins instead"),
        "mergedCells" => (fill("The table has merged cells, which screen readers can lose track of"), "Split the merged cells"),
        // A rule of a newer engine: its own words.
        _ => return (issue["issue"].as_str().unwrap_or("").to_string(), ""),
    };
    (title, tl!(fix))
}

/// Review › Check Accessibility: the findings for the document as it is now, in folding sections by how
/// much they matter, each a card that goes to its place.
pub fn accessibility(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Accessibility") {
        let _ = app.run("view.accessibilityPane", json!({"value": false}));
        return;
    }
    let issues = issues(app, ui);
    if issues.is_empty() {
        kit::caption(ui, tl!("No accessibility issues found."));
        return;
    }
    // The card last clicked, by its finding.
    let picked_id = egui::Id::new("a11y_picked");
    let current = ui.data(|d| d.get_temp::<String>(picked_id));
    let mut picked: Option<(Value, Option<Value>)> = None;
    egui::ScrollArea::vertical().id_salt("a11y_list").auto_shrink([false, false]).show(ui, |ui| {
        for (kind, title, tone) in
            [("error", "Errors ({n})", Tone::Bad), ("warning", "Warnings ({n})", Tone::Warn), ("tip", "Tips ({n})", Tone::Info)]
        {
            let group: Vec<&Value> = issues.iter().filter(|i| i["kind"] == kind).collect();
            if group.is_empty() {
                continue;
            }
            let heading = crate::i18n::fmt(tl!(title), &[("n", &group.len().to_string())]);
            section(ui, kind, &heading, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (k, i) in group.into_iter().enumerate() {
                    let (text, fix) = wording(i);
                    let key = i.to_string();
                    let mut action = None;
                    let bar = tone.color(ui);
                    let card = parts::card(ui, (kind, k), current.as_ref() == Some(&key), Some(bar), |ui| {
                        kit::text(ui, &text);
                        if !fix.is_empty() {
                            kit::caption(ui, fix);
                        }
                        if let Some(a) = i.get("action").filter(|a| a.is_object())
                            && let Some(label) = a["label"].as_str()
                            && kit::Pill::new(tl!(label)).centred().show(ui).clicked()
                        {
                            action = Some(a.clone());
                        }
                    });
                    card.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &text));
                    if action.is_some() || card.clicked() {
                        picked = Some((i.clone(), action));
                    }
                }
            });
        }
    });
    if let Some((issue, action)) = picked {
        ui.data_mut(|d| d.insert_temp(picked_id, issue.to_string()));
        go_to(app, &issue);
        if let Some(a) = action
            && let Some(cmd) = a["command"].as_str()
        {
            let _ = app.run(cmd, a.get("params").cloned().unwrap_or_else(|| json!({})));
        }
    }
}

/// The checker's findings, kept until the document changes.
fn issues(app: &mut WordApp, ui: &Ui) -> Vec<Value> {
    let key = egui::Id::new("a11y_issues");
    let stamp = (app.session.document_id(), app.session.rev());
    if let Some((s, v)) = ui.data(|d| d.get_temp::<((u64, u64), Vec<Value>)>(key))
        && s == stamp
    {
        return v;
    }
    let v = wordcraft_engine::cmd::accessibility::check(&app.session.doc);
    ui.data_mut(|d| d.insert_temp(key, (stamp, v.clone())));
    v
}

/// Select the object an issue is about, or put the caret where it is.
fn go_to(app: &mut WordApp, issue: &Value) {
    if let Some(sel) = issue.get("select").filter(|s| s.is_object()) {
        let _ = app.run("select.range", sel.clone());
    } else if let Some(pos) = issue.get("pos").filter(|p| p.is_object()) {
        let _ = app.run("caret.set", json!({"pos": pos}));
    }
    app.canvas.want_focus = true;
}

/// Alt Text: the selected picture's, shape's, chart's or group's description and decorative mark,
/// or the title and description of the table the caret is in.
pub fn alt_text(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Alt Text") {
        let _ = app.run("view.altTextPane", json!({"value": false}));
        return;
    }
    let tr = |s: &str| crate::i18n::tc("text pane", s).to_string();
    if let Some((pos, obj)) = wordcraft_engine::cmd::objects::selected(&app.session) {
        let now = parts::Alt { text: obj.alt_text().to_string(), title: None, decorative: Some(obj.is_decorative()) };
        let name = kind_name(wordcraft_engine::cmd::accessibility::kind_of(&obj));
        let mut typed = None;
        section(ui, "object", name, |ui| {
            typed = draft(ui, egui::Id::new(("alt_obj", &pos)), &now, &tr);
        });
        if let Some(alt) = typed.filter(|_| still_selected(app, &pos)) {
            if alt.text != now.text {
                let _ = app.run("object.altText", json!({"text": alt.text}));
            }
            if alt.decorative != now.decorative {
                let _ = app.run("object.altText", json!({"decorative": alt.decorative == Some(true)}));
            }
        }
        return;
    }
    let focus = app.session.sel.focus.clone();
    let table = focus
        .path
        .cell()
        .and_then(|(tp, _, _)| app.session.doc.table(focus.story, &tp).map(|t| (tp, t.props.caption.clone(), t.props.description.clone())));
    if let Some((tp, caption, description)) = table {
        let now = parts::Alt { text: description.unwrap_or_default(), title: Some(caption.unwrap_or_default()), decorative: None };
        section(ui, "object", tl!("Table"), |ui| {
            let Some(alt) = draft(ui, egui::Id::new(("alt_table", &tp)), &now, &tr) else { return };
            if alt.title != now.title {
                let _ = app.run("table.altText", json!({"title": alt.title.unwrap_or_default()}));
            }
            if alt.text != now.text {
                let _ = app.run("table.altText", json!({"text": alt.text}));
            }
        });
        return;
    }
    kit::caption(ui, tl!("Select a picture, shape, chart or table to describe it."));
}

fn still_selected(app: &WordApp, pos: &Pos) -> bool {
    wordcraft_engine::cmd::objects::selected(&app.session).is_some_and(|(p, _)| &p == pos)
}

/// The shared alt text boxes for what is called `key`. What is typed stays in egui's memory while a box
/// has the keyboard (a frame's own copy would lose it) and is returned, once, when the box is left.
fn draft(ui: &mut Ui, key: egui::Id, now: &parts::Alt, tr: &dyn Fn(&str) -> String) -> Option<parts::Alt> {
    let kept = ui.data(|d| d.get_temp::<(String, Option<String>)>(key));
    let mut shown = now.clone();
    if let Some((text, title)) = kept {
        shown.text = text;
        shown.title = title;
    }
    let after = parts::alt_text(ui, key, &shown, tr).unwrap_or_else(|| shown.clone());
    let typing = ["title", "text"].iter().any(|b| ui.memory(|m| m.has_focus(key.with(b))));
    // The mark goes in at once, with what was typed.
    if typing && after.decorative == now.decorative {
        ui.data_mut(|d| d.insert_temp(key, (after.text, after.title)));
        return None;
    }
    ui.data_mut(|d| d.remove::<(String, Option<String>)>(key));
    (after != *now).then_some(after)
}
