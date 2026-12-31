//! Thai text rules for the line recognizer's output: one canonical spelling, the script fix-ups,
//! and the small text tests the page logic uses. Ported from the OpenThai runtime
//! (`runtime/thai_norm.py` and the helpers in `runtime/line_engine.py`, Apache-2.0, iApp Technology).

use unicode_normalization::UnicodeNormalization;

/// Legacy Thai glyph variants (shifted or lowered marks, tail-less ฐ ญ in the U+F700 private-use
/// block) and their standard code points.
const PUA: [(u32, u32); 27] = [
    (0xF700, 0x0E10),
    (0xF701, 0x0E34),
    (0xF702, 0x0E35),
    (0xF703, 0x0E36),
    (0xF704, 0x0E37),
    (0xF705, 0x0E48),
    (0xF706, 0x0E49),
    (0xF707, 0x0E4A),
    (0xF708, 0x0E4B),
    (0xF709, 0x0E4C),
    (0xF70A, 0x0E48),
    (0xF70B, 0x0E49),
    (0xF70C, 0x0E4A),
    (0xF70D, 0x0E4B),
    (0xF70E, 0x0E4C),
    (0xF70F, 0x0E0D),
    (0xF710, 0x0E31),
    (0xF711, 0x0E4D),
    (0xF712, 0x0E47),
    (0xF713, 0x0E48),
    (0xF714, 0x0E49),
    (0xF715, 0x0E4A),
    (0xF716, 0x0E4B),
    (0xF717, 0x0E4C),
    (0xF718, 0x0E38),
    (0xF719, 0x0E39),
    (0xF71A, 0x0E3A),
];

const NIKHAHIT: char = '\u{0E4D}';
const SARA_AA: char = '\u{0E32}';
const SARA_AM: char = '\u{0E33}';

fn is_vowel_mark(c: char) -> bool {
    matches!(c, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}')
}

fn is_tone_mark(c: char) -> bool {
    matches!(c, '\u{0E48}'..='\u{0E4C}' | '\u{0E4E}')
}

fn is_mark(c: char) -> bool {
    is_vowel_mark(c) || is_tone_mark(c) || c == NIKHAHIT
}

fn mark_class(c: char) -> u8 {
    if is_vowel_mark(c) {
        0
    } else if is_tone_mark(c) {
        1
    } else {
        2
    }
}

/// The four tone marks that may sit on sara am (่ ้ ๊ ๋).
fn is_tone4(c: char) -> bool {
    matches!(c, '\u{0E48}'..='\u{0E4B}')
}

fn translate(c: char) -> Option<char> {
    match c {
        '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{00AD}' | '\u{FEFF}' => None,
        '\u{00A0}' => Some(' '),
        _ => {
            let u = c as u32;
            PUA.iter().find(|(from, _)| *from == u).and_then(|(_, to)| char::from_u32(*to)).or(Some(c))
        }
    }
}

/// Marks after a base in one order (vowel, tone, nikhahit), a doubled mark kept once.
fn order_mark_runs(chars: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if !is_mark(chars[i]) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut end = i;
        while end < chars.len() && is_mark(chars[end]) {
            end += 1;
        }
        if end - i < 2 {
            out.push(chars[i]);
        } else {
            let mut run: Vec<char> = chars[i..end].to_vec();
            run.sort_by_key(|&c| mark_class(c)); // stable, as Python's sorted
            run.dedup(); // a doubled mark renders as one; keep one
            out.extend(run);
        }
        i = end;
    }
    out
}

