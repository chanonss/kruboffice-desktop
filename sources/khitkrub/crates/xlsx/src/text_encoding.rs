//! Text-file encodings for CSV/TSV/TXT (KhitKrub, ENC.1). `craft-csv` guesses only between
//! Windows-1252 and Windows-1256 when a file isn't UTF-8; Thai programs (accounting software such
//! as Express, older Excel "CSV" saves on Thai Windows) write Windows-874 (TIS-620), which then
//! read as Latin letters (`¹éÓÂÒ` for `น้ำยา`). Here a file that isn't UTF-8 is read as
//! Windows-874 when its high bytes make well-formed Thai, and the user can pick the encoding.

/// The encoding a text file is read in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextEncoding {
    /// A byte order mark, else UTF-8 when the bytes are UTF-8, else Thai Windows-874 when they read
    /// as Thai, else `craft-csv`'s Windows-1256/1252 guess.
    #[default]
    Auto,
    Utf8,
    /// Thai: Windows-874, a superset of TIS-620.
    Windows874,
    /// Western European.
    Windows1252,
}

impl TextEncoding {
    /// The name `file.open`'s `encoding` parameter takes and its result reports.
    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Utf8 => "utf-8",
            Self::Windows874 => "windows-874",
            Self::Windows1252 => "windows-1252",
        }
    }

    /// Reads a parameter value (`auto`, `utf-8`, `windows-874`/`tis-620`, `windows-1252`).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "auto" | "" => Some(Self::Auto),
            "utf-8" | "utf8" => Some(Self::Utf8),
            "windows-874" | "cp874" | "tis-620" | "tis620" | "thai" => Some(Self::Windows874),
            "windows-1252" | "cp1252" | "latin1" | "latin-1" | "western" => Some(Self::Windows1252),
            _ => None,
        }
    }
}

/// Windows-874 code points for bytes 0x80–0xA0 that aren't Thai letters (`None`: undefined).
fn cp874_low(b: u8) -> Option<char> {
    match b {
        0x80 => Some('\u{20AC}'),
        0x85 => Some('\u{2026}'),
        0x91 => Some('\u{2018}'),
        0x92 => Some('\u{2019}'),
        0x93 => Some('\u{201C}'),
        0x94 => Some('\u{201D}'),
        0x95 => Some('\u{2022}'),
        0x96 => Some('\u{2013}'),
        0x97 => Some('\u{2014}'),
        0xA0 => Some('\u{00A0}'),
        _ => None,
    }
}

/// One Windows-874 byte as a character; undefined bytes are U+FFFD.
fn cp874_char(b: u8) -> char {
    match b {
        0x00..=0x7F => b as char,
        // Thai letters, vowels, tone marks, digits: TIS-620 is Unicode's Thai block shifted by 0xD60.
        0xA1..=0xDA | 0xDF..=0xFB => char::from_u32(u32::from(b) + 0x0E01 - 0xA1).unwrap_or('\u{FFFD}'),
        _ => cp874_low(b).unwrap_or('\u{FFFD}'),
    }
}

fn decode_cp874(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| cp874_char(b)).collect()
}

/// Western Windows-1252 (with the five undefined bytes kept as their Latin-1 controls).
fn decode_cp1252(bytes: &[u8]) -> String {
    // craft-csv's guess reads Windows-1252 unless the text reads as Arabic; force 1252 byte by byte.
    const CP1252: [u32; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018,
        0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => CP1252.get(usize::from(b - 0x80)).and_then(|&c| char::from_u32(c)).unwrap_or('\u{FFFD}'),
            _ => char::from(b),
        })
        .collect()
}

/// Thai consonants ก–ฮ.
fn is_consonant(b: u8) -> bool {
    (0xA1..=0xCE).contains(&b)
}

/// Vowels and marks that sit on or after a consonant: ะ ั า ำ ิ ี ึ ื ุ ู ฺ ็ ่ ้ ๊ ๋ ์ ํ ๎.
fn follows_consonant(b: u8) -> bool {
    matches!(b, 0xD0..=0xDA | 0xE7..=0xEE)
}

