//! Copying, cutting and pasting text with comments (CMTCOPY.1, feedback form: deleting the
//! comment of a pasted copy deleted the original's too).

use serde_json::{Value, json};
use wordcraft_doc::{Document, Pos, StoryRef};

use crate::Session;

const OBJ: usize = 3;

fn run(s: &mut Session, id: &str, v: Value) -> Value {
    s.run(id, &v).unwrap_or_else(|e| panic!("{id}: {e:?}"))
}

/// "Before noted after" and "Target": a comment with a reply on "noted".
fn commented() -> (Session, u32) {
    let mut s = Session::new(Document::new());
    run(&mut s, "document.setText", json!({"text": "Before noted after\nTarget"}));
    run(&mut s, "select.text", json!({"text": "noted"}));
    let id = run(&mut s, "review.newComment", json!({"text": "original"}))["id"].as_u64().unwrap();
    run(&mut s, "review.reply", json!({"id": id, "text": "agreed"}));
    (s, id as u32)
}

fn select(s: &mut Session, a: usize, b: usize) {
    run(s, "select.range", json!({"anchor": {"block": 0, "off": a}, "focus": {"block": 0, "off": b}}));
}

fn paste_at_end(s: &mut Session) {
    let end = s.doc.end_of(StoryRef::Body);
    run(s, "caret.set", json!({"pos": end}));
    run(s, "edit.paste", json!({}));
}

/// The comments with a place in the body, in document order.
fn anchored(s: &Session) -> Vec<u32> {
    super::cmd::review::comment_list(s).into_iter().filter(|(_, at)| at.is_some()).map(|(id, _)| id).collect()
}

fn text_of(s: &Session, id: u32) -> String {
    s.doc.plain_text(StoryRef::Part(s.doc.comments[&id].part))
}

/// (start, end) of the selections of the whole commented text: with both anchors, neither, one.
fn whole() -> [(usize, usize); 4] {
    let (a, b) = ("Before ".len(), "Before noted".len() + 2 * OBJ);
    [(a, b), (a + OBJ, b - OBJ), (a, b - OBJ), (a + OBJ, b)]
}

#[test]
fn deleting_a_pasted_comment_keeps_the_original() {
    for (a, b) in whole() {
        let (mut s, id) = commented();
        select(&mut s, a, b);
        run(&mut s, "edit.copy", json!({}));
        paste_at_end(&mut s);
        let ids = anchored(&s);
        assert_eq!(ids.len(), 2, "{a}..{b}");
        assert_eq!(ids[0], id);
        let copy = ids[1];
        assert_ne!(copy, id);
        assert_eq!(s.doc.comments.len(), 4, "the reply is copied too");
        assert_eq!(text_of(&s, copy), "original");
        assert!(s.doc.comments.values().any(|c| c.parent == Some(copy)));
        // Each has its own text.
        run(&mut s, "review.editComment", json!({"id": copy, "text": "changed"}));
        assert_eq!(text_of(&s, id), "original");
        run(&mut s, "review.deleteComment", json!({"id": copy}));
        assert_eq!(anchored(&s), [id]);
        assert_eq!((s.doc.comments.len(), text_of(&s, id)), (2, "original".to_string()));
        assert_eq!(s.doc.plain_text(StoryRef::Body), "Before noted after\nTargetnoted");
    }
}

#[test]
fn deleting_the_original_keeps_the_copy() {
    let (mut s, id) = commented();
    run(&mut s, "select.all", json!({}));
    run(&mut s, "edit.copy", json!({}));
    paste_at_end(&mut s);
    paste_at_end(&mut s);
    assert_eq!(s.doc.comments.len(), 6);
    run(&mut s, "review.deleteComment", json!({"id": id}));
    let left = anchored(&s);
    assert_eq!((left.len(), s.doc.comments.len()), (2, 4));
    assert!(left.iter().all(|c| text_of(&s, *c) == "original"));
    // The comment was deleted since the copy: pasting again still brings it.
    paste_at_end(&mut s);
    assert_eq!(anchored(&s).len(), 3);
}

#[test]
fn a_cut_comment_moves_with_its_text() {
    for (a, b) in whole() {
        let (mut s, id) = commented();
        let before = s.doc.comments.clone();
        select(&mut s, a, b);
        run(&mut s, "edit.cut", json!({}));
        assert!(anchored(&s).is_empty(), "{a}..{b}");
        paste_at_end(&mut s);
        assert_eq!(anchored(&s), [id], "{a}..{b}");
        assert_eq!(s.doc.comments, before, "the same comment, not a copy");
        // A second paste is a copy.
        paste_at_end(&mut s);
        assert_eq!((anchored(&s).len(), s.doc.comments.len()), (2, 4));
    }
}

#[test]
fn part_of_the_commented_text_copies_no_comment_but_cut_and_paste_back_keeps_it() {
    let half = "Before ".len() + OBJ + 2;
    let (mut s, id) = commented();
    let original = s.doc.body.clone();
    select(&mut s, 0, half);
    run(&mut s, "edit.copy", json!({}));
    paste_at_end(&mut s);
    assert_eq!((anchored(&s), s.doc.comments.len()), (vec![id], 2));

    let (mut s, id) = commented();
    select(&mut s, 0, half);
    run(&mut s, "edit.cut", json!({}));
    run(&mut s, "edit.paste", json!({}));
    assert_eq!(anchored(&s), [id]);
    let objects = |b: &wordcraft_doc::Blocks| b[0].as_para().unwrap().objects.clone();
    assert_eq!(objects(&s.doc.body), objects(&original));
}

#[test]
fn a_copy_pasted_into_another_document_brings_its_comment() {
    let (mut s, _) = commented();
    let (a, b) = whole()[0];
    select(&mut s, a, b);
    let html = run(&mut s, "edit.copy", json!({}))["html"].as_str().unwrap().to_string();
    // The other document has a comment with the same id.
    let mut t = Session::new(Document::new());
    run(&mut t, "document.setText", json!({"text": "Other words"}));
    run(&mut t, "select.text", json!({"text": "Other"}));
    let own = run(&mut t, "review.newComment", json!({"text": "mine"}))["id"].as_u64().unwrap() as u32;
    run(&mut t, "caret.set", json!({"pos": Pos::body(0, "Other words".len() + 2 * OBJ)}));
    run(&mut t, "edit.paste", json!({"text": "noted", "html": html}));
    let ids = anchored(&t);
    assert_eq!((ids.len(), ids[0], t.doc.comments.len()), (2, own, 3));
    assert_eq!((text_of(&t, own), text_of(&t, ids[1])), ("mine".to_string(), "original".to_string()));
}
