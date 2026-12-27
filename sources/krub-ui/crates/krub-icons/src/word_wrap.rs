//! Lines of the interface's own text that end between words. Thai is written without spaces
//! between words, and egui ends a line of it at any character; here a dictionary (ICU4X, the one
//! the apps wrap Thai documents with) says where its words are.

use std::borrow::Cow;
use std::sync::OnceLock;

use egui::{Color32, FontId, Response, Ui};
use icu_segmenter::options::WordBreakInvariantOptions;
use icu_segmenter::{WordSegmenter, WordSegmenterBorrowed};

fn segmenter() -> &'static WordSegmenterBorrowed<'static> {
    static SEGMENTER: OnceLock<WordSegmenterBorrowed<'static>> = OnceLock::new();
    SEGMENTER.get_or_init(|| WordSegmenter::new_dictionary(WordBreakInvariantOptions::default()))
}

fn is_thai(c: char) -> bool {
    matches!(c, '\u{0E01}'..='\u{0E5B}')
}

/// Words the dictionary doesn't have, mostly loanwords of the interface, and some it misses after
/// another: it parts them, and often the words after them. A word that has another of the list in it stands before that one.
const KNOWN: &[&str] = &[
    "เปอร์เซ็นไทล์",
    "เปอร์เซ็นต์",
    "โปรเจ็กเตอร์",
    "แกลเลอรี",
    "โซลเวอร์",
    "ไฮไลต์",
    "ลิมิต",
    "ยกเว้น",
    "อย่างน้อย",
    "หนึ่ง",
    "รายละเอียด",
    "สำหรับ",
    "ตามแนว",
    "กลาง",
    "กลุ่ม",
    "ปลายขวา",
    "ความลับ",
    "ผลการ",
    "การกด",
    "การค้นหา",
    "การจัด",
    "การพิมพ์",
    "การเตรียม",
    "เวิร์กบุ๊ก",
    "เวิร์กชีต",
    "ชีต",
    "โปรเจกต์",
    "เอเจนต์",
    "เว็บไซต์",
    "เว็บ",
    "เอฟเฟกต์",
    "โอเพนซอร์ส",
    "คิวอาร์โค้ด",
    "คิวอาร์",
    "อัปเดต",
    "ป๊อปอัป",
    "คอนทราสต์",
    "อารบิก",
    "สไลเซอร์",
    "สไลด์",
    "โปรแกรม",
    "เดสก์ท็อป",
    "สตูดิโอ",
    "ลินุกซ์",
    "เมทริกซ์",
    "แพตช์",
    "ริบบอน",
    "ริบบิ้น",
    "ลูกศร",
    "รูปภาพ",
    "รูปแบบ",
    "โปรไฟล์",
    "ไฟล์",
    "เซลล์",
    "ฟอนต์",
    "เอกซ์โพเนนเชียล",
    "ซีริลลิก",
    "ฮิสโทแกรม",
    "พาเรโต",
    "บล็อก",
    "ล็อก",
    "คอมมิต",
    "ดรอปดาวน์",
    "โฟลเดอร์",
    "อัตโนมัติ",
    "พอยต์",
    "เซ็นไทล์",
    "เช็กอีกที",
    "เลเซอร์",
    "แดชบอร์ด",
    "เคอร์เซอร์",
    "ข้อคิดเห็น",
];

/// The word boundaries of `text`, ascending: around each [`KNOWN`] word, and the dictionary's in
/// what is between them.
fn boundaries(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut at = 0;
    let between = |from: usize, to: usize, out: &mut Vec<usize>| {
        if let Some(part) = text.get(from..to).filter(|p| !p.is_empty()) {
            out.extend(segmenter().segment_str(part).map(|b| from + b));
        }
    };
    while let Some(c) = text.get(at..).and_then(|rest| rest.chars().next()) {
        let rest = text.get(at..).unwrap_or("");
        match KNOWN.iter().find(|w| rest.starts_with(**w)) {
            Some(word) => {
                between(from, at, &mut out);
                out.push(at);
                at += word.len();
                out.push(at);
                from = at;
            }
            None => at += c.len_utf8(),
        }
    }
    between(from, text.len(), &mut out);
    out.dedup();
    out
}

/// Whether what is written before and after this place may be pulled apart at all: never a vowel or
/// tone mark from its consonant, nor a repeat or shortening mark from its word.
fn may_part(before: char, after: char) -> bool {
    let holds_on =
        matches!(after, '\u{0E2F}'..='\u{0E3A}' | '\u{0E45}'..='\u{0E4E}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{0300}'..='\u{036F}');
    let leads = matches!(before, '\u{0E40}'..='\u{0E44}' | '\u{200D}');
    !holds_on && !leads
}