/// Vowels written before the consonant: เ แ โ ใ ไ.
fn is_leading_vowel(b: u8) -> bool {
    (0xE0..=0xE4).contains(&b)
}

/// Thai characters that stand on their own: ฯ ฿ ๆ ๏ ๐–๙ ๚ ๛.
fn is_standalone(b: u8) -> bool {
    matches!(b, 0xCF | 0xDF | 0xE6 | 0xEF..=0xFB)
}

/// Whether bytes that aren't UTF-8 read as Windows-874 Thai: enough Thai bytes, almost all of them
/// where Thai spelling puts them (a mark after a consonant or another mark, a leading vowel before
/// a consonant), next to other Thai bytes rather than inside Latin words, and almost no bytes the
/// code page leaves undefined. Western text in Windows-1252 (`è` is 0xE8, Thai's ่) has its
/// accents after Latin letters, and Arabic in Windows-1256 puts "leading vowels" at word ends.
pub(crate) fn reads_as_thai(bytes: &[u8]) -> bool {
    let mut thai = 0usize;
    let mut bad = 0usize;
    let mut in_runs = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b < 0x80 {
            continue;
        }
        let before = i.checked_sub(1).and_then(|j| bytes.get(j)).copied();
        let after = bytes.get(i + 1).copied();
        if cp874_low(b).is_some() {
            // Punctuation (curly quotes, dashes, …) and the no-break space: no evidence either way.
            continue;
        }
        if !(0xA1..=0xDA).contains(&b) && !(0xDF..=0xFB).contains(&b) {
            bad += 1;
            continue;
        }
        thai += 1;
        if before.is_some_and(|x| x >= 0xA1) || after.is_some_and(|x| x >= 0xA1) {
            in_runs += 1;
        }
        let ok = if follows_consonant(b) {
            before.is_some_and(|x| is_consonant(x) || follows_consonant(x))
        } else if is_leading_vowel(b) {
            after.is_some_and(is_consonant)
        } else {
            is_consonant(b) || is_standalone(b)
        };
        if !ok {
            bad += 1;
        }
    }
    thai >= 2 && bad * 20 <= thai && in_runs * 10 >= thai * 8
}

/// Decodes the bytes of a text file in `encoding`. Returns the text and the legacy encoding that
/// was used (`None` for UTF-8 and UTF-16, with or without a byte order mark).
pub fn decode_text_with(bytes: &[u8], encoding: TextEncoding) -> (String, Option<TextEncoding>) {
    let has_bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]) || bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
    match encoding {
        TextEncoding::Utf8 => {
            let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            (String::from_utf8_lossy(b).into_owned(), None)
        }
        TextEncoding::Windows874 => (decode_cp874(bytes), Some(TextEncoding::Windows874)),
        TextEncoding::Windows1252 => (decode_cp1252(bytes), Some(TextEncoding::Windows1252)),
        TextEncoding::Auto if has_bom || std::str::from_utf8(bytes).is_ok() => (craft_csv::decode_text(bytes), None),
        TextEncoding::Auto if reads_as_thai(bytes) => (decode_cp874(bytes), Some(TextEncoding::Windows874)),
        // craft-csv's guess (Windows-1256 Arabic or Windows-1252); reported as Western either way,
        // which is what the encoding choice offers instead of Thai.
        TextEncoding::Auto => (craft_csv::decode_text(bytes), Some(TextEncoding::Windows1252)),
    }
}

