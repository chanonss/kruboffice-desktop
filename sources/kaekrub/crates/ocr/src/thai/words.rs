//! Words of one line with their boxes, cut from the character positions the recognizer reported:
//! space-separated tokens, and a Thai run without spaces cut again at its dictionary word
//! boundaries, so search and selection highlight the right letters (a whole run stretched over
//! one box drifts by a letter or two, because the text layer's font isn't the scan's). CTC emits a character
//! somewhere inside its glyph, so each edge is pushed out by half a glyph advance (the line's
//! median pitch), kept clear of the middle of the space by a fifth of an advance; the line's first
//! word starts one advance before its first frame, the last ends half an advance after its last.
//! The text layer then gets its spaces back from the gaps. Ported from the OpenThai runtime.

use std::sync::LazyLock;

use icu_segmenter::options::LineBreakOptions;
use icu_segmenter::{LineSegmenter, LineSegmenterBorrowed};

use super::img::{Quad, dist};
use super::norm;
use super::rec::Ch;

#[derive(Clone, Debug)]
pub struct WordBox {
    pub text: String,
    pub quad: Quad,
}

fn is_spacing(c: char) -> bool {
    // Thai marks above and below sit on their base character.
    !matches!(c, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}') && !('\u{0300}'..='\u{036F}').contains(&c)
}

/// Median distance between consecutive spacing characters inside words, as a share of the line.
fn advance(tokens: &[Vec<&Ch>]) -> f32 {
    let mut steps: Vec<f32> = Vec::new();
    for tok in tokens {
        let xs: Vec<f32> = tok.iter().filter(|c| is_spacing(c.c)).map(|c| c.x0).collect();
        steps.extend(xs.windows(2).filter(|w| w[1] > w[0]).map(|w| w[1] - w[0]));
    }
    if !steps.is_empty() {
        steps.sort_by(f32::total_cmp);
        let n = steps.len();
        return if n % 2 == 1 { steps[n / 2] } else { (steps[n / 2 - 1] + steps[n / 2]) / 2.0 };
    }
    let n: usize = tokens.iter().map(Vec::len).sum();
    match (tokens.first().and_then(|t| t.first()), tokens.last().and_then(|t| t.last())) {
        (Some(a), Some(b)) => (b.x1 - a.x0) / n.max(1) as f32,
        _ => 0.0,
    }
}

/// The dictionary segmenter, built once: its data is compiled in, so building it cannot fail.
static SEGMENTER: LazyLock<LineSegmenterBorrowed<'static>> = LazyLock::new(|| LineSegmenter::new_dictionary(LineBreakOptions::default()));

/// `tok` cut at the word boundaries of its Thai: the break opportunities the dictionary finds
/// inside it (a token with no Thai, or one word, stays whole).
fn pieces<'a, 'c>(tok: &'a [&'c Ch]) -> Vec<&'a [&'c Ch]> {
    if !tok.iter().any(|c| ('\u{0E01}'..='\u{0E5B}').contains(&c.c)) {
        return vec![tok];
    }
    let text: String = tok.iter().map(|c| c.c).collect();
    let starts: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    let mut out = Vec::new();
    let mut from = 0;
    for b in SEGMENTER.segment_str(&text) {
        let Ok(i) = starts.binary_search(&b) else { continue };
        if i > from && i < tok.len() {
            out.push(&tok[from..i]);
            from = i;
        }
    }
    out.push(&tok[from..]);
    out
}

fn clean(s: &str) -> String {
    norm::decimal_comma(&norm::fix_scripts(&norm::canonical(s)))
}

/// Median spacing step between consecutive spacing characters across the whole line.
fn line_step(chars: &[Ch]) -> f32 {
    let mut steps: Vec<f32> = Vec::new();
    let mut prev_x: Option<f32> = None;
    for ch in chars {
        if ch.c.is_whitespace() {
            prev_x = None;
            continue;
        }
        if !is_spacing(ch.c) {
            continue;
        }
        if let Some(px) = prev_x
            && ch.x0 > px
        {
            steps.push(ch.x0 - px);
        }
        prev_x = Some(ch.x0);
    }
    if steps.is_empty() {
        return 0.0;
    }
    steps.sort_by(f32::total_cmp);
    let n = steps.len();
    if n % 2 == 1 { steps[n / 2] } else { (steps[n / 2 - 1] + steps[n / 2]) / 2.0 }
}

/// Whether `prev` and `next` look like two adjacent ASCII/Latin words whose intervening space the
/// Thai-trained CTC recognizer omitted despite a clear horizontal gap.
fn missing_latin_space(prev: &Ch, next: &Ch, step: f32) -> bool {
    if step <= 0.0 {
        return false;
    }
    let prev_ok = prev.c.is_ascii_alphanumeric() || matches!(prev.c, ',' | '.' | ';' | ':' | ')' | ']');
    let next_ok = next.c.is_ascii_alphanumeric() || matches!(next.c, '(' | '[');
    prev_ok && next_ok && (next.x0 - prev.x1) > 1.35 * step
}

