//! Rich text in a cell: runs of characters with their own font (bold, italic, a colour…), as
//! SpreadsheetML keeps them in a string item's `<r>` runs. A cell keeps them next to its text
//! value ([`crate::Cell::rich`]); the cell's own style is the base every run starts from, and a run
//! only states what differs from it.
//!
//! Run lengths count characters (`char`s) of the cell's text. Runs whose lengths don't add up to
//! the text's length are stale (the text changed without them) and are ignored: the cell then
//! draws plainly, as it did before it had runs.

use serde::{Deserialize, Serialize};

use crate::style::{Color, Font, Underline, VertAlign};

/// Most runs one cell keeps. A run per character of a 32,767-character cell is the most a file
/// can sensibly hold; damaged input with more is merged into the last run.
pub const MAX_RUNS: usize = 32_767;

/// What a run states about its font. `None` is the cell's own font.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunFont {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<Underline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// Points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vert: Option<VertAlign>,
}

impl RunFont {
    /// States nothing: the run looks like the rest of the cell.
    pub fn is_plain(&self) -> bool {
        *self == RunFont::default()
    }

    /// The font this run is drawn with in a cell whose font is `base`.
    pub fn apply(&self, base: &Font) -> Font {
        let mut f = base.clone();
        if let Some(b) = self.bold {
            f.bold = b;
        }
        if let Some(i) = self.italic {
            f.italic = i;
        }
        if let Some(u) = self.underline {
            f.underline = u;
        }
        if let Some(s) = self.strike {
            f.strike = s;
        }
        if let Some(c) = self.color {
            f.color = c;
        }
        if let Some(s) = self.size.filter(|s| s.is_finite() && *s > 0.0) {
            f.size = s.clamp(1.0, 409.0);
        }
        if let Some(n) = self.name.as_ref().filter(|n| !n.is_empty()) {
            f.name = n.clone();
            f.minor = false;
        }
        if let Some(v) = self.vert {
            f.vert = v;
        }
        f
    }

    /// The run's font told as the differences between `font` and the cell's `base` font.
    pub fn diff(font: &Font, base: &Font) -> RunFont {
        RunFont {
            bold: (font.bold != base.bold).then_some(font.bold),
            italic: (font.italic != base.italic).then_some(font.italic),
            underline: (font.underline != base.underline).then_some(font.underline),
            strike: (font.strike != base.strike).then_some(font.strike),
            color: (font.color != base.color).then_some(font.color),
            size: ((font.size - base.size).abs() > 0.001).then_some(font.size),
            name: (font.name != base.name).then(|| font.name.clone()),
            vert: (font.vert != base.vert).then_some(font.vert),
        }
    }

    /// Drops what this run states that the cell's own font now states for the whole cell.
    pub fn clear(&mut self, part: RunPart) {
        match part {
            RunPart::Bold => self.bold = None,
            RunPart::Italic => self.italic = None,
            RunPart::Underline => self.underline = None,
            RunPart::Strike => self.strike = None,
            RunPart::Color => self.color = None,
            RunPart::Size => self.size = None,
            RunPart::Name => self.name = None,
            RunPart::Vert => self.vert = None,
        }
    }
}

/// One part of a run's font, for clearing it when the whole cell is given that part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPart {
    Bold,
    Italic,
    Underline,
    Strike,
    Color,
    Size,
    Name,
    Vert,
}

/// `len` characters drawn with `font`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextRun {
    pub len: u32,
    #[serde(default, skip_serializing_if = "RunFont::is_plain")]
    pub font: RunFont,
}

/// The runs of a cell's text, in order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RichText {
    pub runs: Vec<TextRun>,
}

