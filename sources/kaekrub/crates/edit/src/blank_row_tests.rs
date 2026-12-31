//! KaeKrub: an empty line typed into a paragraph is still a line when the paragraph is opened again.

use crate::paragraph_spacing_tests::{close, page, steps};
use crate::text;
use pdfcraft_cos::Document;

const THREE: &str = "BT /F1 10 Tf 72 700 Td (One) Tj 0 -12 Td (Two) Tj 0 -12 Td (Three) Tj ET";

fn only(doc: &Document) -> text::TextBlock {
    let blocks = text::text_blocks(doc, 0).unwrap();
    assert_eq!(blocks.len(), 1, "{:?}", blocks.iter().map(|b| &b.text).collect::<Vec<_>>());
    blocks[0].clone()
}

fn write(doc: &mut Document, draft: &str) {
    text::rewrite_block(doc, 0, 0, Some(draft), &text::BlockStyle::default()).unwrap();
}

/// The paragraph opens with the empty lines it was typed with, between its rows and at either end, and each run is
/// still found at its own place in the text. Empty lines show as room for a row each, and nothing else.
#[test]
fn empty_lines_are_there_when_the_paragraph_opens_again() {
    for draft in
        ["One\n\nTwo\nThree", "One\n\n\nTwo\n\nThree", "One\nTwo\nThree\n", "One\nTwo\nThree\n\n", "\nOne\nTwo\nThree", "\n\nOne\n\nTwo\nThree\n"]
    {
        let mut doc = page(THREE);
        write(&mut doc, draft);
        let block = only(&doc);
        assert_eq!(block.editing_text(), draft);
        assert_eq!(block.reflow_text, draft);
        assert_eq!(block.rows.len(), draft.split('\n').count(), "{draft:?}");
        assert_eq!(block.text_rows(), 3, "{draft:?}");
        let lines = text::text_lines(&doc, 0).unwrap();
        assert_eq!(lines.len(), 3, "an empty line is no line of text on the page: {draft:?}");
        for (range, index) in &block.spans {
            assert_eq!(block.editor_text[range.clone()], lines[*index].text, "{draft:?}");
        }
        let gaps = draft.trim_matches('\n').split("One").last().unwrap().replace("Three", "");
        let expected: Vec<f64> = gaps.split("Two").map(|breaks| 12.0 * breaks.len() as f64).collect();
        assert!(close(&steps(&doc), &expected), "{draft:?}: {:?}", steps(&doc));
    }
}

/// Editing the paragraph again moves no row, however often: an empty line keeps its one row's room.
#[test]
fn editing_again_keeps_the_rows_where_they_are() {
    let mut doc = page(THREE);
    write(&mut doc, "\nOne\n\nTwo\nThree\n");
    let bases = |doc: &Document| text::text_lines(doc, 0).unwrap().iter().map(text::TextLine::origin_baseline).collect::<Vec<_>>();
    let before = bases(&doc);
    for word in ["Three!", "Three!!", "Three"] {
        write(&mut doc, &format!("\nOne\n\nTwo\n{word}\n"));
        assert!(close(&bases(&doc), &before), "{word}: {:?}, not {before:?}", bases(&doc));
        assert_eq!(only(&doc).editing_text(), format!("\nOne\n\nTwo\n{word}\n"));
    }
    write(&mut doc, "\nOne!\n\nTwo\nThree\n");
    assert!(close(&bases(&doc), &before), "{:?}, not {before:?}", bases(&doc));
    assert_eq!(only(&doc).editing_text(), "\nOne!\n\nTwo\nThree\n");
}

/// Typing in the empty line puts the text there, and deleting the line closes the room up.
#[test]
fn an_empty_line_can_be_typed_in_or_deleted_later() {
    let mut doc = page(THREE);
    write(&mut doc, "One\n\nTwo\nThree");
    let mut filled = doc.clone();
    write(&mut filled, "One\nNew\nTwo\nThree");
    assert_eq!(only(&filled).editing_text(), "One\nNew\nTwo\nThree");
    assert!(close(&steps(&filled), &[12.0, 12.0, 12.0]), "{:?}", steps(&filled));
    write(&mut doc, "One\nTwo\nThree");
    assert_eq!(only(&doc).editing_text(), "One\nTwo\nThree");
    assert!(close(&steps(&doc), &[12.0, 12.0]), "{:?}", steps(&doc));
    // Only the line after the last row goes.
    let mut doc = page(THREE);
    write(&mut doc, "One\nTwo\nThree\n");
    write(&mut doc, "One\nTwo\nThree");
    assert_eq!(only(&doc).editing_text(), "One\nTwo\nThree");
}

