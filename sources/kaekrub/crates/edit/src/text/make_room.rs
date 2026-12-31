//! KaeKrub: a paragraph that grows down pushes the paragraphs under it down, as in a word processor.

use super::{BlockStyle, Document, EditError, LineEdit, TextBlock, clear_block, rewrite_block, text_blocks, text_edit_layout, translate_blocks};

/// [`rewrite_block`] that makes room: when the rewritten paragraph would reach down over the paragraph under it,
/// that paragraph and every one under it in the same column move down by as much as the paragraph grew, keeping
/// their spacing, before the paragraph is rewritten. Without this, a paragraph that gains a row on Apply is drawn
/// over the next one. A moved or turned paragraph, OCR text, and a paragraph with nothing under it are rewritten
/// as [`rewrite_block`] does; so is any case where the paragraphs under it can't be moved as a group.
pub fn rewrite_block_making_room(doc: &mut Document, page: usize, block: usize, text: &str, style: &BlockStyle) -> Result<LineEdit, EditError> {
    if let Some((moved, index)) = room_made(doc, page, block, text, style) {
        let mut work = moved;
        if let Ok(edit) = rewrite_block(&mut work, page, index, Some(text), style) {
            *doc = work;
            return Ok(edit);
        }
    }
    rewrite_block(doc, page, block, Some(text), style)
}

/// The page with the paragraphs under `block` moved down out of its grown draft's way, and `block`'s index there.
fn room_made(doc: &Document, page: usize, block: usize, text: &str, style: &BlockStyle) -> Option<(Document, usize)> {
    if style.offset.is_some() {
        return None;
    }
    let draft = text_edit_layout(doc, page, block, text, style).ok()?.draft_rect?;
    moved_out_of_the_way(doc, page, block, draft)
}

/// The page with the paragraphs under `block` moved down out of the way of a draft drawn at `draft` (user space), and
/// `block`'s index there; `None` when nothing has to move.
fn moved_out_of_the_way(doc: &Document, page: usize, block: usize, draft: [f64; 4]) -> Option<(Document, usize)> {
    let blocks = text_blocks(doc, page).ok()?;
    let source = blocks.get(block)?;
    let (under, grown) = room_for(&blocks, block, draft)?;
    let moved = moved_down(doc, page, &under, grown)?;
    // Moving the paragraphs under it can renumber the page's paragraphs: find the edited one again, unmoved.
    let index = text_blocks(&moved, page).ok()?.iter().position(|b| same_place(b, source))?;
    Some((moved, index))
}

/// The paragraphs that make room for paragraph `block` of `blocks` drawn at `draft` (user space), and how far down
/// they go: `None` when it doesn't reach the paragraph under it. Empty rows at the end of the paragraph count as its
/// rows; when some of them were deleted, the paragraph that followed right under them comes back up (a negative
/// distance).
pub fn room_for(blocks: &[TextBlock], block: usize, draft: [f64; 4]) -> Option<(Vec<usize>, f64)> {
    let source = blocks.get(block)?;
    let upright = |b: &TextBlock| b.rotation.abs() < 0.5 && !b.invisible;
    if !upright(source) {
        return None;
    }
    // User space: y grows up, so a paragraph grows down when its draft's bottom is lower than its own.
    let own_bottom = source.full_rect()[1];
    let slack = source.size.max(1.0) * 0.25;
    let grown = (own_bottom - draft[1]).max(-source.blank_below);
    if !grown.is_finite() || grown.abs() < slack {
        return None;
    }
    let shares_column = |b: &TextBlock| b.rect[0] < source.rect[2] && b.rect[2] > source.rect[0];
    let mut column: Vec<usize> = (0..blocks.len())
        .filter(|&i| i != block && upright(&blocks[i]) && shares_column(&blocks[i]) && blocks[i].rect[3] <= source.rect[1] + slack)
        .collect();
    column.sort_by(|&a, &b| blocks[b].rect[3].total_cmp(&blocks[a].rect[3]));
    // Only when the draft reaches the nearest paragraph under it: a paragraph with room to spare stays where it is.
    let nearest = blocks[*column.first()?].rect[3];
    if grown > 0.0 && draft[1] > nearest + slack || grown < 0.0 && own_bottom > nearest + slack {
        return None;
    }
    // The text that runs on under it, paragraph after paragraph; text further off (a footer, a page number) stays.
    let mut under = Vec::new();
    let mut bottom = own_bottom;
    for i in column {
        if bottom - blocks[i].rect[3] > source.size.max(1.0) * 3.0 {
            break;
        }
        bottom = bottom.min(blocks[i].full_rect()[1]);
        under.push(i);
    }
    // KaeKrub: what moves takes its row with it, and what it would land on. A paragraph that starts on a moving one's
    // line (a form's label beside its value, a contents line beside its page number) moves with it, or the rows come
    // apart; one under a moving paragraph that the move would run it into moves too. Repeated until nothing joins.
    // A column beside it in a page of columns starts on lines of its own, so it stays.
    loop {
        let joins: Vec<usize> = (0..blocks.len())
            .filter(|&i| i != block && !under.contains(&i) && upright(&blocks[i]) && blocks[i].rect[3] <= source.rect[1] + slack)
            .filter(|&i| {
                let b = blocks[i].rect;
                under.iter().any(|&m| {
                    let o = blocks[m].rect;
                    let same_line = (b[3] - o[3]).abs() <= slack;
                    let across = b[0] < o[2] && b[2] > o[0];
                    let lands_on = across && b[3] <= o[3] + slack && o[1] - grown < b[3] - slack;
                    same_line || lands_on
                })
            })
            .collect();
        if joins.is_empty() {
            break;
        }
        under.extend(joins);
    }
    Some((under, grown))
}

/// The page an editor of paragraph `block` is drawn over while its draft reaches `draft` (user space): without the
/// paragraph's own glyphs, and with the paragraphs under it already moved down as [`rewrite_block_making_room`] will
/// move them, so the text below makes room while it is typed in rather than only on Apply. A preview: call it on a copy.
pub fn clear_block_making_room(doc: &mut Document, page: usize, block: usize, draft: Option<[f64; 4]>) -> Result<(), EditError> {
    match draft.and_then(|draft| moved_out_of_the_way(doc, page, block, draft)) {
        Some((moved, index)) => {
            *doc = moved;
            clear_block(doc, page, index)
        }
        None => clear_block(doc, page, block),
    }
}

/// Whether `b` is `of`, with its text, where it was.
fn same_place(b: &TextBlock, of: &TextBlock) -> bool {
    b.text == of.text && b.rect.iter().zip(&of.rect).all(|(a, s)| (a - s).abs() < 0.05)
}

/// The page with paragraphs `under` moved down by `down`, their glyphs moved as they are drawn: never rewritten, so
/// they keep their fonts, rows and spacing exactly.
fn moved_down(doc: &Document, page: usize, under: &[usize], down: f64) -> Option<Document> {
    let mut moved = doc.clone();
    translate_blocks(&mut moved, page, under, [0.0, -down]).ok()?;
    Some(moved)
}
