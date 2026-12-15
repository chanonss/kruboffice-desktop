use deckcraft_engine::Session;
use egui::{Color32, Pos2, Rect, pos2};

use super::{Dialog, SlideApp, Ui, Value, check, field, json, vec2};

/// Every match on the slide while Find and Replace is open: KhianKrub's find-highlight yellow.
pub(crate) const HIT_FILL: Color32 = Color32::from_rgba_unmultiplied_const(0xFF, 0xE0, 0x3D, 0x90);
/// The match Find Next stopped at: orange with an edge, so it stands out from the others.
pub(crate) const CURRENT_FILL: Color32 = Color32::from_rgba_unmultiplied_const(0xFF, 0x96, 0x1E, 0x8C);
pub(crate) const CURRENT_EDGE: Color32 = Color32::from_rgb(0xE8, 0x59, 0x0C);

/// What the open Find and Replace dialog searches for, or `None` while it has no text.
pub(crate) fn query(d: &Dialog) -> Option<Value> {
    let text = d.fields.get("text").filter(|t| !t.is_empty())?;
    let on = |k: &str| d.fields.get(k).is_some_and(|v| v == "1");
    Some(json!({"text": text, "matchCase": on("matchCase"), "wholeWords": on("wholeWords"), "except": except_list(d)}))
}

/// The exception words of the dialog (REPLEX.1), kept one per line in its `except` field.
pub(crate) fn except_list(d: &Dialog) -> Vec<String> {
    d.fields.get("except").map(|t| t.lines().filter(|w| !w.is_empty()).map(str::to_owned).collect()).unwrap_or_default()
}

/// The exception words card (REPLEX.1): Thai has no spaces between words, so replacing ข้า would
/// also change ข้าพเจ้า and ข้าว. Matches inside these words are skipped. Chips remove a word, the
/// field adds one (Enter, or a pasted list), and on Replace the words of the presentation that
/// contain Find what are offered with one click. The list is kept for the next time the dialog
/// opens. Returns whether Enter was pressed in the field (so it doesn't also run Find Next).
fn except_words(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog, replace_mode: bool, what: &str, case: bool) -> bool {
    let keep = egui::Id::unique("phut_find_except");
    if !d.fields.contains_key("except") {
        let saved: String = ui.ctx().data(|m| m.get_temp(keep)).unwrap_or_default();
        d.fields.insert("except".into(), saved);
    }
    let mut except = except_list(d);
    let mut input = d.get("exceptInput", "");
    let mut enter = false;
    let title = if replace_mode { tl!("Don't replace inside these words (exceptions)") } else { tl!("Don't find inside these words (exceptions)") };
    ui.add_space(4.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(title);
        ui.horizontal_wrapped(|ui| {
            let mut remove = None;
            for (k, w) in except.iter().enumerate() {
                let chip = egui::Button::new(format!("{w}  ×")).small().corner_radius(10.0).fill(ui.visuals().selection.bg_fill.gamma_multiply(0.35));
                if ui.add(chip).on_hover_text(tl!("Remove")).clicked() {
                    remove = Some(k);
                }
            }
            if let Some(k) = remove {
                except.remove(k);
            }
            let r = ui.add(egui::TextEdit::singleline(&mut input).hint_text(tl!("Type a word and press Enter…")).desired_width(170.0));
            let entered = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if entered || input.contains([',', ';', '\n']) {
                enter = entered;
                for w in krub_thai_find::parse_list(&input) {
                    if !except.contains(&w) && except.len() < krub_thai_find::MAX_EXCEPT {
                        except.push(w);
                    }
                }
                input.clear();
                if entered {
                    r.request_focus();
                }
            }
        });
        if !except.is_empty() && !what.is_empty() {
            let hint = crate::i18n::fmt(tl!("Matches of “{text}” inside these words are skipped."), &[("text", what)]);
            ui.label(egui::RichText::new(hint).small().weak());
        }
        if replace_mode && !what.trim().is_empty() {
            // Read again when the search or the presentation changes, not every frame.
            let rev = app.session.active().map_or(0, |st| st.revision);
            let key = format!("{what}\u{1}{case}\u{1}{rev}");
            if d.fields.get("suggestKey") != Some(&key) {
                let list = app.session.execute("text.containingWords", &json!({"text": what, "matchCase": case, "limit": 6})).ok();
                d.fields.insert("suggest".into(), list.map(|v| v["words"].to_string()).unwrap_or_default());
                d.fields.insert("suggestKey".into(), key);
            }
            let list: Vec<(String, u64)> = serde_json::from_str::<Value>(&d.get("suggest", "[]"))
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|w| Some((w["word"].as_str()?.to_string(), w["count"].as_u64().unwrap_or(0))))
                .collect();
            if !list.is_empty() {
                ui.add_space(4.0);
                let head = crate::i18n::fmt(tl!("Words in the presentation that contain “{text}”"), &[("text", what)]);
                ui.label(egui::RichText::new(head).small());
                let mut add = None;
                egui::Grid::new("find_except_suggest").num_columns(3).spacing([12.0, 2.0]).show(ui, |ui| {
                    for (w, n) in &list {
                        ui.label(w.as_str());
                        ui.label(egui::RichText::new(crate::i18n::fmt(tl!("{count} places"), &[("count", &n.to_string())])).small().weak());
                        if except.contains(w) {
                            ui.label(egui::RichText::new(tl!("Excepted")).small().color(Color32::from_rgb(0x2D, 0x7A, 0x3E)));
                        } else if ui.small_button(format!("+ {}", tl!("Except"))).clicked() {
                            add = Some(w.clone());
                        }
                        ui.end_row();
                    }
                });
                if let Some(w) = add {
                    except.push(w);
                }
            }
        }
    });
    let joined = except.join("\n");
    ui.ctx().data_mut(|m| m.insert_temp(keep, joined.clone()));
    d.fields.insert("except".into(), joined);
    d.fields.insert("exceptInput".into(), input);
    enter
}