/// The words of a line read as `chars` (positions along `quad`), or the whole line as one word
/// when there are no positions.
pub fn words(chars: Option<&[Ch]>, quad: &Quad, text: &str) -> Vec<WordBox> {
    let whole = vec![WordBox { text: text.to_string(), quad: *quad }];
    let Some(chars) = chars.filter(|c| !c.is_empty()) else { return whole };
    let step = line_step(chars);
    let (mut tokens, mut cur, mut gaps): (Vec<Vec<&Ch>>, Vec<&Ch>, Vec<f32>) = (Vec::new(), Vec::new(), Vec::new());
    for ch in chars {
        if ch.c.is_whitespace() {
            let mid = (ch.x0 + ch.x1) / 2.0;
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
                gaps.push(mid);
            } else if let Some(g) = gaps.last_mut() {
                *g = (*g + mid) / 2.0;
            }
        } else {
            if let Some(prev) = cur.last().copied()
                && missing_latin_space(prev, ch, step)
            {
                tokens.push(std::mem::take(&mut cur));
                gaps.push((prev.x1 + ch.x0) / 2.0);
            }
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    let adv = advance(&tokens);
    let line_w = dist(quad[0], quad[1]).max(dist(quad[2], quad[3])).max(1.0);
    let line_h = dist(quad[0], quad[3]).max(dist(quad[1], quad[2])).max(1.0);
    // Keep at least ~0.22 * line_h (above PDF text extraction's 0.15 * h WORD_GAP) between
    // space-separated word boxes so English words do not glue together on copy/search.
    let half_gap = (0.35 * adv).max(0.11 * line_h / line_w);
    let at = |t: f32, from: [f32; 2], to: [f32; 2]| [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
    let mut out = Vec::new();
    let last_tok = tokens.len().saturating_sub(1);
    for (n, tok) in tokens.iter().enumerate() {
        let (Some(first), Some(last)) = (tok.first(), tok.last()) else { continue };
        let x0 = if n > 0 { first.x0.min((gaps[n - 1] + half_gap).max(first.x0 - 0.5 * adv)) } else { (first.x0 - adv).max(0.0) };
        let x1 =
            if n < gaps.len() && n < last_tok { last.x1.max((gaps[n] - half_gap).min(last.x1 + 0.5 * adv)) } else { (last.x1 + 0.5 * adv).min(1.0) };
        let parts = pieces(tok);
        let mut start = x0;
        for (k, part) in parts.iter().enumerate() {
            let t = clean(&part.iter().map(|c| c.c).collect::<String>());
            let end = match (part.last(), parts.get(k + 1).and_then(|p| p.first())) {
                (Some(a), Some(b)) => ((a.x1 + b.x0) / 2.0).clamp(start, x1),
                _ => x1,
            };
            if !t.is_empty() && end > start {
                let q = [at(start, quad[0], quad[1]), at(end, quad[0], quad[1]), at(end, quad[3], quad[2]), at(start, quad[3], quad[2])];
                out.push(WordBox { text: t, quad: q });
            }
            start = end;
        }
    }
    if out.is_empty() { whole } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thai_run_without_spaces_gets_a_box_per_word_in_order() {
        let run = "กล่าวถึงจรรยาบรรณและแนวทาง";
        let n = run.chars().count() as f32;
        let chars: Vec<Ch> = run.chars().enumerate().map(|(i, c)| Ch { c, x0: (i as f32 + 0.2) / n, x1: (i as f32 + 0.6) / n }).collect();
        let quad = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 40.0], [0.0, 40.0]];
        let words = words(Some(&chars), &quad, run);
        assert!(words.len() > 2, "{words:?}");
        assert_eq!(words.iter().map(|w| w.text.as_str()).collect::<String>(), run);
        for w in words.windows(2) {
            assert!(w[0].quad[1][0] <= w[1].quad[0][0] + 1e-3, "{words:?}");
        }
        // Each word's box covers its own letters' positions.
        let mut i = 0;
        for w in &words {
            let k = w.text.chars().count();
            let (a, b) = (chars[i].x0 * 1000.0, chars[i + k - 1].x1 * 1000.0);
            assert!(w.quad[0][0] <= a && w.quad[1][0] >= b, "{} {:?} vs {a}..{b}", w.text, w.quad);
            i += k;
        }
    }

    #[test]
    fn english_words_keep_space_gap_even_when_ctc_omits_space() {
        // "Hello" followed by a wide visual gap then "World" without an explicit ' ' char.
        let chars = vec![
            Ch { c: 'H', x0: 0.05, x1: 0.09 },
            Ch { c: 'e', x0: 0.10, x1: 0.14 },
            Ch { c: 'l', x0: 0.15, x1: 0.19 },
            Ch { c: 'l', x0: 0.20, x1: 0.24 },
            Ch { c: 'o', x0: 0.25, x1: 0.29 },
            Ch { c: 'W', x0: 0.40, x1: 0.44 },
            Ch { c: 'o', x0: 0.45, x1: 0.49 },
            Ch { c: 'r', x0: 0.50, x1: 0.54 },
            Ch { c: 'l', x0: 0.55, x1: 0.59 },
            Ch { c: 'd', x0: 0.60, x1: 0.64 },
        ];
        let quad = [[0.0, 0.0], [500.0, 0.0], [500.0, 40.0], [0.0, 40.0]];
        let ws = words(Some(&chars), &quad, "HelloWorld");
        let texts: Vec<&str> = ws.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["Hello", "World"]);
        let gap = ws[1].quad[0][0] - ws[0].quad[1][0];
        assert!(gap > 0.15 * 40.0, "word gap {gap} must exceed WORD_GAP * height");
    }
}
