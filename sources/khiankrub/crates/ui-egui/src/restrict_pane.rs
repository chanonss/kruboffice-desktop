//! The Restrict Editing pane (#412): what is limited (formatting to a selection of styles, editing to
//! one kind), who is excepted, and starting or stopping the protection with an optional password. It
//! runs `review.restrict`, so scripts and agents get the same result without it.

use egui::Ui;
use krub_icons::kit::{self, Choice, Pill};
use krub_icons::parts::Tone;
use serde_json::json;
use wordcraft_engine::Password;

use crate::WordApp;

/// The Restrict Editing pane's own state: what is being set up before protection starts, and
/// the passwords being typed.
#[derive(Clone, Debug, Default)]
pub struct RestrictPane {
    pub open: bool,
    /// 1. Formatting restrictions: limit formatting to a selection of styles.
    pub formatting: bool,
    /// Its style list shown, and the styles allowed (by id); `None` until first shown (all).
    pub show_styles: bool,
    pub allowed: Option<Vec<String>>,
    /// 2. Editing restrictions on, and which (index into [`EDIT_MODES`]).
    pub editing: bool,
    pub mode: usize,
    /// 3. Asking for the password to start (or to stop) protection.
    pub asking: bool,
    pub password: Password,
    pub confirm: Password,
    pub message: String,
}

/// The editing restrictions, with their `review.restrict` modes.
pub const EDIT_MODES: [(&str, &str); 4] =
    [("readOnly", "No changes (read only)"), ("trackedChanges", "Tracked changes"), ("comments", "Comments"), ("forms", "Filling in forms")];

/// The styles the formatting restriction lists, by id and name in the interface's language: paragraph
/// and character styles not hidden.
fn listed_styles(app: &WordApp) -> Vec<(String, String)> {
    use wordcraft_doc::StyleKind;
    let mut v: Vec<(String, String)> = app
        .session
        .doc
        .styles
        .styles
        .iter()
        .filter(|s| matches!(s.kind, StyleKind::Paragraph | StyleKind::Character) && !s.hidden)
        .map(|s| (s.id.clone(), if s.name.is_empty() { s.id.clone() } else { crate::i18n::style_name(s) }))
        .collect();
    v.sort_by_key(|a| a.1.to_lowercase());
    v
}

pub fn show(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Restrict Editing") {
        app.restrict.open = false;
        return;
    }
    let mut st = std::mem::take(&mut app.restrict);
    let enforced = app.session.doc.settings.protection.clone();
    egui::ScrollArea::vertical().id_salt("restrict_pane").auto_shrink([false, false]).show(ui, |ui| match &enforced {
        Some(mode) => enforced_ui(app, ui, &mut st, mode),
        None => setup_ui(app, ui, &mut st),
    });
    app.restrict = st;
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, egui::Id::new(("restrict_pane_section", title)), tl!(title), true, add);
}

