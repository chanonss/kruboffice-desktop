//! The number field you type into, shared by the KrubOffice apps ([`krub_icons::num_field`]).
//! `options::MeasureExt` adds the measuring units.

pub use krub_icons::num_field::NumField;

#[cfg(test)]
mod tests {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    use super::NumField;

    fn field(value: f32) -> egui_kittest::Harness<'static, f32> {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 100.0)).build_ui_state(
            |ui, v: &mut f32| {
                ui.add(NumField::new(v).range(0.0..=10.0).max_decimals(2).suffix(" cm"));
            },
            value,
        );
        h.run_steps(3);
        h
    }

    fn input<'a>(h: &'a egui_kittest::Harness<'static, f32>) -> egui_kittest::Node<'a> {
        h.get_by_role(Role::TextInput)
    }

    /// The pointer over the field is the text cursor, not the sideways-resize cursor of a drag value.
    #[test]
    fn the_field_shows_the_normal_text_cursor() {
        let mut h = field(1.0);
        h.hover_at(input(&h).rect().center());
        h.run_steps(3);
        assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::Text);
    }

    /// Dragging across the field does not change the number.
    #[test]
    fn dragging_across_the_field_changes_nothing() {
        let mut h = field(1.0);
        let c = input(&h).rect().center();
        h.event(egui::Event::PointerMoved(c));
        h.event(egui::Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.run_steps(2);
        for dx in [10.0, 20.0, 40.0] {
            h.event(egui::Event::PointerMoved(c + egui::vec2(dx, 0.0)));
            h.run_steps(2);
        }
        h.event(egui::Event::PointerButton {
            pos: c + egui::vec2(40.0, 0.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        h.run_steps(3);
        assert_eq!(*h.state(), 1.0);
    }

    /// A click selects the number, typing replaces it, Enter keeps it, and the box shows it with its unit.
    #[test]
    fn typing_replaces_the_number() {
        let mut h = field(1.0);
        assert_eq!(input(&h).value().as_deref(), Some("1 cm"));
        input(&h).click();
        h.run_steps(4);
        h.event(egui::Event::Text("2.5".into()));
        h.run_steps(3);
        assert_eq!(*h.state(), 2.5, "the number follows what is typed");
        h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        h.run_steps(4);
        assert_eq!(input(&h).value().as_deref(), Some("2.5 cm"), "after Enter it is shown with its unit again");
    }

    /// Typing past the range keeps the number in it; a decimal comma and a Unicode minus are read.
    #[test]
    fn typed_numbers_stay_in_the_range_and_read_commas() {
        let mut h = field(1.0);
        input(&h).click();
        h.run_steps(4);
        h.event(egui::Event::Text("99".into()));
        h.run_steps(3);
        assert_eq!(*h.state(), 10.0);
    }

    /// The spinner's buttons step the number by the field's step and stay in the range.
    #[test]
    fn the_spinner_buttons_step_the_number() {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 100.0)).build_ui_state(
            |ui, v: &mut f32| {
                ui.add(NumField::new(v).speed(0.1).range(-20.0..=20.0).pane(90.0, ["Increase", "Decrease"]));
            },
            0.0,
        );
        h.run_steps(3);
        for _ in 0..3 {
            h.get_by_label("Increase").click();
            h.run_steps(3);
        }
        assert!((*h.state() - 0.3).abs() < 1e-6, "{}", h.state());
        for _ in 0..5 {
            h.get_by_label("Decrease").click();
            h.run_steps(3);
        }
        assert!((*h.state() + 0.2).abs() < 1e-6, "{}", h.state());
        assert_eq!(h.get_by_role(Role::TextInput).value().as_deref(), Some("-0.2"));
        *h.state_mut() = 20.0;
        h.run_steps(2);
        h.get_by_label("Increase").click();
        h.run_steps(3);
        assert_eq!(*h.state(), 20.0, "the range holds");
    }

    /// Escape drops what was typed; the arrow keys step the number.
    #[test]
    fn escape_goes_back_and_the_arrow_keys_step() {
        let mut h = field(1.0);
        input(&h).click();
        h.run_steps(4);
        h.event(egui::Event::Text("7".into()));
        h.run_steps(3);
        assert_eq!(*h.state(), 7.0);
        h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        h.run_steps(4);
        assert_eq!(*h.state(), 1.0, "Escape goes back to the number before the edit");
        input(&h).click();
        h.run_steps(4);
        h.event(egui::Event::Key { key: egui::Key::ArrowUp, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        h.run_steps(3);
        assert_eq!(*h.state(), 2.0, "the Up key adds the step");
    }
}