/// The matches the canvas shades while Find and Replace is open, found again only when the
/// presentation or the search changes (not every frame).
#[derive(Default)]
pub struct FindHits {
    key: Option<(u64, u64, String)>,
    list: Vec<Value>,
    /// The current match's place on screen this frame (the `cur` it belongs to, its rect), so
    /// the dialog can move off it.
    pub(crate) current: Option<(String, Rect)>,
}

impl FindHits {
    /// Every match of `q` in the active presentation (as `text.find` gives them).
    pub(crate) fn matches(&mut self, session: &mut Session, q: &Value) -> &[Value] {
        let key = session.active().map(|st| (st.uid, st.revision, q.to_string()));
        if key.is_none() {
            self.list.clear();
        } else if self.key != key {
            self.list = session.execute("text.find", q).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        }
        self.key = key;
        &self.list
    }

    /// Forget the matches once the dialog is closed.
    pub(crate) fn clear(&mut self) {
        self.key = None;
        self.list.clear();
        self.current = None;
    }
}

/// Where Find and Replace opens and goes: at the top right of the window rather than over the
/// middle of the slide, free to drag anywhere (egui keeps the place for the next time), and
/// moved off the current match when Find Next stops under it.
pub(super) fn place<'a>(
    ctx: &egui::Context,
    id: egui::Id,
    d: &mut Dialog,
    current: Option<&(String, Rect)>,
    w: egui::Window<'a>,
) -> egui::Window<'a> {
    let screen = ctx.content_rect();
    let w = w.default_pos(pos2(screen.right() - 420.0, screen.top() + 170.0));
    let Some((key, hit)) = current else { return w };
    if d.fields.get("dodged") == Some(key) {
        return w;
    }
    d.fields.insert("dodged".into(), key.clone());
    if let Some(win) = ctx.memory(|m| m.area_rect(id)).filter(|win| win.expand(8.0).intersects(*hit)) {
        // Straight into the window's remembered place: a window dragged by its title bar takes
        // its place from there and ignores `current_pos`.
        let to = dodge(screen, win, *hit);
        if let Some(mut state) = egui::AreaState::load(ctx, id) {
            state.set_left_top_pos(to);
            ctx.memory_mut(|m| m.areas_mut().set_state(egui::LayerId::new(egui::Order::Middle, id), state));
        }
    }
    w
}

/// Where the dialog (now at `win`) goes to leave `hit` in sight: below it, else above it, else
/// beside it, staying on `screen`.
pub(crate) fn dodge(screen: Rect, win: Rect, hit: Rect) -> Pos2 {
    const GAP: f32 = 16.0;
    let (w, h) = (win.width(), win.height());
    if hit.bottom() + GAP + h <= screen.bottom() {
        pos2(win.left(), hit.bottom() + GAP)
    } else if hit.top() - GAP - h >= screen.top() {
        pos2(win.left(), hit.top() - GAP - h)
    } else if hit.left() - GAP - w >= screen.left() {
        pos2(hit.left() - GAP - w, win.top())
    } else {
        pos2((hit.right() + GAP).min(screen.right() - w).max(screen.left()), win.top())
    }
}

