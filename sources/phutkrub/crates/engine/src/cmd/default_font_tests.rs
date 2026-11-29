//! File › Options › General › When creating new presentations: the default font.

use serde_json::json;

use crate::Session;

fn fonts(s: &Session) -> (String, String) {
    let f = &s.doc().unwrap().doc.masters[0].theme.fonts;
    (f.major.latin.clone(), f.minor.latin.clone())
}

#[test]
fn new_blank_presentations_start_in_the_default_font() {
    let mut s = Session::with_new();
    assert_eq!(s.execute("options.defaultFont", &json!({})).unwrap(), json!({"name": null}));
    let before = fonts(&s);
    assert_eq!(s.execute("options.defaultFont", &json!({"name": " Sarabun "})).unwrap(), json!({"name": "Sarabun"}));
    assert_eq!(fonts(&s), before, "the open presentation keeps its fonts");

    s.execute("file.new", &json!({})).unwrap();
    assert_eq!(fonts(&s), ("Sarabun".into(), "Sarabun".into()));
    assert!(!s.doc().unwrap().is_dirty(), "a new presentation is not edited");
    s.execute("file.new", &json!({"blank": true})).unwrap();
    assert_eq!(fonts(&s), ("Sarabun".into(), "Sarabun".into()));

    s.execute("file.new", &json!({"template": "Briefing"})).unwrap();
    assert_ne!(fonts(&s).1, "Sarabun", "templates keep their fonts");

    assert_eq!(s.execute("options.defaultFont", &json!({"name": "auto"})).unwrap(), json!({"name": null}));
    s.execute("file.new", &json!({})).unwrap();
    assert_eq!(fonts(&s), before);
}

#[test]
fn the_default_font_refuses_what_cannot_be_a_font() {
    let mut s = Session::with_new();
    for v in [json!({"name": ""}), json!({"name": "a\nb"}), json!({"name": 3}), json!({"name": "x".repeat(256)})] {
        assert!(s.execute("options.defaultFont", &v).is_err(), "{v}");
    }
    let damaged = crate::Prefs { default_font: Some("\u{0}".into()), ..Default::default() }.sanitized();
    assert_eq!(damaged.default_font, None, "a damaged saved name is not used");
}