impl RichText {
    /// Runs from pieces of text and their fonts, merging neighbours that look alike and dropping
    /// empty pieces. `None` when no piece states anything: the text is plain.
    pub fn from_pieces<'a>(pieces: impl IntoIterator<Item = (&'a str, RunFont)>) -> Option<RichText> {
        let mut runs: Vec<TextRun> = Vec::new();
        for (text, font) in pieces {
            let len = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
            push_run(&mut runs, len, font);
        }
        RichText { runs }.normalized()
    }

    /// One font per character, merged into runs. `None` when every character is plain.
    pub fn from_chars(fonts: &[RunFont]) -> Option<RichText> {
        let mut runs: Vec<TextRun> = Vec::new();
        for f in fonts {
            push_run(&mut runs, 1, f.clone());
        }
        RichText { runs }.normalized()
    }

    /// Merges neighbours that look alike and drops empty runs; `None` when nothing is formatted.
    pub fn normalized(self) -> Option<RichText> {
        let mut runs: Vec<TextRun> = Vec::new();
        for r in self.runs {
            push_run(&mut runs, r.len, r.font);
        }
        (!runs.iter().all(|r| r.font.is_plain())).then_some(RichText { runs })
    }

    /// Characters the runs cover.
    pub fn char_len(&self) -> u64 {
        self.runs.iter().map(|r| u64::from(r.len)).sum()
    }

    /// The runs fit `text`: their lengths add up to its length in characters.
    pub fn fits(&self, text: &str) -> bool {
        self.char_len() == text.chars().count() as u64
    }

    /// `text` cut into the runs' pieces with their fonts, or `None` when the runs don't fit it.
    pub fn segments<'a>(&'a self, text: &'a str) -> Option<Vec<(&'a str, &'a RunFont)>> {
        if !self.fits(text) {
            return None;
        }
        let mut out = Vec::with_capacity(self.runs.len());
        let mut chars = text.char_indices();
        let mut start = 0usize;
        for r in &self.runs {
            let mut end = start;
            for _ in 0..r.len {
                match chars.next() {
                    Some((i, ch)) => end = i + ch.len_utf8(),
                    None => break,
                }
            }
            out.push((text.get(start..end).unwrap_or_default(), &r.font));
            start = end;
        }
        Some(out)
    }

    /// One font per character of `text`, or `None` when the runs don't fit it.
    pub fn per_char(&self, text: &str) -> Option<Vec<RunFont>> {
        if !self.fits(text) {
            return None;
        }
        let mut out = Vec::with_capacity(text.len());
        for r in &self.runs {
            out.extend(std::iter::repeat_n(r.font.clone(), r.len as usize));
        }
        Some(out)
    }

    /// Clears `part` from every run (the whole cell now states it); `None` when nothing is left.
    pub fn without(&self, part: RunPart) -> Option<RichText> {
        let mut r = self.clone();
        for run in &mut r.runs {
            run.font.clear(part);
        }
        r.normalized()
    }
}

fn push_run(runs: &mut Vec<TextRun>, len: u32, font: RunFont) {
    if len == 0 {
        return;
    }
    let full = runs.len() >= MAX_RUNS;
    match runs.last_mut() {
        Some(last) if last.font == font || full => last.len = last.len.saturating_add(len),
        _ => runs.push(TextRun { len, font }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold() -> RunFont {
        RunFont { bold: Some(true), ..RunFont::default() }
    }

    #[test]
    fn pieces_merge_and_plain_text_has_no_runs() {
        assert_eq!(RichText::from_pieces([("ab", RunFont::default()), ("", bold())]), None);
        let r = RichText::from_pieces([("a", RunFont::default()), ("b", bold()), ("c", bold())]).unwrap_or_default();
        assert_eq!(r.runs, vec![TextRun { len: 1, font: RunFont::default() }, TextRun { len: 2, font: bold() }]);
        assert_eq!(RichText::from_chars(&[RunFont::default(), bold(), bold()]), Some(r));
    }

    #[test]
    fn segments_count_characters_and_ignore_runs_that_do_not_fit() {
        let r = RichText::from_pieces([("สวัส", RunFont::default()), ("ดี", bold())]).unwrap_or_default();
        let segs = r.segments("สวัสดี").unwrap_or_default();
        assert_eq!(segs.iter().map(|s| s.0).collect::<Vec<_>>(), vec!["สวัส", "ดี"]);
        assert!(r.segments("สวัสดีครับ").is_none());
        assert_eq!(r.per_char("สวัสดี").map(|v| v.len()), Some(6));
    }

    #[test]
    fn a_whole_cell_format_clears_the_runs() {
        let r = RichText::from_pieces([("a", RunFont::default()), ("b", bold())]).unwrap_or_default();
        assert_eq!(r.without(RunPart::Bold), None);
        assert!(r.without(RunPart::Italic).is_some());
    }

    #[test]
    fn a_run_applies_and_diffs_against_the_cell_font() {
        let base = Font::default();
        let f = bold().apply(&base);
        assert!(f.bold);
        assert_eq!(RunFont::diff(&f, &base), bold());
        assert!(RunFont::diff(&base, &base).is_plain());
    }
}