/// Home › Find / Replace: step through matches (slide text, table cells, notes) or replace them.
pub(super) fn find_dialog(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let replace_mode = d.get("replace", "0") == "1";
    // "Find what:" has the keyboard when the dialog opens, so Ctrl+F and typing finds (#951).
    let mut what = d.get("text", "");
    ui.horizontal(|ui| {
        ui.add_sized(vec2(120.0, 20.0), egui::Label::new(tl!("Find what:")));
        let r = ui.add(egui::TextEdit::singleline(&mut what).desired_width(180.0));
        // Enter finds the next match and leaves the keyboard here, so the search can be changed.
        if !d.fields.contains_key("focused") || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
            r.request_focus();
            d.fields.insert("focused".into(), "1".into());
        }
    });
    d.fields.insert("text".into(), what);
    if replace_mode {
        field(ui, d, tl!("Replace with:"), "with", "");
    }
    let case_now = d.get("matchCase", "0") == "1";
    let what_now = d.get("text", "");
    let enter_in_except = except_words(app, ui, d, replace_mode, &what_now, case_now);
    let case = check(ui, d, tl!("Match case"), "matchCase", false);
    let whole = check(ui, d, tl!("Find whole words only"), "wholeWords", false);
    let text = d.get("text", "");
    let q = json!({"text": text, "matchCase": case, "wholeWords": whole, "except": except_list(d)});
    let mut close = false;
    let mut find_next = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let has = !text.is_empty();
        if ui.add_enabled(has, egui::Button::new(tl!("Find Next"))).clicked()
            || (has && !enter_in_except && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            find_next = true;
        }
        if replace_mode {
            if ui.add_enabled(has, egui::Button::new(tl!("Replace"))).clicked() {
                let cur: Option<Value> = serde_json::from_str(&d.get("cur", "")).ok();
                if let Some(at) = cur {
                    let mut p = q.clone();
                    p["with"] = json!(d.get("with", ""));
                    p["at"] = at;
                    if app.session.execute("text.replace", &p).is_ok() {
                        let n = d.get("next", "1").parse::<usize>().unwrap_or(1);
                        d.fields.insert("next".into(), n.saturating_sub(1).to_string());
                    }
                }
                find_next = true;
            }
            if ui.add_enabled(has, egui::Button::new(tl!("Replace All"))).clicked() {
                let mut p = q.clone();
                p["with"] = json!(d.get("with", ""));
                let msg = match app.session.execute("text.replace", &p) {
                    Ok(v) if v.get("skipped").and_then(Value::as_u64).unwrap_or(0) > 0 => crate::i18n::fmt(
                        tl!("All done. Replaced {count}, skipped {skipped} inside exception words."),
                        &[
                            ("count", &v.get("replaced").and_then(Value::as_u64).unwrap_or(0).to_string()),
                            ("skipped", &v.get("skipped").and_then(Value::as_u64).unwrap_or(0).to_string()),
                        ],
                    ),
                    Ok(v) => crate::i18n::fmt(
                        tl!("Replaced {count} occurrence(s)."),
                        &[("count", &v.get("replaced").and_then(Value::as_u64).unwrap_or(0).to_string())],
                    ),
                    Err(_) => crate::i18n::fmt(tl!("PhutKrub can't find “{text}”."), &[("text", &text)]),
                };
                d.fields.insert("status".into(), msg);
                d.fields.remove("cur");
            }
        } else if ui.button(tl!("Replace…")).clicked() {
            d.fields.insert("replace".into(), "1".into());
        }
        if ui.button(tl!("Close")).clicked() {
            close = true;
        }
    });
    if find_next {
        let list = app.session.execute("text.find", &q).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        if list.is_empty() {
            d.fields.insert("status".into(), crate::i18n::fmt(tl!("PhutKrub can't find “{text}”."), &[("text", &text)]));
            d.fields.remove("cur");
        } else {
            let n = d.get("next", "0").parse::<usize>().unwrap_or(0) % list.len();
            let m = &list[n];
            let _ = app.run("slide.go", json!({"index": m.get("slide").cloned().unwrap_or_default()}));
            if let Some(id) = m.get("shape").filter(|v| !v.is_null()) {
                let _ = app.run("edit.select", json!({"ids": [id]}));
            }
            d.fields.insert("cur".into(), m.to_string());
            d.fields.insert("next".into(), (n + 1).to_string());
            let template = if m.get("shape").is_some_and(Value::is_null) {
                tl!("Match {n} of {count} on slide {slide} (notes).")
            } else {
                tl!("Match {n} of {count} on slide {slide}.")
            };
            let slide = m.get("slide").and_then(Value::as_u64).unwrap_or(0) + 1;
            d.fields.insert(
                "status".into(),
                crate::i18n::fmt(template, &[("n", &(n + 1).to_string()), ("count", &list.len().to_string()), ("slide", &slide.to_string())]),
            );
        }
    }
    let status = d.get("status", "");
    if !status.is_empty() {
        ui.add_space(4.0);
        ui.label(status);
    }
    close
}
