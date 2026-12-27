use egui::{Event, Key, Rect, pos2, vec2};

use super::{NumField, parse_plain};

struct Box1 {
    ctx: egui::Context,
    value: f64,
    changes: usize,
    commit: bool,
    rect: Rect,
}

impl Box1 {
    fn new(value: f64, commit: bool) -> Self {
        let mut b = Box1 { ctx: egui::Context::default(), value, changes: 0, commit, rect: Rect::NOTHING };
        b.pass(vec![]);
        b
    }

    fn pass(&mut self, events: Vec<Event>) {
        let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(280.0, 200.0))), ..Default::default() };
        let (value, changes, rect, commit) = (&mut self.value, &mut self.changes, &mut self.rect, self.commit);
        self.ctx
            .run_ui(input, |ui| {
                let field = NumField::new(value).range(0.0..=10.0).max_decimals(2).suffix(" cm").pane(120.0, ["Increase", "Decrease"]);
                let at = ui.cursor().min;
                let r = ui.add(if commit { field.on_commit() } else { field });
                *rect = Rect::from_min_size(at, vec2(120.0, crate::kit::FIELD_H));
                if r.changed() {
                    *changes += 1;
                }
            })
            .textures_delta
            .clear();
    }

    fn click(&mut self, at: egui::Pos2) {
        let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for e in [Event::PointerMoved(at), button(true), button(false)] {
            self.pass(vec![e]);
        }
        self.pass(vec![]);
    }

    fn key(&mut self, key: Key) {
        self.pass(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        self.pass(vec![]);
    }
}

#[test]
fn the_arrows_inside_the_box_step_the_number_within_the_range() {
    let mut b = Box1::new(9.0, false);
    let (up, down) = (pos2(b.rect.right() - 12.0, b.rect.top() + 7.0), pos2(b.rect.right() - 12.0, b.rect.bottom() - 7.0));
    b.click(up);
    assert_eq!(b.value, 10.0);
    b.click(up);
    assert_eq!(b.value, 10.0, "the range holds");
    b.click(down);
    assert_eq!(b.value, 9.0);
}

#[test]
fn typing_replaces_the_number_and_escape_goes_back() {
    let mut b = Box1::new(1.0, false);
    let at = b.rect.left_center() + vec2(20.0, 0.0);
    b.click(at);
    b.pass(vec![Event::Text("2.5".into())]);
    assert_eq!(b.value, 2.5, "the number follows what is typed");
    b.key(Key::Escape);
    assert_eq!(b.value, 1.0);
}

#[test]
fn a_box_that_commits_changes_once() {
    let mut b = Box1::new(1.0, true);
    let at = b.rect.left_center() + vec2(20.0, 0.0);
    b.click(at);
    b.pass(vec![Event::Text("2".into())]);
    b.pass(vec![Event::Text("5".into())]);
    assert_eq!((b.value, b.changes), (1.0, 0), "nothing yet");
    b.key(Key::Enter);
    assert_eq!((b.value, b.changes), (10.0, 1), "25, held to the range, once");
}

#[test]
fn leaving_the_box_untouched_keeps_the_exact_number() {
    let mut b = Box1::new(1.23456, true);
    let at = b.rect.left_center() + vec2(20.0, 0.0);
    b.click(at);
    b.key(Key::Enter);
    assert_eq!((b.value, b.changes), (1.23456, 0));
}

#[test]
fn numbers_are_read_with_a_comma_or_a_unicode_minus() {
    assert_eq!(parse_plain("3,5"), Some(3.5));
    assert_eq!(parse_plain("−2"), Some(-2.0));
    assert_eq!(parse_plain(" 1 2 "), Some(12.0));
    assert_eq!(parse_plain("abc"), None);
}