/// [`decode_text_with`] in [`TextEncoding::Auto`]: `craft_csv::decode_text`, plus Thai.
pub fn decode_text(bytes: &[u8]) -> String {
    decode_text_with(bytes, TextEncoding::Auto).0
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Thai text as Windows-874 bytes (the inverse of [`cp874_char`] for Thai and ASCII).
    fn cp874(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| match c {
                '\u{0E01}'..='\u{0E5B}' => u8::try_from(u32::from(c) - 0x0E01 + 0xA1).unwrap(),
                _ => u8::try_from(u32::from(c)).unwrap(),
            })
            .collect()
    }

    #[test]
    fn a_thai_csv_from_an_accounting_program_reads_as_thai() {
        // The user's report: น้ำยาถูพื้น showed as ¹éÓÂÒ¶Ù¾×é¹.
        let src = "รหัส,ชื่อสินค้า,จำนวน\r\n001,น้ำยาถูพื้น,12\r\n002,เก้าอี้พลาสติก,3\r\n003,ปากกาลูกลื่น ๆ,100\r\n";
        let bytes = cp874(src);
        assert!(std::str::from_utf8(&bytes).is_err());
        assert_eq!(decode_text_with(&bytes, TextEncoding::Auto), (src.to_string(), Some(TextEncoding::Windows874)));
        assert_eq!(decode_text(&cp874("น้ำยาถูพื้น")), "น้ำยาถูพื้น");
    }

    #[test]
    fn utf8_and_boms_are_not_thai_guesses() {
        assert_eq!(decode_text_with("น้ำ,1".as_bytes(), TextEncoding::Auto), ("น้ำ,1".to_string(), None));
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice("ไทย".as_bytes());
        assert_eq!(decode_text_with(&b, TextEncoding::Auto), ("ไทย".to_string(), None));
    }

    #[test]
    fn western_and_arabic_text_are_not_read_as_thai() {
        for western in ["Crème brûlée, à côté, été", "Größe, Übermaß, Fußgänger", "AÇÃO, informação, situação, Pão", "café", "Ærø, Ål, Søren"]
        {
            let bytes: Vec<u8> = western.chars().map(|c| u8::try_from(u32::from(c)).unwrap()).collect();
            assert!(!reads_as_thai(&bytes), "{western}");
            assert_eq!(decode_text(&bytes), western);
        }
        let arabic = [0xC7, 0xE1, 0xC7, 0xD3, 0xE3, b',', 0xC7, 0xE1, 0xDE, 0xED, 0xE3, 0xC9, b'\n', 0xE3, 0xD1, 0xCD, 0xC8, 0xC7];
        assert!(!reads_as_thai(&arabic));
    }

    #[test]
    fn a_chosen_encoding_wins() {
        let bytes = cp874("น้ำ");
        assert_eq!(decode_text_with(&bytes, TextEncoding::Windows1252).0, "¹éÓ");
        assert_eq!(decode_text_with(&[0xE9], TextEncoding::Windows874).0, "้");
        assert_eq!(decode_text_with("é".as_bytes(), TextEncoding::Utf8), ("é".to_string(), None));
        assert_eq!(decode_text_with(&[0xDB, 0xFF], TextEncoding::Windows874).0, "\u{FFFD}\u{FFFD}");
        assert_eq!(TextEncoding::parse("TIS-620"), Some(TextEncoding::Windows874));
        assert_eq!(TextEncoding::parse(TextEncoding::Windows1252.id()), Some(TextEncoding::Windows1252));
        assert_eq!(TextEncoding::parse("ebcdic"), None);
    }

    #[test]
    fn a_thai_csv_opens_with_thai_cells() {
        let bytes = cp874("ชื่อ,ราคา\nน้ำยาถูพื้น,45\n");
        let (wb, report) = crate::read_csv_with_report(&bytes, &crate::CsvOptions { delimiter: 0, ..Default::default() }).unwrap();
        assert_eq!(report.encoding, Some(TextEncoding::Windows874));
        let sh = wb.sheet(0).unwrap();
        assert_eq!(sh.value(gridcraft_core::CellRef::new(1, 0)).display(), "น้ำยาถูพื้น");
        assert_eq!(sh.value(gridcraft_core::CellRef::new(1, 1)), gridcraft_core::Value::Number(45.0));
    }
}