/// Whether a line may end at a word boundary between these two characters.
fn may_end(before: char, after: char) -> bool {
    if after.is_whitespace() {
        return false;
    }
    if before.is_whitespace() {
        // The repeat mark belongs to the word before the space: ค่อย ๆ.
        return before != '\u{A0}' && after != 'ๆ';
    }
    (is_thai(before) || is_thai(after))
        && may_part(before, after)
        && !matches!(before, '(' | '[' | '{' | '“' | '‘' | '"' | '\'' | '«')
        && !matches!(after, ')' | ']' | '}' | '”' | '’' | '"' | '\'' | '»' | '.' | ',' | ':' | ';' | '!' | '?' | '%' | '…' | '/')
}

/// The places inside `text` that `ok` allows, from `bounds`.
fn places(text: &str, bounds: impl Iterator<Item = usize>, ok: fn(char, char) -> bool) -> Vec<usize> {
    bounds
        .filter(|at| {
            let (Some(before), Some(after)) = (text.get(..*at), text.get(*at..)) else { return false };
            matches!((before.chars().next_back(), after.chars().next()), (Some(b), Some(a)) if ok(b, a))
        })
        .collect()
}

/// `text` with a line break wherever a line is full, `measure` giving a piece's width.
fn broken(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let words = places(line, boundaries(line).into_iter(), may_end);
        let mut start = 0;
        while let Some(rest) = line.get(start..) {
            if measure(rest.trim_end()) <= width {
                break;
            }
            let mut fits = |at: &usize| line.get(start..*at).is_some_and(|piece| measure(piece.trim_end()) <= width);
            let full = words.iter().copied().filter(|at| *at > start).take_while(|at| fits(at)).last();
            // A word longer than the line is parted inside, but never within a letter and its marks.
            let end = full.or_else(|| {
                let inside = places(line, line.char_indices().map(|(at, _)| at).filter(|at| *at > start), may_part);
                inside.iter().copied().take_while(|at| fits(at)).last().or(inside.first().copied())
            });
            let Some((end, piece)) = end.and_then(|end| Some((end, line.get(start..end)?))) else { break };
            // A space at the end of a full line would make egui break it once more.
            out.push_str(piece.trim_end());
            out.push('\n');
            start = end;
        }
        out.push_str(line.get(start..).unwrap_or(""));
    }
    out
}

/// `text` in lines of at most `width`, each ending between words: draw it with the same `font`.
/// Text without Thai is left to egui, which ends lines at spaces.
pub fn lines<'a>(ui: &Ui, text: &'a str, font: &FontId, width: f32) -> Cow<'a, str> {
    if !text.chars().any(is_thai) || !width.is_finite() || width < 1.0 {
        return Cow::Borrowed(text);
    }
    let measure = |piece: &str| ui.painter().layout_no_wrap(piece.to_owned(), font.clone(), Color32::WHITE).size().x;
    // The whole width too, so other fonts (in the browser they arrive later) are measured again.
    let whole = measure(text);
    if whole <= width {
        return Cow::Borrowed(text);
    }
    let id = crate::compat::scope_id(ui).with(("krub_word_wrap", text, font));
    let kept = ui.data(|d| d.get_temp::<(f32, f32, String)>(id)).filter(|(w, all, _)| (*w, *all) == (width, whole));
    if let Some((_, _, lines)) = kept {
        return Cow::Owned(lines);
    }
    // Half a point less, for egui's own rounding.
    let lines = broken(text, width - 0.5, measure);
    ui.data_mut(|d| d.insert_temp(id, (width, whole, lines.clone())));
    Cow::Owned(lines)
}

/// A label in lines across the room there is, named by its text as written.
pub fn label(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    show(ui, text, font, color, None)
}

/// As [`label`], for text that can't be selected.
pub fn plain(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    show(ui, text, font, color, Some(false))
}

fn show(ui: &mut Ui, text: &str, font: FontId, color: Color32, selectable: Option<bool>) -> Response {
    let shown = lines(ui, text, &font, ui.available_width()).into_owned();
    let broke = shown != text;
    let mut label = egui::Label::new(egui::RichText::new(shown).font(font).color(color)).wrap();
    if let Some(on) = selectable {
        label = label.selectable(on);
    }
    let out = ui.add(label);
    if broke {
        out.widget_info(|| egui::WidgetInfo::labeled(crate::compat::Role::Label, true, text));
    }
    out
}

