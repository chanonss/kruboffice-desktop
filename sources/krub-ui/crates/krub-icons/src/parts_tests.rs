#![allow(clippy::unwrap_used)]

use super::*;

const W: f32 = 260.0;

/// The texts drawn and where, after `events` one pass each.
fn texts(events: Vec<Vec<egui::Event>>, mut f: impl FnMut(&mut Ui)) -> Vec<(String, Rect)> {
    let ctx = egui::Context::default();
    let mut found = Vec::new();
    for events in [vec![], vec![]].into_iter().chain(events) {
        let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(W, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, &mut f);
        out.textures_delta.clear();
        found = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect())),
                _ => None,
            })
            .collect();
    }
    found
}

fn click(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    vec![vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)]]
}

#[test]
fn a_long_name_leaves_room_for_the_text_at_the_right() {
    let long = "A very long heading that can't fit on one line of a narrow pane at all";
    let t = texts(vec![], |ui| {
        ListRow::new(long).right("12").level(9).fold(None).show(ui);
    });
    let [name, page] = &t[..] else { panic!("{t:?}") };
    assert!(name.1.right() <= page.1.left() && page.1.right() <= W, "{t:?}");
}

#[test]
fn the_triangle_folds_and_the_rest_of_the_row_picks() {
    let mut got = (0, 0);
    for (x, want) in [(8.0, (1, 0)), (120.0, (0, 1))] {
        got = (0, 0);
        texts(click(pos2(x, 13.0)), |ui| {
            let r = ListRow::new("Chapter").fold(Some((true, "Collapse"))).show(ui);
            got.0 += usize::from(r.folded);
            got.1 += usize::from(r.response.clicked());
        });
        assert_eq!(got, want, "at {x}");
    }
    let _ = got;
}

#[test]
fn a_click_on_a_card_is_the_cards_and_a_click_on_its_button_the_buttons() {
    let (mut at, mut card_hits, mut pill_hits) = (Rect::NOTHING, 0, 0);
    let mut draw = |ui: &mut Ui| {
        let r = card(ui, "one", false, Some(Color32::RED), |ui| {
            kit::caption(ui, "Something changed here");
            let p = kit::Pill::new("Accept").width(80.0).show(ui);
            at = p.rect;
            pill_hits += usize::from(p.clicked());
        });
        card_hits += usize::from(r.clicked());
    };
    texts(vec![], &mut draw);
    texts(click(pos2(200.0, 14.0)), &mut draw);
    let _ = &draw;
    assert_eq!((card_hits, pill_hits), (1, 0));
    let (mut card_hits, mut pill_hits) = (0, 0);
    texts(click(at.center()), |ui| {
        let r = card(ui, "one", false, Some(Color32::RED), |ui| {
            kit::caption(ui, "Something changed here");
            pill_hits += usize::from(kit::Pill::new("Accept").width(80.0).show(ui).clicked());
        });
        card_hits += usize::from(r.clicked());
    });
    assert_eq!((card_hits, pill_hits), (0, 1));
}

#[test]
fn only_a_table_has_a_title_and_only_an_object_can_be_decorative() {
    let tr = |s: &str| {
        assert!(ALT_NAMES.contains(&s), "{s} is missing from ALT_NAMES");
        s.to_string()
    };
    let key = crate::pane_ui::id("alt");
    let shown = |alt: Alt| {
        let t = texts(vec![], |ui| assert_eq!(alt_text(ui, key, &alt, &tr), None, "drawing changes nothing"));
        t.into_iter().map(|t| t.0).collect::<Vec<_>>()
    };
    let table = shown(Alt { title: Some("Sales".into()), ..Alt::default() });
    assert!(table.iter().any(|t| t == "Title") && !table.iter().any(|t| t == "Decorative only"), "{table:?}");
    let object = shown(Alt { decorative: Some(false), ..Alt::default() });
    assert!(!object.iter().any(|t| t == "Title") && object.iter().any(|t| t == "Decorative only"), "{object:?}");
}

#[test]
fn a_number_row_changes_by_its_arrows() {
    let mut got = None;
    texts(click(pos2(W - 12.0, 7.0)), |ui| {
        let n = Num { value: 12.0, range: 0.0..=100.0, step: 6.0, unit: " pt", steps: ["Increase", "Decrease"] };
        got = number_row(ui, "Before", "Space before the paragraph", n).or(got);
    });
    assert_eq!(got, Some(18.0));
}

#[test]
fn the_close_button_of_a_title_closes() {
    let mut closed = false;
    texts(click(pos2(W - 12.0, 14.0)), |ui| closed |= title(ui, "clipboard", "Clipboard", Some("Close")));
    assert!(closed);
}