/// Two pills side by side; which was clicked.
fn pair(ui: &mut Ui, labels: [&str; 2]) -> Option<usize> {
    let w = kit::col_w(ui, 2);
    let mut clicked = None;
    kit::grid(ui, |ui| {
        for (i, label) in labels.into_iter().enumerate() {
            if Pill::new(tl!(label)).centred().width(w).show(ui).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// What went wrong, if anything did.
fn problem(ui: &mut Ui, message: &str) {
    if !message.is_empty() {
        let color = Tone::Bad.color(ui);
        ui.add_space(4.0);
        ui.add(egui::Label::new(egui::RichText::new(tl!(message)).size(12.0).color(color)).selectable(false).wrap());
    }
}

/// A command's refusal in the pane's words, where they are the person's to read.
fn refusal(e: String) -> String {
    let known = [
        ("the password is incorrect", "The password is incorrect."),
        ("type the document's password", "Type the password to stop the protection."),
        (wordcraft_engine::cmd::protect::UNSUPPORTED_PASSWORD, "This password type isn't supported."),
    ];
    known.iter().find(|(part, _)| e.contains(part)).map_or(e, |(_, shown)| (*shown).to_string())
}

fn setup_ui(app: &mut WordApp, ui: &mut Ui, st: &mut RestrictPane) {
    let styles = listed_styles(app);
    if st.allowed.is_none() {
        // Start from the document's own locked styles.
        let doc = &app.session.doc.styles;
        st.allowed = Some(styles.iter().filter(|(id, _)| !doc.get(id).is_some_and(|s| s.locked)).map(|(id, _)| id.clone()).collect());
    }
    section(ui, "1. Formatting restrictions", |ui| {
        kit::check(ui, &mut st.formatting, tl!("Limit formatting to a selection of styles"));
        if !st.formatting {
            return;
        }
        if Pill::new(tl!("Choose styles…")).on(st.show_styles).centred().show(ui).clicked() {
            st.show_styles = !st.show_styles;
        }
        if st.show_styles {
            let allowed = st.allowed.get_or_insert_with(Vec::new);
            kit::caption(ui, tl!("Checked styles are allowed:"));
            match pair(ui, ["All", "None"]) {
                Some(0) => *allowed = styles.iter().map(|(id, _)| id.clone()).collect(),
                Some(_) => allowed.clear(),
                None => {}
            }
            egui::ScrollArea::vertical().id_salt("restrict_styles").max_height(190.0).auto_shrink([false, true]).show(ui, |ui| {
                for (id, name) in &styles {
                    let mut on = allowed.contains(id);
                    if kit::check(ui, &mut on, name).changed() {
                        if on {
                            allowed.push(id.clone());
                        } else {
                            allowed.retain(|x| x != id);
                        }
                    }
                }
            });
        }
    });
    let mode = EDIT_MODES.get(st.mode).map(|m| m.0).unwrap_or("readOnly");
    section(ui, "2. Editing restrictions", |ui| {
        kit::check(ui, &mut st.editing, tl!("Only allow this kind of editing:"));
        ui.add_enabled_ui(st.editing, |ui| {
            let items: Vec<Choice<usize>> = EDIT_MODES.iter().enumerate().map(|(i, (_, label))| Choice::new(i, tl!(label))).collect();
            let w = ui.available_width();
            if let Some(i) = kit::choose(ui, tl!("Only allow this kind of editing:"), w, Some(st.mode), "", &items).1 {
                st.mode = i;
            }
        });
        if st.editing && matches!(mode, "readOnly" | "comments") {
            ui.add_space(4.0);
            kit::text(ui, tl!("Exceptions (optional)"));
            kit::caption(ui, tl!("Select text, then tick who can still edit it."));
            let (a, b) = app.session.sel.ordered();
            let inside = app.session.doc.perm_ranges().iter().any(|r| r.everyone() && r.start <= a && b <= r.end && r.start.story == a.story);
            let mut everyone = inside;
            let can = inside || a != b;
            if ui.add_enabled_ui(can, |ui| kit::check(ui, &mut everyone, tl!("Everyone"))).inner.changed() {
                let p = if everyone { json!({"exception": "add"}) } else { json!({"exception": "remove"}) };
                if let Err(e) = app.run("review.restrict", p) {
                    st.message = refusal(e);
                }
            }
        }
    });
    section(ui, "3. Start enforcement", |ui| {
        let ready = st.formatting || st.editing;
        if !st.asking {
            let start = |ui: &mut Ui| Pill::new(tl!("Start Enforcing Protection")).icon("lock").centred().show(ui);
            if ui.add_enabled(ready, start).clicked() {
                st.asking = true;
                st.message.clear();
            }
        } else {
            kit::caption(ui, tl!("The password is optional; without it anyone can stop the protection."));
            passwords(ui, st, true);
            match pair(ui, ["OK", "Cancel"]) {
                Some(0) => start(app, st, mode, &styles),
                Some(_) => {
                    st.asking = false;
                    st.password = Password::default();
                    st.confirm = Password::default();
                }
                None => {}
            }
        }
        problem(ui, &st.message);
    });
}

/// OK with the passwords typed: protect the document as set up.
fn start(app: &mut WordApp, st: &mut RestrictPane, mode: &str, styles: &[(String, String)]) {
    if st.password != st.confirm {
        st.message = "The passwords don't match.".to_string();
        st.confirm.as_mut_string().clear();
        return;
    }
    let mut p = json!({"mode": if st.editing { mode } else { "none" }, "formatting": st.formatting, "password": st.password.as_str()});
    if st.formatting {
        let allowed = st.allowed.clone().unwrap_or_default();
        p["lockedStyles"] = json!(styles.iter().filter(|(id, _)| !allowed.contains(id)).map(|(id, _)| id.clone()).collect::<Vec<_>>());
    }
    match app.run("review.restrict", p) {
        Ok(_) => {
            st.asking = false;
            st.message.clear();
        }
        Err(e) => st.message = refusal(e),
    }
    st.password = Password::default();
    st.confirm = Password::default();
}

fn passwords(ui: &mut Ui, st: &mut RestrictPane, confirm: bool) {
    let label = tl!("Password:");
    kit::row(ui, label, |ui, _, w| kit::password_box(ui, egui::Id::new("restrict_pw"), label, st.password.as_mut_string(), w));
    if confirm {
        let label = tl!("Confirm password:");
        kit::row(ui, crate::i18n::tc("text pane", "Confirm password:"), |ui, _, w| {
            kit::password_box(ui, egui::Id::new("restrict_pw_again"), label, st.confirm.as_mut_string(), w)
        });
    }
}

fn enforced_ui(app: &mut WordApp, ui: &mut Ui, st: &mut RestrictPane, mode: &str) {
    kit::text(ui, tl!("Editing in this document is restricted."));
    kit::caption(
        ui,
        tl!(match mode {
            "readOnly" => "The document is read only, except for regions marked editable.",
            "comments" => "Only comments can be added, except in regions marked editable.",
            "trackedChanges" => "Every change is recorded as a tracked change.",
            "forms" => "Only form fields can be filled in.",
            _ => "Only the allowed styles can be applied.",
        }),
    );
    let regions = app.session.doc.perm_ranges().iter().filter(|r| r.everyone() || r.editor.eq_ignore_ascii_case(&app.session.author)).count();
    let fields = app.session.doc.fillable_controls() as u64;
    ui.add_space(8.0);
    if (regions > 0 || fields > 0) && Pill::new(tl!("Find Next Editable Region")).centred().show(ui).clicked() {
        let from = app.session.sel.ordered().1;
        if let Some((a, b)) = wordcraft_engine::cmd::protect::next_region(&app.session, &from) {
            app.session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
            app.canvas.want_focus = true;
        }
    }
    let has_password = !app.session.doc.settings.protect_hash.is_empty();
    if !st.asking {
        let label = if has_password { "Stop Protection…" } else { "Stop Protection" };
        if Pill::new(tl!(label)).icon("lock").centred().show(ui).clicked() {
            if has_password {
                st.asking = true;
                st.message.clear();
            } else {
                stop(app, st);
            }
        }
    } else {
        kit::caption(ui, tl!("Type the password to stop the protection."));
        passwords(ui, st, false);
        match pair(ui, ["OK", "Cancel"]) {
            Some(0) => stop(app, st),
            Some(_) => {
                st.asking = false;
                st.password = Password::default();
            }
            None => {}
        }
    }
    problem(ui, &st.message);
}

fn stop(app: &mut WordApp, st: &mut RestrictPane) {
    let r = app.run("review.restrict", json!({"stop": true, "password": st.password.as_str()}));
    st.password = Password::default();
    match r {
        Ok(_) => {
            st.asking = false;
            st.message.clear();
        }
        Err(e) => st.message = refusal(e),
    }
}