/// The interface's text font at `size`.
pub fn body(ui: &Ui, size: f32) -> FontId {
    FontId::new(size, egui::TextStyle::Body.resolve(ui.style()).family)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten to a character that takes room; marks above and below take none.
    fn width(s: &str) -> f32 {
        s.chars().filter(|c| !matches!(c, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')).count() as f32 * 10.0
    }

    const TEXT: &str = "ปรับว่าจะให้เห็นเนื้อหาเอกสารผ่านริบบิ้นและแผงข้างมากน้อยแค่ไหน";

    #[test]
    fn thai_lines_end_between_words() {
        let words = places(TEXT, boundaries(TEXT).into_iter(), may_end);
        for w in (120..560).step_by(10) {
            let out = broken(TEXT, w as f32, width);
            assert_eq!(out.replace('\n', ""), TEXT, "nothing is lost");
            let mut at = 0;
            for line in out.split('\n') {
                assert!(width(line) <= w as f32, "{line} at {w}");
                at += line.len();
                assert!(at == TEXT.len() || words.contains(&at), "{line} ends inside a word at {w}");
            }
        }
        assert!(!broken(TEXT, 480.0, width).contains("น้อ\nย"));
    }

    #[test]
    fn marks_stay_with_their_letter_even_in_a_word_too_long_for_the_line() {
        for text in ["ที่นี่ผู้ใหญ่กำลังน้ำเปล่าเก่าแก่ๆ", TEXT] {
            for w in 1..80 {
                let out = broken(text, w as f32, width);
                assert_eq!(out.replace('\n', ""), text);
                for (i, line) in out.split('\n').enumerate() {
                    let (Some(first), Some(last)) = (line.chars().next(), line.chars().next_back()) else { panic!("an empty line in {out:?}") };
                    assert!(i == 0 || may_part('ก', first), "{line} starts with a mark");
                    assert!(may_part(last, 'ก'), "{line} ends with a vowel written before its letter");
                }
            }
        }
    }

    #[test]
    fn spaces_and_punctuation_are_kept_as_written() {
        assert!(broken("ริบบิ้น เมนู และกล่องโต้ตอบ", 100.0, width).starts_with("ริบบิ้น เมนู\nและ"));
        let out = broken("ย่อ/ขยาย (เอกสาร) 100% ใหม่", 60.0, width);
        assert!(out.split('\n').all(|l| !l.starts_with([' ', '/', ')', '%']) && !l.trim_end().ends_with('(')), "{out}");
        assert_eq!(broken("หนึ่ง\n\nสอง", 500.0, width), "หนึ่ง\n\nสอง");
        assert_eq!(broken("", 10.0, width), "");
    }

    #[test]
    fn loanwords_and_the_words_after_them_stay_whole() {
        for (text, words) in [
            ("ตั้งชื่อชีตก่อนเปิดเวิร์กบุ๊กที่บันทึกไว้", &["ชีต", "ก่อน", "เวิร์กบุ๊ก", "บันทึก"][..]),
            ("แสดงเส้นนำแนวเมื่อย้ายรูปภาพและรูปร่าง", &["รูปภาพ"]),
            ("จึงยังเปิดเอฟเฟกต์ภาพเคลื่อนไหวไว้เมื่อกดปุ่มลูกศร", &["เอฟเฟกต์", "ลูกศร"]),
            ("ตรวจหาอัปเดตไม่ได้ ลองอีกครั้ง", &["อัปเดต", "ครั้ง"]),
            ("แสดงข้อคิดเห็นทั้งหมดไว้ข้างหน้าเอกสาร ข้อคิดเห็นใหม่อยู่ล่างสุด", &["ข้อคิดเห็น"]),
            ("และเมนูกับปุ่มค่อย ๆ ปรากฏ", &["ค่อย ๆ"]),
            ("จำนวนหน้าตามแนวกว้างยกเว้นหน้าแรกอย่างน้อยหนึ่งหน้า", &["ตาม", "แนว", "กว้าง", "ยกเว้น", "หนึ่ง"]),
        ] {
            for w in (100..400).step_by(10) {
                let out = broken(text, w as f32, width);
                for word in words {
                    assert!(out.contains(word), "{word} is parted at {w}: {out}");
                }
            }
        }
    }

    #[test]
    fn hostile_text_ends() {
        let many = "\u{0E49}".repeat(400) + &"เ".repeat(400) + "a\u{0301}\u{200D}" + &"ก".repeat(2000);
        assert_eq!(broken(&many, 0.0, width).replace('\n', ""), many);
        assert_eq!(broken(&many, 50.0, width).replace('\n', ""), many);
    }
}
