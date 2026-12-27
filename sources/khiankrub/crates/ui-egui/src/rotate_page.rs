//! Layout › Rotate This Page (`ui.rotatePage`): marks the page the caret is on in yellow, draws the
//! shape it will have as a dashed outline, and asks. Only the answer turns it (`layout.rotatePage`).
//! The mark follows the caret to another page; an edit, Escape or Cancel takes it away.

use egui::{Pos2, Rect, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use wordcraft_engine::cmd::rotate_page::{Preview, preview};

use crate::WordApp;
use crate::theme::{PAGE_MARK, PAGE_MARK_EDGE, Tokens, regular, semibold};
use krub_icons::kit::{self, Pill};

/// How long "Page 2 is now landscape" stays, in milliseconds.
const DONE_MS: f64 = 8000.0;

/// What the bar over the page says.
#[derive(Clone, Debug)]
pub(crate) enum Notice {
    /// The marked pages, for the document as it was and the caret where it was.
    Ask { what: Preview, rev: u64, caret: wordcraft_doc::Pos },
    /// The pages just turned, with Undo, until `until` or the next change.
    Done { what: Preview, rev: u64, until: f64 },
}

/// Whether the pages are marked and the question is up.
pub fn asking(app: &WordApp) -> bool {
    matches!(app.canvas.rotate_page, Some(Notice::Ask { .. }))
}

/// Whether page `i` is marked.
pub(crate) fn marks(app: &WordApp, i: usize) -> bool {
    matches!(&app.canvas.rotate_page, Some(Notice::Ask { what, .. }) if (what.first..=what.last).contains(&i))
}

/// The button's name (English): a page turned before goes back.
pub fn label(app: &WordApp) -> &'static str {
    let s = wordcraft_engine::cmd::page::sect(&app.session);
    match (s.turned, s.landscape) {
        (false, _) => "Rotate This Page",
        (true, true) => "Turn Back to Portrait",
        (true, false) => "Turn Back to Landscape",
    }
}

/// `ui.rotatePage {"value"?: bool, "confirm"?: bool}`: shows or closes the question (the other way
/// round without `value`); `confirm` answers it.
pub(crate) fn command(app: &mut WordApp, v: &Value) -> Result<Value, String> {
    if v.get("confirm").and_then(Value::as_bool) == Some(true) {
        return confirm(app);
    }
    let open = v.get("value").and_then(Value::as_bool).unwrap_or(!asking(app));
    if !open {
        app.canvas.rotate_page = None;
        return Ok(json!({"asking": false}));
    }
    let what = preview(&mut app.session).map_err(|e| e.to_string())?;
    app.canvas.rotate_page = Some(Notice::Ask { what, rev: app.session.rev(), caret: app.session.sel.focus.clone() });
    app.canvas.scroll_to_caret = true;
    // Enter and Escape answer on the page.
    app.canvas.want_focus = true;
    Ok(json!({"asking": true, "pages": [what.first, what.last], "landscape": what.landscape, "pagesAfter": what.pages_after}))
}

fn confirm(app: &mut WordApp) -> Result<Value, String> {
    let Some(Notice::Ask { what, .. }) = app.canvas.rotate_page.take() else {
        return Err("nothing to confirm: run ui.rotatePage first".into());
    };
    let done = app.run("layout.rotatePage", json!({"value": if what.landscape { "landscape" } else { "portrait" }}))?;
    app.canvas.scroll_to_caret = true;
    app.canvas.want_focus = true;
    app.canvas.rotate_page = Some(Notice::Done { what, rev: app.session.rev(), until: crate::now_ms() + DONE_MS });
    Ok(done)
}

/// Keeps the notice true to the document: gone after an edit or in another view, and on the
/// caret's page when the caret moved.
pub(crate) fn follow(app: &mut WordApp) {
    let now = app.session.rev();
    match &app.canvas.rotate_page {
        None => {}
        Some(_) if app.session.view.read_mode || app.session.view.mode != wordcraft_layout::ViewMode::Print => app.canvas.rotate_page = None,
        Some(Notice::Done { rev, until, .. }) => {
            if *rev != now || crate::now_ms() > *until {
                app.canvas.rotate_page = None;
            }
        }
        Some(Notice::Ask { rev, .. }) if *rev != now => app.canvas.rotate_page = None,
        Some(Notice::Ask { caret, .. }) if *caret == app.session.sel.focus => {}
        Some(Notice::Ask { .. }) => {
            app.canvas.rotate_page = preview(&mut app.session).ok().map(|what| Notice::Ask { what, rev: now, caret: app.session.sel.focus.clone() });
        }
    }
}

