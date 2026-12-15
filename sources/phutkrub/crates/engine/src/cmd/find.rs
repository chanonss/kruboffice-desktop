//! Home › Editing: Find and Replace across slide text, table cells and speaker notes.

use std::sync::Arc;

use deckcraft_model::text::RunKind;
use deckcraft_model::{Paragraph, Shape, ShapeKind, Slide, TextBody};
use serde_json::{Value, json};

use super::{CommandSpec, bad, bool_or, cmd, has_doc, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "text.find",
            "Find",
            ["Home", "Editing"],
            None,
            "{text, matchCase?: bool, wholeWords?: bool (Thai words too, by the dictionary word breaker), except?: [string] | string (matches inside these words are skipped)} → [{slide, shape (null = notes), cell?: [row, col], para, start, end}] (char offsets in the paragraph)",
            has_doc,
            find
        ),
        cmd!(
            "text.replace",
            "Replace",
            ["Home", "Editing"],
            None,
            "{text, with, matchCase?, wholeWords?, except?, at?: a text.find match (replace just that one; default: replace all)} → {replaced, skipped (inside exception words)}",
            has_doc,
            replace
        ),
        cmd!(
            query "text.containingWords",
            "Words Containing Find What",
            ["Home", "Editing"],
            None,
            "{text, matchCase?, limit?: 20} → {words: [{word, count}]} (words of the presentation that contain `text` but are not it, for exception words, REPLEX.1)",
            has_doc,
            containing_words
        ),
    ]
}

/// Where a text body lives on a slide.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Loc {
    shape: Option<u64>,
    cell: Option<(usize, usize)>,
}

/// Visit every text body on a slide: shapes depth-first (groups, table cells), then the notes.
fn bodies(slide: &mut Slide, f: &mut dyn FnMut(Loc, &mut TextBody)) {
    fn rec(shapes: &mut [Shape], depth: usize, f: &mut dyn FnMut(Loc, &mut TextBody)) {
        if depth > 64 {
            return;
        }
        for sh in shapes {
            let id = Some(u64::from(sh.id.0));
            if let Some(t) = &mut sh.text {
                f(Loc { shape: id, cell: None }, t);
            }
            match &mut sh.kind {
                ShapeKind::Table(t) => {
                    for (r, row) in t.rows.iter_mut().enumerate() {
                        for (c, cell) in row.cells.iter_mut().enumerate() {
                            f(Loc { shape: id, cell: Some((r, c)) }, &mut cell.text);
                        }
                    }
                }
                ShapeKind::Group { children, .. } => rec(children, depth + 1, f),
                _ => {}
            }
        }
    }
    rec(&mut slide.shapes, 0, f);
    f(Loc { shape: None, cell: None }, &mut slide.notes);
}

struct Opts {
    pat: Vec<char>,
    case: bool,
    /// Whole words by the characters around a match (Find what without Thai).
    whole: bool,
    /// Exception words, and whole words by the Thai dictionary word breaker (REPLEX.1).
    rules: krub_thai_find::Rules,
}

