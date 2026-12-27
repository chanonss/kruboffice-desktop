use krub_icons::kit;

use super::{SlideApp, Ui, json, rows, run};

/// Review › Thesaurus: look a word up; clicking a synonym puts it in place of the selected word
/// when editing text, otherwise looks that synonym up in turn.
pub(super) fn thesaurus(app: &mut SlideApp, ui: &mut Ui) {
    let mut q = app.thesaurus_query.clone();
    if kit::search_box(ui, egui::Id::unique("thesaurus-word"), tl!("Search for a word"), &mut q).changed() {
        app.thesaurus_query = q.clone();
    }
    ui.add_space(4.0);
    let senses = deckcraft_engine::thesaurus::lookup(&q);
    if q.trim().is_empty() {
        kit::caption(ui, tl!("Select a word on the slide, or type one above."));
        return;
    }
    if senses.is_empty() {
        kit::caption(ui, &crate::i18n::fmtp(tl!("No synonyms for \"{}\"."), &[&q.trim()]));
        return;
    }
    let editing = app.session.active().is_some_and(|d| d.selection.text.is_some());
    let tip = if editing { tl!("Put this word in place of the selected one") } else { tl!("Look this word up") };
    for (i, sense) in senses.into_iter().enumerate() {
        rows::section(ui, &format!("sense-{i}"), &sense.word, true, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for syn in sense.synonyms {
                if kit::list_row(ui, &syn, None, false).on_hover_text(tip).clicked() {
                    if editing {
                        run(app, "review.replaceWord", json!({"with": syn}));
                    }
                    app.thesaurus_query = syn;
                }
            }
        });
    }
}
