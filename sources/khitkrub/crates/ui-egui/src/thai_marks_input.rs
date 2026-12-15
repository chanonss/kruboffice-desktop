//! Thai "type and replace" (THAIMARK.1, [`crate::thai_marks`]) for the egui text fields that
//! take typing: the cell editor, the formula bar and text boxes. Run before the field is shown:
//! a Thai mark typed this frame on a consonant that has one of its kind already replaces it in
//! `text`, and the event is taken so the field doesn't type it again.

use egui::text::{CCursor, CCursorRange};
use egui::{Event, Key};

/// Keys that edit or move the caret: past one, the text this frame no longer matches what the
/// field held last frame, so the marks after it are left to the field.
fn moves_or_edits(key: Key, m: egui::Modifiers) -> bool {
    m.command
        || m.ctrl
        || matches!(
            key,
            Key::Backspace
                | Key::Delete
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::Enter
                | Key::Tab
                | Key::Escape
        )
}

/// Applies the replacement for the focused field `id` holding `text`. Returns the new caret
/// (in characters) when it changed `text`.
pub fn apply(ctx: &egui::Context, id: egui::Id, text: &mut String) -> Option<usize> {
    if ctx.memory(|m| m.focused()) != Some(id) {
        return None;
    }
    let mut state = egui::TextEdit::load_state(ctx, id)?;
    let range = state.cursor.char_range()?;
    let (primary, secondary): (usize, usize) = (range.primary.index.into(), range.secondary.index.into());
    if primary != secondary {
        return None;
    }
    let mut caret = primary;
    let mut taken = Vec::new();
    let events = ctx.input(|i| i.events.clone());
    for (n, e) in events.iter().enumerate() {
        match e {
            Event::Text(t) => {
                let at = text.char_indices().nth(caret).map_or(text.len(), |(b, _)| b);
                let Some(r) = text.get(..at).and_then(|b| crate::thai_marks::retype(b, t)) else { break };
                let from = at.checked_sub(r.bytes)?;
                text.get(from..at)?;
                text.replace_range(from..at, &r.text);
                caret = caret.saturating_sub(r.chars) + r.text.chars().count();
                taken.push(n);
            }
            Event::Key { key, pressed: true, modifiers, .. } if moves_or_edits(*key, *modifiers) => break,
            Event::Paste(_) | Event::Ime(_) | Event::Cut => break,
            _ => {}
        }
    }
    if taken.is_empty() {
        return None;
    }
    ctx.input_mut(|i| {
        let mut n = 0;
        i.events.retain(|_| {
            let keep = !taken.contains(&n);
            n += 1;
            keep
        });
    });
    state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(caret))));
    state.store(ctx, id);
    Some(caret)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of a focused single-line field holding `text` with the caret at its end, typing
    /// `typed` one character per event; what the field holds afterwards.
    fn frame(text: &str, typed: &str) -> String {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("thai_marks_input.field");
        let mut text = text.to_string();
        let run = |events: Vec<Event>, text: &mut String| {
            let input = egui::RawInput { events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                apply(ui.ctx(), id, text);
                ui.add(egui::TextEdit::singleline(text).id(id));
            });
            out.textures_delta.clear();
        };
        // The first frame gives the field focus and puts the caret at the end.
        ctx.memory_mut(|m| m.request_focus(id));
        run(vec![], &mut text);
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(text.chars().count()))));
        state.store(&ctx, id);
        run(typed.chars().map(|c| Event::Text(c.to_string())).collect(), &mut text);
        text
    }

    #[test]
    fn a_new_thai_vowel_or_tone_replaces_the_old_one_in_a_field() {
        assert_eq!(frame("อิ", "ี"), "อี");
        assert_eq!(frame("อิ", "ีืื"), "อื");
        assert_eq!(frame("อิ่", "่้"), "อิ้");
        assert_eq!(frame("ก่", "ิ"), "กิ่");
        assert_eq!(frame("ก่", "์"), "ก์");
        assert_eq!(frame("สวัสด", "ีครับ"), "สวัสดีครับ");
    }
}