/// Exception words: a list of strings, or one string of words separated by commas or spaces.
fn except_param(p: &Value) -> Vec<String> {
    match p.get("except") {
        Some(Value::Array(a)) => krub_thai_find::parse_list(&a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")),
        Some(Value::String(t)) => krub_thai_find::parse_list(t),
        _ => Vec::new(),
    }
}

impl Opts {
    fn from(p: &Value, cmd: &str) -> Result<Self> {
        let pat: Vec<char> = str_param(p, "text").unwrap_or("").chars().collect();
        if pat.is_empty() {
            return Err(bad(cmd, "missing `text`"));
        }
        let case = bool_or(p, "matchCase", false);
        let whole = bool_or(p, "wholeWords", false);
        // Between two Thai letters the character test never sees a boundary: Thai Find what uses
        // the dictionary word breaker instead.
        let thai = krub_thai_find::wants_thai_whole_word(&pat.iter().collect::<String>(), whole);
        let rules = krub_thai_find::Rules { except: except_param(p), match_case: case, thai_whole_word: thai };
        Ok(Opts { pat, case, whole: whole && !thai, rules })
    }
    fn eq(&self, a: char, b: char) -> bool {
        a == b || (!self.case && a.to_lowercase().eq(b.to_lowercase()))
    }
    /// Non-overlapping matches as char ranges.
    fn matches(&self, text: &[char]) -> Vec<(usize, usize)> {
        let n = self.pat.len();
        let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
        let mut out = vec![];
        let mut i = 0;
        while i + n <= text.len() {
            let hit = text[i..i + n].iter().zip(&self.pat).all(|(a, b)| self.eq(*a, *b))
                && (!self.whole || (!word(i.checked_sub(1).and_then(|j| text.get(j))) && !word(text.get(i + n))));
            if hit {
                out.push((i, i + n));
                i += n;
            } else {
                i += 1;
            }
        }
        out
    }
}

fn para_chars(p: &Paragraph) -> Vec<char> {
    p.runs.iter().flat_map(|r| r.content().chars()).collect()
}

/// Matches that lie wholly in plain text runs (never inside a field, equation or break).
fn para_matches(p: &Paragraph, o: &Opts) -> Vec<(usize, usize)> {
    para_matches_counted(p, o).0
}

/// [`para_matches`] kept by the exception words and Thai whole words, and how many lie inside an
/// exception word.
fn para_matches_counted(p: &Paragraph, o: &Opts) -> (Vec<(usize, usize)>, usize) {
    let all = plain_matches(p, o);
    if !o.rules.active() || all.is_empty() {
        return (all, 0);
    }
    let text: String = para_chars(p).into_iter().collect();
    // Char offsets to byte offsets.
    let bytes: Vec<usize> = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
    let checker = krub_thai_find::Checker::new(&text, &o.rules);
    let mut kept = Vec::new();
    let mut skipped = 0usize;
    for (a, b) in all {
        let (Some(&x), Some(&y)) = (bytes.get(a), bytes.get(b)) else { continue };
        match checker.verdict(x..y) {
            krub_thai_find::Verdict::Keep => kept.push((a, b)),
            krub_thai_find::Verdict::Except => skipped += 1,
            krub_thai_find::Verdict::NotWord => {}
        }
    }
    (kept, skipped)
}

/// The words of the presentation (slides, tables, notes) that contain `text` but are not it, most
/// frequent first: the exception words a Replace All would change inside (REPLEX.1).
fn containing_words(s: &mut Session, p: &Value) -> Result<Value> {
    let text = str_param(p, "text").unwrap_or("").to_string();
    let case = bool_or(p, "matchCase", false);
    let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(20).min(200) as usize;
    let st = s.doc()?;
    let mut texts: Vec<String> = Vec::new();
    for sl in &st.doc.slides {
        let mut sl = (**sl).clone();
        bodies(&mut sl, &mut |_, t| texts.extend(t.paragraphs.iter().map(|para| para_chars(para).into_iter().collect::<String>())));
    }
    let words = krub_thai_find::containing_words(texts.iter().map(String::as_str), &text, case, limit);
    Ok(json!({"words": words.iter().map(|c| json!({"word": c.word, "count": c.count})).collect::<Vec<_>>()}))
}

fn plain_matches(p: &Paragraph, o: &Opts) -> Vec<(usize, usize)> {
    let mut spans = vec![];
    let mut off = 0;
    for r in &p.runs {
        let n = r.char_len();
        spans.push((off, off + n, matches!(r.kind, RunKind::Text)));
        off += n;
    }
    o.matches(&para_chars(p)).into_iter().filter(|&(a, b)| spans.iter().all(|&(s, e, text)| text || e <= a || s >= b || s == e)).collect()
}

/// Replace chars `a..b` of the paragraph; the replacement takes the first run's formatting.
fn splice(p: &mut Paragraph, a: usize, b: usize, with: &str) {
    let mut off = 0;
    let mut placed = false;
    for r in &mut p.runs {
        let chars: Vec<char> = r.content().chars().collect();
        let (s, e) = (off, off + chars.len());
        off = e;
        if e <= a || s >= b {
            continue;
        }
        let keep_head: String = chars[..a.saturating_sub(s)].iter().collect();
        let keep_tail: String = chars[b.saturating_sub(s).min(chars.len())..].iter().collect();
        r.text = if placed { keep_tail } else { format!("{keep_head}{with}{keep_tail}") };
        placed = true;
    }
    if p.runs.len() > 1 {
        p.runs.retain(|r| !(r.text.is_empty() && matches!(r.kind, RunKind::Text)));
    }
}

fn find(s: &mut Session, p: &Value) -> Result<Value> {
    let o = Opts::from(p, "text.find")?;
    let st = s.doc()?;
    let mut out = vec![];
    for (i, sl) in st.doc.slides.iter().enumerate() {
        let mut sl = (**sl).clone();
        bodies(&mut sl, &mut |loc, t| {
            for (pi, para) in t.paragraphs.iter().enumerate() {
                for (a, b) in para_matches(para, &o) {
                    out.push(json!({"slide": i, "shape": loc.shape, "cell": loc.cell.map(|(r, c)| [r, c]), "para": pi, "start": a, "end": b}));
                }
            }
        });
    }
    Ok(Value::Array(out))
}

fn replace(s: &mut Session, p: &Value) -> Result<Value> {
    let o = Opts::from(p, "text.replace")?;
    let with = str_param(p, "with").unwrap_or("").to_string();
    let at = p.get("at").filter(|v| v.is_object()).map(|v| -> Result<(usize, Loc, usize, usize)> {
        let n = |k: &str| v.get(k).and_then(Value::as_u64).map(|x| x as usize).ok_or_else(|| bad("text.replace", format!("`at` needs `{k}`")));
        let cell = v.get("cell").and_then(Value::as_array).and_then(|c| Some((c.first()?.as_u64()? as usize, c.get(1)?.as_u64()? as usize)));
        Ok((n("slide")?, Loc { shape: v.get("shape").and_then(Value::as_u64), cell }, n("para")?, n("start")?))
    });
    let at = at.transpose()?;
    let mut skipped = 0usize;
    let count = s.edit(|doc, _| {
        let mut count = 0;
        for (i, slp) in doc.slides.iter_mut().enumerate() {
            if at.is_some_and(|a| a.0 != i) {
                continue;
            }
            let mut sl = (**slp).clone();
            let mut changed = 0;
            bodies(&mut sl, &mut |loc, t| {
                if at.is_some_and(|a| a.1 != loc) {
                    return;
                }
                for (pi, para) in t.paragraphs.iter_mut().enumerate() {
                    if at.is_some_and(|a| a.2 != pi) {
                        continue;
                    }
                    let (found, n) = para_matches_counted(para, &o);
                    skipped += n;
                    for (a, b) in found.into_iter().rev() {
                        if at.is_some_and(|x| x.3 != a) {
                            continue;
                        }
                        splice(para, a, b, &with);
                        changed += 1;
                    }
                }
            });
            if changed > 0 {
                *slp = Arc::new(sl);
                count += changed;
            }
        }
        if count == 0 {
            return Err(bad("text.replace", "no matches"));
        }
        Ok(count)
    })?;
    Ok(json!({"replaced": count, "skipped": skipped}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_model::{Run, RunProps};

    fn opts(t: &str, case: bool, whole: bool) -> Opts {
        Opts { pat: t.chars().collect(), case, whole, rules: krub_thai_find::Rules::default() }
    }

    #[test]
    fn matching_honours_case_and_whole_words() {
        let t: Vec<char> = "Cat cat category".chars().collect();
        assert_eq!(opts("cat", false, false).matches(&t).len(), 3);
        assert_eq!(opts("cat", true, false).matches(&t).len(), 2);
        assert_eq!(opts("cat", false, true).matches(&t), vec![(0, 3), (4, 7)]);
    }

    fn text_run(t: &str) -> Run {
        Run { text: t.into(), props: RunProps::default(), kind: RunKind::Text }
    }

    fn br() -> Run {
        Run { text: String::new(), props: RunProps::default(), kind: RunKind::Break }
    }

    #[test]
    fn a_match_never_spans_a_line_break() {
        let p = Paragraph { runs: vec![text_run("a"), br(), text_run("b")], ..Default::default() };
        assert!(para_matches(&p, &opts("ab", true, false)).is_empty());
    }

    #[test]
    fn offsets_count_a_line_break_as_one_char() {
        let p = Paragraph { runs: vec![text_run("ab"), br(), text_run("cd")], ..Default::default() };
        assert_eq!(para_matches(&p, &opts("cd", true, false)), vec![(3, 5)]);
    }

    #[test]
    fn splice_after_a_line_break_keeps_the_break() {
        let mut p = Paragraph { runs: vec![text_run("ab"), br(), text_run("cd")], ..Default::default() };
        splice(&mut p, 3, 5, "X");
        assert_eq!(p.text(), "ab\u{b}X");
        assert_eq!(p.runs[1].kind, RunKind::Break);
    }

    #[test]
    fn splice_across_runs_keeps_the_first_runs_format() {
        let bold = RunProps { bold: Some(true), ..Default::default() };
        let mut p = Paragraph {
            runs: vec![
                Run { text: "Hel".into(), props: bold.clone(), kind: RunKind::Text },
                Run { text: "lo world".into(), props: RunProps::default(), kind: RunKind::Text },
            ],
            ..Default::default()
        };
        splice(&mut p, 1, 5, "ola");
        assert_eq!(para_chars(&p).iter().collect::<String>(), "Hola world");
        assert_eq!(p.runs[0].text, "Hola");
        assert_eq!(p.runs[0].props, bold);
    }

    #[test]
    fn thai_exception_words_and_whole_words() {
        // REPLEX.1 (feedback row 46): replacing ข้า with ฉัน must leave ข้าพเจ้า and ข้าว whole.
        let p = Paragraph {
            runs: vec![text_run("ข้าพเจ้าขอรับรองว่า ข้า กินข้าวแล้ว ข้าจะไปตลาด")], ..Default::default()
        };
        let o = Opts::from(&json!({"text": "ข้า", "except": ["ข้าพเจ้า", "ข้าว"]}), "text.find").unwrap();
        let (kept, skipped) = para_matches_counted(&p, &o);
        assert_eq!((kept.len(), skipped), (2, 2));
        let o = Opts::from(&json!({"text": "ข้า", "wholeWords": true}), "text.find").unwrap();
        assert_eq!(para_matches(&p, &o).len(), 2);
        let mut q = p.clone();
        for (a, b) in para_matches(&q.clone(), &o).into_iter().rev() {
            splice(&mut q, a, b, "ฉัน");
        }
        assert_eq!(q.text(), "ข้าพเจ้าขอรับรองว่า ฉัน กินข้าวแล้ว ฉันจะไปตลาด");
        // Latin whole words keep the character test.
        let o = Opts::from(&json!({"text": "cat", "wholeWords": true}), "text.find").unwrap();
        let p = Paragraph { runs: vec![text_run("cat category")], ..Default::default() };
        assert_eq!(para_matches(&p, &o), vec![(0, 3)]);
    }
}