/// Enter turns the marked pages, Escape leaves them; neither reaches the text.
pub(crate) fn keys(app: &mut WordApp, ctx: &egui::Context) {
    if !asking(app) {
        return;
    }
    let (yes, no) = ctx.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        (i.consume_key(none, egui::Key::Enter), i.consume_key(none, egui::Key::Escape))
    });
    if no {
        app.canvas.rotate_page = None;
    } else if yes {
        let _ = app.run("ui.rotatePage", json!({"confirm": true}));
    }
}

/// The marked pages: yellow, a line round them, and the shape they will have, dashed.
pub(crate) fn paint(app: &WordApp, painter: &egui::Painter, pages: &[Rect]) {
    let Some(Notice::Ask { what, .. }) = &app.canvas.rotate_page else { return };
    let count = what.last.saturating_sub(what.first).saturating_add(1);
    let mut drawn = false;
    for r in pages.iter().skip(what.first).take(count).filter(|r| r.is_positive()) {
        painter.rect_filled(*r, 0.0, PAGE_MARK);
        painter.rect_stroke(*r, 0.0, Stroke::new(2.0, PAGE_MARK_EDGE), egui::StrokeKind::Outside);
        // Upright shapes of pages under each other would cross: the first one shows it.
        if !what.landscape && drawn {
            continue;
        }
        drawn = true;
        let c = turned(*r);
        let ring: [Pos2; 5] = [c.min, pos2(c.max.x, c.min.y), c.max, pos2(c.min.x, c.max.y), c.min];
        painter.extend(egui::Shape::dashed_line(&ring, Stroke::new(1.8, PAGE_MARK_EDGE), 8.0, 5.0));
    }
}

/// The page turned a quarter: the same top, centred where it is.
fn turned(r: Rect) -> Rect {
    Rect::from_min_size(pos2(r.center().x - r.height() / 2.0, r.min.y), vec2(r.height(), r.width()))
}

/// "2", or "2–4".
fn page_names(what: &Preview) -> String {
    let (a, b) = (what.first.saturating_add(1), what.last.saturating_add(1));
    if a == b { a.to_string() } else { format!("{a}–{b}") }
}

/// The question's title and the line under it.
fn question(what: &Preview) -> (String, String) {
    let pages = page_names(what);
    let title = if what.landscape { tl!("Rotate page {page} to landscape?") } else { tl!("Rotate page {page} to portrait?") };
    let count = what.pages_after.to_string();
    let detail = if what.first != what.last {
        crate::i18n::fmt(tl!("Pages {pages} turn together, as they are one section or one table."), &[("pages", &pages)])
    } else if what.landscape && what.pages_after > 1 {
        crate::i18n::fmt(tl!("The text is longer than one page. It becomes {count} landscape pages."), &[("count", &count)])
    } else {
        tl!("Only this page turns. The other pages stay as they are.").to_string()
    };
    (crate::i18n::fmt(title, &[("page", &pages)]), detail)
}