/// `([่-๋]?)ํ([่-๋]?)า` -> tone(s) + ำ.
fn compose_sara_am(chars: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == NIKHAHIT {
            let mut j = i + 1;
            let after = if j < chars.len() && is_tone4(chars[j]) {
                j += 1;
                Some(chars[j - 1])
            } else {
                None
            };
            if j < chars.len() && chars[j] == SARA_AA {
                // an optional tone typed before the nikhahit is already the last char of out
                if let Some(t) = after {
                    out.push(t);
                }
                out.push(SARA_AM);
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// One canonical form for Thai text (see the module documentation of thai_norm.py): NFC, marks in
/// one order, sara am composed, legacy glyph variants mapped back, invisible characters dropped,
/// spaces collapsed and lines trimmed.
pub fn canonical(text: &str) -> String {
    let translated: String = text.chars().filter_map(translate).collect();
    let nfc: Vec<char> = translated.nfc().collect();
    let ordered = order_mark_runs(&nfc);
    let am = compose_sara_am(&ordered);
    let s: String = am.into_iter().collect();
    let s = s.replace("\u{0E40}\u{0E40}", "\u{0E41}").replace("\u{0E33}\u{0E33}", "\u{0E33}");
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = s.split('\n').map(collapse_spaces).collect();
    lines.join("\n").trim().to_string()
}

fn collapse_spaces(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_space = false;
    for c in line.chars() {
        if matches!(c, ' ' | '\t' | '\u{0C}' | '\u{0B}') {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out.trim().to_string()
}

pub fn is_thai_digit(c: char) -> bool {
    ('\u{0E50}'..='\u{0E59}').contains(&c)
}

pub fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || is_thai_digit(c)
}

fn is_thai_cons(c: char) -> bool {
    ('\u{0E01}'..='\u{0E2E}').contains(&c)
}

fn is_leading_vowel(c: char) -> bool {
    ('\u{0E40}'..='\u{0E44}').contains(&c)
}

/// Look-alikes a line recognizer cannot tell apart without context: a lone Latin W glued to Thai
/// letters is พ, and a Latin O or an Arabic 0 next to a Thai digit is ๐.
pub fn fix_scripts(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = c.clone();
    for i in 0..c.len() {
        if (c[i] == 'W' || c[i] == 'w') && !(i > 0 && c[i - 1].is_ascii_alphabetic()) {
            let mut j = i + 1;
            if j < c.len() && c[j] == '.' {
                j += 1;
            }
            if j < c.len() && (is_thai_cons(c[j]) || is_leading_vowel(c[j])) {
                out[i] = '\u{0E1E}';
            }
        }
    }
    // _ZERO_IN_THAI runs on the W-fixed text; W never becomes a digit, so context is the same.
    let w = out.clone();
    for i in 0..w.len() {
        if matches!(w[i], 'O' | 'o' | '0') && ((i > 0 && is_thai_digit(w[i - 1])) || (i + 1 < w.len() && is_thai_digit(w[i + 1]))) {
            out[i] = '\u{0E50}';
        }
    }
    out.into_iter().collect()
}

/// An amount whose last comma has exactly two digits after it ("88,226,21", "280,00") gets a
/// decimal point.
pub fn decimal_comma(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = c.clone();
    let blocked = |ch: char| is_digit(ch) || ch == '.' || ch == ',';
    let run = |from: usize| c[from..].iter().take_while(|&&ch| is_digit(ch)).count();
    let mut i = 0;
    while i < c.len() {
        if !is_digit(c[i]) || (i > 0 && blocked(c[i - 1])) {
            i += 1;
            continue;
        }
        let first = run(i);
        let mut p = i + first;
        let mut hit = None;
        if first <= 3 {
            while p < c.len() && c[p] == ',' {
                let k = run(p + 1);
                let next = p + 1 + k;
                if k == 3 && next < c.len() && c[next] == ',' {
                    p = next;
                    continue;
                }
                if k == 2 && !(next < c.len() && blocked(c[next])) {
                    hit = Some((p, next));
                }
                break;
            }
        }
        match hit {
            Some((comma, end)) => {
                out[comma] = '.';
                i = end;
            }
            None => i += first.max(1),
        }
    }
    out.into_iter().collect()
}

/// Share of Thai characters that break Thai spelling: a mark with no consonant under it, or a
/// leading vowel not followed by a consonant.
pub fn invalid_share(text: &str) -> f32 {
    let c: Vec<char> = text.chars().collect();
    let marks = |ch: char| matches!(ch, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}');
    let (mut thai, mut bad) = (0usize, 0usize);
    for i in 0..c.len() {
        let ch = c[i];
        if !('\u{0E00}'..='\u{0E7F}').contains(&ch) {
            continue;
        }
        thai += 1;
        let prev = if i > 0 { c[i - 1] } else { ' ' };
        let orphan_mark = marks(ch) && !(is_thai_cons(prev) || (marks(prev) && i >= 2 && is_thai_cons(c[i - 2])));
        let orphan_lead = is_leading_vowel(ch) && !(i + 1 < c.len() && is_thai_cons(c[i + 1]));
        if orphan_mark || orphan_lead {
            bad += 1;
        }
    }
    if thai == 0 { 0.0 } else { bad as f32 / thai as f32 }
}

/// Latin letters inside words that also hold Thai letters.
pub fn mixed(text: &str) -> usize {
    text.split_whitespace()
        .filter(|tok| tok.chars().any(|ch| ('\u{0E01}'..='\u{0E4E}').contains(&ch)))
        .map(|tok| tok.chars().filter(|ch| ch.is_ascii_alphabetic()).count())
        .sum()
}

/// The Arabic and Thai digits of a reading, in order.
pub fn digits(text: &str) -> String {
    text.chars().filter(|&ch| is_digit(ch)).collect()
}

/// A reading without its above/below marks (sara am as its aa) and spaces.
pub fn base(text: &str) -> String {
    text.chars()
        .map(|ch| if ch == SARA_AM { SARA_AA } else { ch })
        .filter(|&ch| !(ch == '\u{0E31}' || ('\u{0E34}'..='\u{0E3A}').contains(&ch) || ('\u{0E47}'..='\u{0E4E}').contains(&ch) || ch.is_whitespace()))
        .collect()
}

/// `^\s*\(?([0-9๐-๙]{1,4})\s*[.)]` -> the number.
pub fn enumerator(text: &str) -> Option<u32> {
    let t = text.trim_start();
    let t = t.strip_prefix('(').unwrap_or(t);
    let n: String = t.chars().take_while(|&c| is_digit(c)).collect();
    let len = n.chars().count();
    if len == 0 || len > 4 {
        return None;
    }
    let rest = t[n.len()..].trim_start();
    if !(rest.starts_with('.') || rest.starts_with(')')) {
        return None;
    }
    n.chars().try_fold(0u32, |acc, c| {
        let d = if is_thai_digit(c) { c as u32 - 0x0E50 } else { c as u32 - '0' as u32 };
        acc.checked_mul(10).map(|v| v + d)
    })
}

/// Share of lines whose first 3 characters (a digit run counted as one "D") are one of the 2 most
/// common starts.
pub fn start_rep(lines: &[&str]) -> f32 {
    let mut starts: Vec<String> = Vec::new();
    for l in lines {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        let mut s = String::new();
        let mut in_digits = false;
        for c in l.chars() {
            if is_digit(c) {
                if !in_digits {
                    s.push('D');
                }
                in_digits = true;
            } else {
                s.push(c);
                in_digits = false;
            }
        }
        starts.push(s.chars().take(3).collect());
    }
    if starts.is_empty() {
        return 0.0;
    }
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for s in &starts {
        *counts.entry(s.as_str()).or_default() += 1;
    }
    let mut v: Vec<usize> = counts.into_values().collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.iter().take(2).sum::<usize>() as f32 / starts.len() as f32
}

#[cfg(test)]
mod tests {
    use super::{canonical, decimal_comma, fix_scripts};

    #[test]
    fn sara_am_and_marks_settle_on_one_spelling() {
        assert_eq!(canonical("นํ้า"), canonical("น้ํา"));
        assert_eq!(canonical("น้ํา"), "น้ำ");
        assert_eq!(canonical("เเก้"), "แก้");
        assert_eq!(canonical("ก่่"), "ก่");
    }

    #[test]
    fn look_alikes_and_amounts() {
        assert_eq!(fix_scripts("W.ศ. ๒๕๖o"), "พ.ศ. ๒๕๖๐");
        assert_eq!(decimal_comma("280,00 บาท 1,234,56 12,345"), "280.00 บาท 1,234.56 12,345");
    }
}