/// Formatting or moving the paragraph, with its text left alone, keeps its empty lines.
#[test]
fn formatting_and_moving_keep_empty_lines() {
    let styles = [
        text::BlockStyle { color: Some([1.0, 0.0, 0.0]), ..Default::default() },
        text::BlockStyle { offset: Some([10.0, -20.0]), ..Default::default() },
        text::BlockStyle { size: Some(14.0), ..Default::default() },
    ];
    for style in styles {
        let mut doc = page(THREE);
        write(&mut doc, "One\n\nTwo\nThree\n");
        text::rewrite_block(&mut doc, 0, 0, None, &style).unwrap();
        assert_eq!(only(&doc).editing_text(), "One\n\nTwo\nThree\n", "{style:?}");
    }
}

/// Empty lines typed at the end of a paragraph are part of its box: the paragraphs right under it move down by their
/// room, on the page and in the preview while typing, stay there when the paragraph opens again, and come back up when
/// the lines are deleted. A paragraph with room to spare under it moves nothing.
#[test]
fn empty_lines_at_the_end_push_the_next_paragraphs_down() {
    let content = "BT /F1 10 Tf 72 700 Td (One) Tj 0 -12 Td (Two) Tj ET \
                   BT /F1 10 Tf 72 676 Td (1. first item) Tj 0 -12 Td (goes on) Tj ET \
                   BT /F1 10 Tf 72 652 Td (2. second item) Tj ET \
                   BT /F1 10 Tf 72 100 Td (footer) Tj ET";
    let mut doc = page(content);
    let style = text::BlockStyle::default();
    let boxes = |doc: &Document| -> Vec<(String, [f64; 4])> {
        text::text_blocks(doc, 0).unwrap().iter().map(|b| (b.editing_text().to_owned(), b.full_rect())).collect()
    };
    let before = boxes(&doc);
    assert_eq!(before.len(), 4, "{before:?}");
    let at = |boxes: &[(String, [f64; 4])], start: &str| boxes.iter().find(|(t, _)| t.starts_with(start)).unwrap_or_else(|| panic!("{boxes:?}")).1;
    let moved = |boxes: &[(String, [f64; 4])], start: &str| at(&before, start)[3] - at(boxes, start)[3];
    for (draft, down) in [("One\nTwo\n", 12.0), ("One\nTwo\n\n\n", 36.0), ("One\nTwo\n\n", 24.0), ("One\nTwo!\n\n", 24.0), ("One\nTwo", 0.0)] {
        let reach = text::text_edit_layout(&doc, 0, 0, draft, &style).unwrap().draft_rect.unwrap();
        assert!((at(&before, "One")[1] - down - reach[1]).abs() < 0.1, "{draft:?} reaches {reach:?}");
        let mut under = doc.clone();
        text::clear_block_making_room(&mut under, 0, 0, Some(reach)).unwrap();
        text::rewrite_block_making_room(&mut doc, 0, 0, draft, &style).unwrap();
        for (page, after) in [("applied", boxes(&doc)), ("while typed", boxes(&under))] {
            for item in ["1.", "2."] {
                assert!((moved(&after, item) - down).abs() < 0.1, "{page}, {draft:?}: {item} moved {}, not {down}", moved(&after, item));
            }
            assert!(moved(&after, "footer").abs() < 0.01, "{page}, {draft:?}: the footer stays");
        }
        assert_eq!(boxes(&doc)[0].0, draft);
        assert!((at(&boxes(&doc), "One")[1] - reach[1]).abs() < 0.1, "the box holds the empty lines: {draft:?}");
    }
}
