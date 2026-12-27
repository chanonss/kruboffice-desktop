//! What the tests of the object panes share: reading and using the panes' lists and number boxes
//! by name.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::SlideApp;

/// Brings the `role` control called `label` into view (the pane's scroll glides) and clicks it.
pub(crate) fn click(h: &mut Harness<'_, SlideApp>, role: Role, label: &str) {
    h.query_all_by_role_and_label(role, label).next().unwrap_or_else(|| panic!("no {role:?} {label}")).scroll_to_me();
    h.run_steps(12);
    h.query_all_by_role_and_label(role, label).next().unwrap().click();
    h.run_steps(4);
}

/// Clicks the heading `title` of a folding section.
pub(crate) fn fold(h: &mut Harness<'_, SlideApp>, title: &str) {
    for click in [false, true] {
        let heading = h.query_all_by_role(Role::Label).find(|n| n.value().as_deref() == Some(title)).unwrap_or_else(|| panic!("no section {title}"));
        if click {
            heading.click()
        } else {
            heading.scroll_to_me()
        }
        h.run_steps(12);
    }
}

/// Picks `item` in the list called `list`.
pub(crate) fn choose(h: &mut Harness<'_, SlideApp>, list: &str, item: &str) {
    click(h, Role::ComboBox, list);
    h.query_all_by_role_and_label(Role::Button, item).last().unwrap_or_else(|| panic!("no {item} in {list}")).click();
    h.run_steps(4);
}

/// What the list called `list` shows.
pub(crate) fn chosen(h: &Harness<'_, SlideApp>, list: &str) -> Option<String> {
    h.query_all_by_role_and_label(Role::ComboBox, list).next()?.value()
}

/// What the number boxes called `label` show, from the top down.
pub(crate) fn boxes(h: &Harness<'_, SlideApp>, label: &str) -> Vec<String> {
    h.query_all_by_role_and_label(Role::TextInput, label).filter_map(|n| n.value()).collect()
}

/// Types `text` into the `nth` number box called `label` and presses Enter.
pub(crate) fn type_in(h: &mut Harness<'_, SlideApp>, label: &str, nth: usize, text: &str) {
    h.query_all_by_role_and_label(Role::TextInput, label).nth(nth).unwrap_or_else(|| panic!("no box {label}")).focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.query_all_by_role(Role::TextInput).find(|n| n.is_focused()).unwrap().type_text(text);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}