/// The glass bar near the foot of the marked page: the question with its two answers, then what
/// was done with Undo. `room` is the part of the canvas no panel covers.
pub(crate) fn bar(app: &mut WordApp, ui: &Ui, room: Rect) {
    let Some(notice) = app.canvas.rotate_page.clone() else { return };
    if app.dialog.is_some() || !room.is_positive() {
        return;
    }
    let what = match &notice {
        Notice::Ask { what, .. } => *what,
        Notice::Done { what, until, .. } => {
            let left = (until - crate::now_ms()).clamp(16.0, DONE_MS);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(left as u64 + 1));
            *what
        }
    };
    let (title, detail, no, yes, no_keys, yes_keys) = match &notice {
        Notice::Ask { .. } => {
            let (title, detail) = question(&what);
            (title, detail, tl!("Cancel"), tl!("Rotate This Page"), "Esc", "Enter")
        }
        Notice::Done { .. } => {
            let text = if what.landscape { tl!("Page {page} is now landscape") } else { tl!("Page {page} is now portrait") };
            (crate::i18n::fmt(text, &[("page", &page_names(&what))]), String::new(), tl!("Undo"), "", "", "")
        }
    };
    let t = Tokens::get(ui.ctx());
    let text = |s: &str, font: egui::FontId, color| ui.painter().layout_no_wrap(s.to_string(), font, color);
    let title = text(&title, semibold(13.5), t.text);
    let detail = (!detail.is_empty()).then(|| text(&detail, regular(12.0), t.text));
    // Each answer with its key after it, as wide as its words.
    let answers: Vec<(String, &str, f32)> = [(no, no_keys), (yes, yes_keys)]
        .into_iter()
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, key)| {
            let shown = if key.is_empty() { name.to_string() } else { format!("{name}  {key}") };
            let w = (text(&shown, regular(12.0), t.text).size().x + 26.0).max(64.0);
            (shown, name, w)
        })
        .collect();
    const PAD: f32 = 14.0;
    const GAP: f32 = 8.0;
    let words = title.size().x.max(detail.as_ref().map_or(0.0, |d| d.size().x));
    let buttons = answers.iter().map(|a| a.2 + GAP).sum::<f32>() - GAP;
    // A narrow window has the answers under the words.
    let side = PAD + words + 18.0 + buttons + PAD <= room.width() - 16.0;
    let words_h = title.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + 2.0);
    let size = if side {
        vec2(PAD + words + 18.0 + buttons + PAD, words_h.max(28.0) + 22.0)
    } else {
        vec2(words.max(buttons) + 2.0 * PAD, words_h + 10.0 + 28.0 + 22.0)
    };
    let page = app.canvas.page_rects.get(what.first).copied().filter(|r| r.is_positive()).unwrap_or(room);
    let x = (page.center().x - size.x / 2.0).min(room.max.x - size.x - 8.0).max(room.min.x + 8.0);
    let y = (page.max.y.min(room.max.y) - size.y - 18.0).max(room.min.y + 8.0);
    let rect = Rect::from_min_size(pos2(x, y), size);
    let mut picked = None;
    let area = egui::Area::new(egui::Id::new("krub_rotate_page")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false);
    area.show(ui.ctx(), |ui| {
        ui.set_min_size(rect.size());
        // The bar takes its own clicks: none reaches the page under it.
        ui.interact(rect, egui::Id::new("krub_rotate_page_face"), egui::Sense::click_and_drag());
        app.glass.sheet(ui, rect, t.dark, app.ui.glass_opacity);
        let top = if side { rect.center().y - words_h / 2.0 } else { rect.min.y + 11.0 };
        let below = top + title.size().y + 2.0;
        ui.painter().galley(pos2(rect.min.x + PAD, top), title, t.text);
        if let Some(d) = detail {
            ui.painter().galley(pos2(rect.min.x + PAD, below), d, t.text);
        }
        let y = if side { rect.center().y - 14.0 } else { rect.max.y - 11.0 - 28.0 };
        let row = Rect::from_min_size(pos2(rect.max.x - PAD - buttons, y), vec2(buttons, 28.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            kit::draw_on_glass(ui, |ui| {
                for (i, (shown, name, w)) in answers.iter().enumerate() {
                    if Pill::new(shown).name(name).centred().on(i == 1).width(*w).show(ui).clicked() {
                        picked = Some(i);
                    }
                }
            });
        });
    });
    match (picked, &notice) {
        (Some(1), _) => {
            let _ = app.run("ui.rotatePage", json!({"confirm": true}));
        }
        (Some(_), Notice::Ask { .. }) => {
            app.canvas.rotate_page = None;
            app.canvas.want_focus = true;
        }
        (Some(_), Notice::Done { .. }) => {
            app.canvas.rotate_page = None;
            let _ = app.run("edit.undo", json!({}));
            app.canvas.want_focus = true;
        }
        // Escape with the keyboard on one of the answers, not on the page.
        (None, Notice::Ask { .. }) if !app.canvas.focused && ui.input(|i| i.key_pressed(egui::Key::Escape)) => app.canvas.rotate_page = None,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table_resize::tests::{H, steps};

    fn window(lines: usize) -> H {
        let text: Vec<String> = (1..=lines).map(|i| format!("Line {i}")).collect();
        let app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text(&text.join("\n"))), crate::Services::default());
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_step_dt(0.25).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        steps(&mut h, 6);
        h
    }

    fn lying(h: &mut H) -> Vec<bool> {
        h.state_mut().session.layout().pages.iter().map(|p| p.w > p.h).collect()
    }

    fn caret(h: &mut H, line: usize) {
        h.state_mut().run("caret.set", json!({"pos": wordcraft_doc::Pos::body(line, 0)})).unwrap();
        steps(h, 2);
    }

    #[test]
    fn asks_first_then_enter_turns_only_that_page_and_undo_brings_it_back() {
        let mut h = window(100);
        let before = lying(&mut h);
        assert!(before.len() >= 3 && !before.contains(&true));
        caret(&mut h, 40);
        h.state_mut().run("ui.rotatePage", json!({})).unwrap();
        steps(&mut h, 3);
        assert!(asking(h.state()) && marks(h.state(), 1) && !marks(h.state(), 0) && !marks(h.state(), 2));
        assert_eq!(lying(&mut h), before, "nothing turns before the answer");
        h.key_press(egui::Key::Enter);
        steps(&mut h, 3);
        assert!(!asking(h.state()));
        assert_eq!(lying(&mut h).iter().filter(|l| **l).count(), lying(&mut h).iter().skip(1).take_while(|l| **l).count());
        assert!(lying(&mut h)[1], "page 2 lies landscape");
        assert_eq!(label(h.state()), "Turn Back to Portrait");
        use egui_kittest::kittest::Queryable;
        h.get_all_by_label("Undo").last().unwrap().click();
        steps(&mut h, 3);
        assert_eq!(lying(&mut h), before, "one Undo takes it all back");
    }

    #[test]
    fn escape_an_edit_or_the_button_again_leave_the_page() {
        let mut h = window(100);
        let before = lying(&mut h);
        for how in 0..3 {
            h.state_mut().run("ui.rotatePage", json!({})).unwrap();
            steps(&mut h, 3);
            assert!(asking(h.state()));
            match how {
                0 => h.key_press(egui::Key::Escape),
                1 => drop(h.state_mut().run("ui.rotatePage", json!({})).unwrap()),
                _ => h.event(egui::Event::Text("x".into())),
            }
            steps(&mut h, 3);
            assert!(!asking(h.state()), "way {how}");
        }
        assert_eq!(lying(&mut h), before);
        assert!(h.state_mut().run("ui.rotatePage", json!({"confirm": true})).is_err(), "nothing to confirm");
    }

    #[test]
    fn the_mark_follows_the_caret_and_goes_with_the_view() {
        let mut h = window(100);
        h.state_mut().run("ui.rotatePage", json!({})).unwrap();
        steps(&mut h, 2);
        assert!(marks(h.state(), 0));
        caret(&mut h, 40);
        assert!(marks(h.state(), 1) && !marks(h.state(), 0));
        h.state_mut().run("view.webLayout", json!({})).unwrap();
        steps(&mut h, 2);
        assert!(!asking(h.state()));
        assert!(!crate::widgets::enabled(h.state(), "ui.rotatePage"), "pages are turned in Print Layout only");
    }

    #[test]
    fn the_outline_is_the_page_turned_about_its_top() {
        let r = turned(Rect::from_min_size(pos2(100.0, 50.0), vec2(200.0, 300.0)));
        assert_eq!((r.min, r.size()), (pos2(50.0, 50.0), vec2(300.0, 200.0)));
    }

    #[test]
    fn the_picture_draws_at_any_size() {
        let ctx = egui::Context::default();
        for size in [0.0, 16.0, 32.0] {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let r = Rect::from_min_size(pos2(10.0, 10.0), vec2(size, size));
                crate::icons::paint(ui.painter(), r, "rotatePage", egui::Color32::BLACK, egui::Color32::BLUE);
            });
            assert_eq!(out.shapes.len() >= 4, size > 0.0, "{size}");
            out.drop_without_applying_deltas();
        }
    }
}
