//! File › Settings: the controls of its categories, which apply as they change.

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::theme::Brightness;
use crate::{Services, SlideApp};

/// Choose `item` from the dropdown labelled `label`.
pub(crate) fn pick(h: &mut Harness<'_, SlideApp>, label: &str, item: &str) {
    // A popup egui still remembers as open closes on the first click: open it again then.
    for _ in 0..2 {
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, label).click();
        h.run_steps(3);
        if h.query_all_by_label(item).count() > 0 {
            break;
        }
    }
    h.query_all_by_label(item).last().unwrap_or_else(|| panic!("{item} is in the {label} list")).click();
    h.run_steps(2);
}

fn harness() -> Harness<'static, SlideApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        SlideApp::new(Session::with_new(), Services::default()),
    );
    // The app keeps asking for frames, so step instead of run().
    h.run_steps(3);
    h
}

fn open_options(h: &mut Harness<'_, SlideApp>, pane: &str) {
    h.state_mut().run("app.preferences", json!({"pane": pane})).expect("open Options");
    h.run_steps(3);
}

/// The settings apply as they are changed, and stay when the panel is closed.
#[test]
fn settings_apply_at_once_and_stay() {
    let mut h = harness();
    let was = h.state().session.prefs.smart_guides;
    open_options(&mut h, "advanced");
    h.query_by_label("Show smart guides").expect("the switch is there").click();
    h.run_steps(2);
    assert_eq!(h.state().session.prefs.smart_guides, !was);
    h.get_by_label("Close panel").click();
    h.run_steps(2);
    assert!(h.state().backstage.is_none());
    assert_eq!(h.state().session.prefs.smart_guides, !was, "closing keeps it");
}

/// SIZEGUARD.1: a new interface size is on trial first; Esc answers that box (back to the old size)
/// and only the next Esc closes the settings.
#[test]
fn esc_answers_the_size_trial_before_it_closes_the_settings() {
    let mut h = harness();
    let before = h.state().ui.ui_scale;
    open_options(&mut h, "display");
    pick(&mut h, "Interface theme", "Dark");
    assert!(h.state().ui.brightness == Brightness::Dark, "the appearance applies as it is chosen");
    pick(&mut h, "Interface size", "125%");
    assert!((h.state().ui.ui_scale - 1.25).abs() < 1e-3, "the size applies as it is chosen");
    assert!(h.state().size_trial.is_some(), "the new size waits for Keep");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().size_trial.is_none() && (h.state().ui.ui_scale - before).abs() < 1e-3, "Esc goes back to the old size");
    assert!(h.state().backstage.is_some(), "the settings are still open");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().backstage.is_none());
    assert!(h.state().ui.brightness == Brightness::Dark);
}

/// Save › Embed fonts in the file changes the presentation (`file.embedFonts`); the choice of
/// characters is offered once it is on.
#[test]
fn the_save_category_embeds_fonts_in_the_presentation() {
    let mut h = harness();
    open_options(&mut h, "save");
    let doc = |h: &Harness<'_, SlideApp>| {
        let d = &h.state().session.active().expect("a presentation").doc;
        (d.embed_fonts, d.embed_all_characters)
    };
    assert_eq!(doc(&h), (false, false));
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Embed fonts in the file").click();
    h.run_steps(2);
    assert_eq!(doc(&h), (true, false), "only the characters used, by default");
    // The choice of characters folds under the row.
    h.query_by_label("Embed fonts in the file: more settings").expect("the row folds open").click();
    h.run_steps(2);
    h.query_by_label("Embed only the characters used in the presentation").expect("the choice is there").click();
    h.run_steps(2);
    assert_eq!(doc(&h), (true, true));
    h.state_mut().run("edit.undo", json!({})).expect("undo");
    assert_eq!(doc(&h), (true, false), "each change is an edit of the presentation");
}

/// The transparency setting in a narrow window: nothing runs past the edge, and a click by the
/// line at 50% is exactly 50% (owner, 2026-12-23).
#[test]
fn the_transparency_setting_fits_a_narrow_window_and_settles_on_its_line() {
    for (lang, name, words) in [
        ("en", "Toolbar and side panel transparency", "How much of the slide shows through the ribbon and the side panels."),
        ("th", "ความโปร่งแสงของแถบเครื่องมือและแผงข้าง", "ปรับว่าจะให้เห็นสไลด์ผ่านริบบิ้นและแผงข้างมากน้อยแค่ไหน"),
    ] {
        let mut h = harness();
        h.set_size(egui::vec2(900.0, 1400.0));
        h.state_mut().ui.language = lang.into();
        open_options(&mut h, "display");
        h.state_mut().ui.glass_opacity = 0.2;
        h.run_steps(8);
        h.get_by_role_and_label(egui::accesskit::Role::Slider, name).scroll_to_me();
        h.run_steps(8);
        let words = h.query_all_by_label(words).next().expect("the explanation").rect();
        assert!(words.right() <= 900.0, "{lang}: the explanation ends at {}", words.right());
        let slider = h.get_by_role_and_label(egui::accesskit::Role::Slider, name).rect();
        assert!(slider.right() <= 900.0, "{lang}: the slider ends at {}", slider.right());
        // Every list and switch stays in its card, clear of the window's edge.
        for role in [egui::accesskit::Role::ComboBox, egui::accesskit::Role::CheckBox] {
            for n in h.query_all_by_role(role).filter(|n| n.rect().top() > 60.0) {
                let r = n.rect();
                assert!(r.left() >= words.left() - 2.0 && r.right() <= 900.0, "{lang}: {r:?} runs out of its row");
            }
        }
        let at = egui::pos2(slider.left() + slider.width() * 0.48, slider.center().y);
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            h.run_steps(2);
        }
        assert_eq!(h.state().ui.glass_opacity, 0.5, "{lang}");
    }
}
