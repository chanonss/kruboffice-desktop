//! Thai (and English) OCR with the OpenThai2.1-OCR-Text models from iApp Technology (v2.2.1,
//! Apache-2.0): a DB text-line detector and a CTC line recognizer, both run with rten.
//!
//! Spike status: this ports the reference runtime's page pipeline (`runtime/line_engine.py`) to
//! Rust: detection, line splitting at wide gaps, recognition with the second recognizer for
//! loopless fonts, floating-mark attachment, the line filter, the old-style ๙ judge, deskew,
//! page orientation and the column-aware reading order. Not ported yet: word boxes, the optional
//! dewarping, the detector rescan for tiny UI text, paragraph joins.

mod det;
pub mod img;
mod norm;
mod order;
mod rec;
mod recognizer;
mod words;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use img::{Img, Quad, apply3, crop_line, invert3, mul3, rot90_matrix};
use order::{box_h, box_w, line_height, page_skew, reading_order};
use rec::Reading;

pub use norm::canonical;
pub use recognizer::{ThaiModels, ThaiRecognizer};
pub use words::WordBox;

/// The languages the Thai engine reads (see [`recognizer::LANGUAGES`]).
pub fn recognizer_languages() -> &'static [(&'static str, &'static str)] {
    recognizer::LANGUAGES
}

/// The model files and their SHA-256s at revision v2.2.1
/// (7205dd766e09836e55db4e8de0e975d5e3d7f80b of iapp/OpenThai2.2-OCR-Text-20261127).
pub const FILES: [(&str, &str); 5] = [
    ("det.onnx", "193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8"),
    ("rec.onnx", "82ec89533346faadcb30df96703dad2dd7521de65709e60d83fd9745b8968124"),
    ("rec2.onnx", "6ec0f96f5ade665fc7eb33a9800ed055bc220870cbf963cf97c4750e64cd27ce"),
    ("judge9.onnx", "8e421711f75ecdfa974677f0b76e0771af6cd64170bde0b299c7fe02343e242a"),
    ("rec_dict.txt", "259ef2636cec0eeae225ae9fd9a63fa9305285650c22d7ec34fe8a82b24c2f1a"),
];

#[derive(Debug, thiserror::Error)]
pub enum ThaiError {
    #[error("cannot read {0}: {1}")]
    Read(String, String),
    #[error("{0} is not the expected model file (SHA-256 differs)")]
    Checksum(String),
    #[error("cannot load {0}: {1}")]
    Load(String, String),
    #[error("model run failed: {0}")]
    Run(String),
}

/// The settings the shipped `det.yml` and `config.json` give the reference runtime.
#[derive(Clone, Debug)]
pub struct Cfg {
    pub det_limit: f32,
    pub det_thresh: f32,
    pub det_box_thresh: f32,
    pub det_unclip: f32,
    pub det_min_size: f32,
    pub split_gap: f32,
    pub drop_below: f32,
    pub junk_below: f32,
    pub junk_invalid: f32,
    pub min_chars: usize,
    pub min_chars_digits: usize,
    pub min_chars_digits_height: f32,
    pub nine_threshold: f32,
    pub deskew_above: f32,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg {
            det_limit: 1280.0,
            det_thresh: 0.2,
            det_box_thresh: 0.4,
            det_unclip: 1.4,
            det_min_size: 3.0,
            split_gap: 1.2,
            drop_below: 0.8,
            junk_below: 0.9,
            junk_invalid: 0.05,
            min_chars: 2,
            min_chars_digits: 1,
            min_chars_digits_height: 0.62,
            nine_threshold: 0.95,
            deskew_above: 2.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub confidence: f32,
    pub row: usize,
    /// Corners in the input image's pixels: top-left, top-right, bottom-right, bottom-left.
    pub quad: Quad,
    /// The line's words, their quads in the input image's pixels.
    pub words: Vec<WordBox>,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub text: String,
    pub lines: Vec<Line>,
    /// Quarter turns applied to read the page (0, 90, 180, 270).
    pub rotation: u32,
    pub text_angle: f32,
    pub det_ms: f64,
    pub rec_ms: f64,
}

pub struct ThaiOcr {
    det: rten::Model,
    rec: rten::Model,
    rec2: rten::Model,
    judge9: rten::Model,
    classes: Vec<Option<char>>,
    pub cfg: Cfg,
}

/// A clock for the timings (wasm has none: they read 0 there).
#[cfg(not(target_arch = "wasm32"))]
fn now() -> Option<std::time::Instant> {
    Some(std::time::Instant::now())
}

#[cfg(target_arch = "wasm32")]
fn now() -> Option<std::time::Instant> {
    None
}

fn ms_between(a: Option<std::time::Instant>, b: Option<std::time::Instant>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) => (b - a).as_secs_f64() * 1000.0,
        _ => 0.0,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// What one pass over the page's boxes produced.
struct PageState {
    rows: Vec<Vec<usize>>,
    angle: f32,
    boxes: Vec<Quad>,
    rec: Vec<Reading>,
}

impl ThaiOcr {
    /// Load the five files from `dir`, each checked against its SHA-256.
    pub fn from_dir(dir: &Path) -> Result<ThaiOcr, ThaiError> {
        let mut bytes = BTreeMap::new();
        for (name, _) in FILES {
            let p = dir.join(name);
            let b = std::fs::read(&p).map_err(|e| ThaiError::Read(p.display().to_string(), e.to_string()))?;
            bytes.insert(name, b);
        }
        Self::from_bytes(bytes)
    }

    /// Load from the five files' bytes, keyed by file name (the web build fetches them). Each is
    /// checked against its SHA-256 before rten sees it.
    pub fn from_bytes(mut bytes: BTreeMap<&str, Vec<u8>>) -> Result<ThaiOcr, ThaiError> {
        for (name, sum) in FILES {
            if bytes.get(name).is_none_or(|b| sha256_hex(b) != sum) {
                return Err(ThaiError::Checksum(name.into()));
            }
        }
        let mut take = |name: &str| -> Result<rten::Model, ThaiError> {
            let b = bytes.remove(name).unwrap_or_default();
            rten::Model::load(b).map_err(|e| ThaiError::Load(name.into(), e.to_string()))
        };
        let (det, rec, rec2, judge9) = (take("det.onnx")?, take("rec.onnx")?, take("rec2.onnx")?, take("judge9.onnx")?);
        let dict = String::from_utf8_lossy(bytes.get("rec_dict.txt").map(Vec::as_slice).unwrap_or_default()).into_owned();
        Ok(ThaiOcr { det, rec, rec2, judge9, classes: rec::classes(&dict), cfg: Cfg::default() })
    }

    fn detect(&self, img: &Img) -> Result<Vec<Quad>, ThaiError> {
        det::detect(&self.det, img, &self.cfg)
    }

    fn recognize(&self, crops: &[Img]) -> Result<Vec<Reading>, ThaiError> {
        rec::recognize(&self.rec, &self.classes, crops)
    }

    /// Recognise every box: tall boxes are also read turned both ways, and lines with Latin
    /// letters inside Thai words are read again with the second recognizer.
    fn read_boxes(&self, img: &Img, boxes: &[Quad]) -> Result<Vec<Reading>, ThaiError> {
        let raw: Vec<Img> = boxes.iter().map(|b| crop_line(img, b)).collect();
        let tall: Vec<usize> = (0..raw.len()).filter(|&n| raw[n].h as f32 >= 1.5 * raw[n].w as f32).collect();
        let mut all = raw.clone();
        for k in [1, -1] {
            all.extend(tall.iter().map(|&n| raw[n].rot90(k)));
        }
        let res = self.recognize(&all)?;
        let mut out: Vec<Reading> = res[..raw.len()].to_vec();
        for (j, &n) in tall.iter().enumerate() {
            for alt in [&res[raw.len() + j], &res[raw.len() + tall.len() + j]] {
                if alt.conf > out[n].conf {
                    out[n] = Reading { text: alt.text.clone(), conf: alt.conf, chars: None };
                }
            }
        }
        let sus: Vec<usize> = (0..out.len()).filter(|&n| out[n].chars.is_some() && norm::mixed(&out[n].text) >= 1).collect();
        if !sus.is_empty() {
            let crops: Vec<Img> = sus.iter().map(|&n| raw[n].clone()).collect();
            for (n, alt) in sus.into_iter().zip(rec::recognize(&self.rec2, &self.classes, &crops)?) {
                if norm::mixed(&alt.text) < norm::mixed(&out[n].text) {
                    out[n] = alt;
                }
            }
        }
        Ok(out)
    }

    /// Why the line filter drops a (canonical, script-fixed) reading.
    fn dropped(&self, text: &str, conf: f32, hratio: Option<f32>) -> bool {
        let c = &self.cfg;
        if text.is_empty() || conf < c.drop_below {
            return true;
        }
        let bare: Vec<char> = text.chars().filter(|&ch| ch != ' ').collect();
        let digits_or_latin = !bare.is_empty() && bare.iter().all(|&ch| norm::is_digit(ch) || ch.is_ascii_alphabetic());
        let short = if digits_or_latin && hratio.is_some_and(|h| h >= c.min_chars_digits_height) { c.min_chars_digits } else { c.min_chars };
        bare.len() < short || (conf < c.junk_below && norm::invalid_share(text) > c.junk_invalid)
    }

    fn clean(text: &str) -> String {
        norm::decimal_comma(&norm::fix_scripts(&canonical(text)))
    }

    /// Recognition, then reading order. Each detected line is first cut at wide blank stretches;
    /// the pieces replace it only if every piece survives the confidence filter and together they
    /// hold at least 90 % of the whole line's characters.
    fn page(&self, img: &Img, boxes: &[Quad]) -> Result<PageState, ThaiError> {
        let groups: Vec<Vec<Quad>> = boxes.iter().map(|b| split_one(img, b, self.cfg.split_gap)).collect();
        let changed: Vec<bool> = boxes.iter().zip(&groups).map(|(b, g)| g.len() > 1 || g[0] != *b).collect();
        let mut todo: Vec<Quad> = groups.iter().flatten().copied().collect();
        let n_pieces = todo.len();
        todo.extend(boxes.iter().zip(&changed).filter(|(_, c)| **c).map(|(b, _)| *b));
        let res = self.read_boxes(img, &todo)?;
        let (mut fin, mut out, mut k, mut e) = (Vec::new(), Vec::new(), 0, n_pieces);
        let count = |r: &Reading| r.text.chars().filter(|&c| c != ' ').count();
        for ((b, g), ch) in boxes.iter().zip(&groups).zip(&changed) {
            let r = &res[k..k + g.len()];
            k += g.len();
            if *ch {
                let alt = &res[e];
                e += 1;
                let pieces: usize = r.iter().map(count).sum();
                let low = r.iter().map(|x| x.conf).fold(f32::MAX, f32::min);
                if low < self.cfg.drop_below || (pieces as f32) < 0.9 * count(alt) as f32 {
                    fin.push(*b);
                    out.push(alt.clone());
                    continue;
                }
            }
            fin.extend(g.iter().copied());
            out.extend(r.iter().cloned());
        }
        let angle = page_skew(&fin);
        let texts: Vec<String> = out.iter().map(|r| r.text.clone()).collect();
        let rows = reading_order(&fin, angle, &texts);
        Ok(PageState { rows, angle, boxes: fin, rec: out })
    }

    /// np.rot90 k that turns a sideways page upright (0 if it is not sideways).
    fn sideways(&self, img: &Img, boxes: &[Quad]) -> Result<i32, ThaiError> {
        let votes: Vec<i32> = boxes.iter().map(|b| vertical(b, 2.0)).collect();
        let mut vert: Vec<Quad> = boxes.iter().zip(&votes).filter(|(_, v)| **v == 1).map(|(b, _)| *b).collect();
        if vert.len() < 3 || vert.len() <= votes.iter().filter(|&&v| v == -1).count() {
            return Ok(0);
        }
        vert.sort_by(|a, b| box_h(b).total_cmp(&box_h(a)));
        let raw: Vec<Img> = vert.iter().take(8).map(|b| crop_line(img, b)).collect();
        let mut turned: Vec<Img> = raw.iter().map(|c| c.rot90(1)).collect();
        turned.extend(raw.iter().map(|c| c.rot90(-1)));
        let res = self.recognize(&turned)?;
        let ccw: f32 = res[..raw.len()].iter().map(|r| r.conf).sum();
        let cw: f32 = res[raw.len()..].iter().map(|r| r.conf).sum();
        Ok(if ccw > cw { 1 } else { -1 })
    }

    /// Only for a page that reads badly: do its longest lines read better turned 180°?
    fn upside_down(&self, img: &Img, p: &PageState) -> Result<bool, ThaiError> {
        let mut confs: Vec<f32> = p.rec.iter().filter(|r| r.text.chars().count() >= 2).map(|r| r.conf).collect();
        if confs.len() < 3 {
            return Ok(false);
        }
        confs.sort_by(f32::total_cmp);
        let n = confs.len();
        let med = if n % 2 == 1 { confs[n / 2] } else { (confs[n / 2 - 1] + confs[n / 2]) / 2.0 };
        if med >= 0.8 {
            return Ok(false);
        }
        let mut idx: Vec<usize> = (0..p.rec.len()).filter(|&i| vertical(&p.boxes[i], 2.0) == -1).collect();
        idx.sort_by(|&a, &b| box_w(&p.boxes[b]).total_cmp(&box_w(&p.boxes[a])));
        idx.truncate(8);
        if idx.len() < 3 {
            return Ok(false);
        }
        let up = idx.iter().map(|&i| p.rec[i].conf).sum::<f32>() / idx.len() as f32;
        let flipped = self.recognize(&idx.iter().map(|&i| crop_line(img, &p.boxes[i]).rot90(2)).collect::<Vec<_>>())?;
        Ok(flipped.iter().map(|r| r.conf).sum::<f32>() / flipped.len() as f32 > up + 0.15)
    }

    /// Detection and the first reading of every box, without any page logic (for comparing
    /// against the reference runtime).
    pub fn raw_lines(&self, img: &Img) -> Result<Vec<(Quad, String, f32)>, ThaiError> {
        let boxes = self.detect(img)?;
        let reads = self.read_boxes(img, &boxes)?;
        Ok(boxes.into_iter().zip(reads).map(|(b, r)| (b, r.text, r.conf)).collect())
    }

    /// Read one page image.
    pub fn read(&self, image: &Img) -> Result<Page, ThaiError> {
        let mut img = image.clone();
        let t0 = now();
        let mut boxes = self.detect(&img)?;
        if boxes.is_empty() && img.h <= 200 && img.w as f32 >= 1.5 * img.h as f32 {
            let (w, h) = ((img.w - 1) as f32, (img.h - 1) as f32);
            boxes = vec![[[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]];
        }
        let mut tf = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut rotation = 0;
        let k = self.sideways(&img, &boxes)?;
        if k != 0 {
            tf = mul3(&rot90_matrix(k, img.w, img.h), &tf);
            img = img.rot90(k);
            boxes = self.detect(&img)?;
            rotation = if k == -1 { 90 } else { 270 };
        }
        let skew = page_skew(&boxes);
        let straightened = skew.abs() >= self.cfg.deskew_above;
        if straightened {
            let (turned, m) = img.deskew(f64::from(skew));
            img = turned;
            tf = mul3(&m, &tf);
            boxes = self.detect(&img)?;
        }
        let t1 = now();
        let mut p = self.page(&img, &boxes)?;
        if rotation == 0 && self.upside_down(&img, &p)? {
            tf = mul3(&rot90_matrix(2, img.w, img.h), &tf);
            img = img.rot90(2);
            boxes = self.detect(&img)?;
            rotation = 180;
            p = self.page(&img, &boxes)?;
        }
        let mut frag = fragments(&p.boxes, &p.rec);
        frag.extend(self.attach_marks(&img, &mut p, &frag)?);
        let nine = self.nine_pass(&img, &p, &frag)?;
        let back = invert3(&tf).unwrap_or(tf);
        let mut page = self.assemble(&p, &frag, &nine, &back);
        page.rotation = rotation;
        page.text_angle = p.angle + if straightened { skew } else { 0.0 };
        page.det_ms = ms_between(t0, t1);
        page.rec_ms = ms_between(t1, now());
        Ok(page)
    }

    fn assemble(&self, p: &PageState, frag: &BTreeSet<usize>, nine: &BTreeMap<usize, Vec<rec::Ch>>, back: &[[f64; 3]; 3]) -> Page {
        let hmed = line_height(&p.boxes);
        let mut page = Page::default();
        let mut rows = Vec::new();
        for (ri, r) in p.rows.iter().enumerate() {
            let mut parts = Vec::new();
            for &i in r {
                if frag.contains(&i) {
                    continue;
                }
                let mut text = Self::clean(&p.rec[i].text);
                if self.dropped(&text, p.rec[i].conf, Some(box_h(&p.boxes[i]) / hmed)) {
                    continue;
                }
                let mut chars = p.rec[i].chars.clone();
                if let Some(new_chars) = nine.get(&i) {
                    let new = Self::clean(&new_chars.iter().map(|c| c.c).collect::<String>());
                    if only_nines(&text, &new) {
                        text = new;
                        chars = Some(new_chars.clone());
                    }
                }
                parts.push(text.clone());
                let words = words::words(chars.as_deref(), &p.boxes[i], &text)
                    .into_iter()
                    .map(|w| WordBox { quad: apply3(back, &w.quad), text: w.text })
                    .collect();
                page.lines.push(Line { text, confidence: p.rec[i].conf, row: ri, quad: apply3(back, &p.boxes[i]), words });
            }
            if !parts.is_empty() {
                rows.push(parts.join(" "));
            }
        }
        page.text = rows.join("\n");
        page
    }

    /// Lines holding a ๕ that the judge takes for ๙: index -> raw text with those changed.
    fn nine_pass(&self, img: &Img, p: &PageState, frag: &BTreeSet<usize>) -> Result<BTreeMap<usize, Vec<rec::Ch>>, ThaiError> {
        let (mut at, mut wins) = (Vec::new(), Vec::new());
        for (i, r) in p.rec.iter().enumerate() {
            let Some(chars) = &r.chars else { continue };
            if frag.contains(&i) || !r.text.contains('๕') || chars.iter().map(|c| c.c).collect::<String>() != r.text {
                continue;
            }
            let line = crop_line(img, &p.boxes[i]);
            if line.h as f32 >= 1.5 * line.w as f32 {
                continue;
            }
            for (k, c) in chars.iter().enumerate() {
                if c.c == '๕' {
                    at.push((i, k));
                    wins.push(rec::nine_window(&line, c.x0, c.x1));
                }
            }
        }
        let mut out: BTreeMap<usize, Vec<rec::Ch>> = BTreeMap::new();
        if wins.is_empty() {
            return Ok(BTreeMap::new());
        }
        for ((i, k), prob) in at.into_iter().zip(rec::judge_nines(&self.judge9, &wins)?) {
            if prob >= self.cfg.nine_threshold {
                let chars = out.entry(i).or_insert_with(|| p.rec[i].chars.clone().unwrap_or_default());
                if let Some(c) = chars.get_mut(k) {
                    c.c = '๙';
                }
            }
        }
        Ok(out)
    }
}

/// +1 for a box at least `ratio` times taller than wide, -1 for one that much wider, else 0.
fn vertical(b: &Quad, ratio: f32) -> i32 {
    let (w, h) = (box_w(b), box_h(b));
    if h >= ratio * w.max(1.0) {
        1
    } else if w >= ratio * h.max(1.0) {
        -1
    } else {
        0
    }
}

fn only_nines(old: &str, new: &str) -> bool {
    old.chars().count() == new.chars().count() && old.chars().zip(new.chars()).all(|(x, y)| x == y || (x == '๕' && y == '๙'))
}

/// Boxes that are pieces of a neighbouring line (a stacked mark or a tail detected on its own):
/// at most 3 characters, under 35 % of the line height, touching a full-height line.
fn fragments(boxes: &[Quad], rec: &[Reading]) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    if boxes.len() < 3 {
        return out;
    }
    let hs: Vec<f32> = boxes.iter().map(box_h).collect();
    let hmed = line_height(boxes);
    let ext = |b: &Quad| {
        let xs = b.map(|p| p[0]);
        let ys = b.map(|p| p[1]);
        let mn = |v: [f32; 4]| v.iter().copied().fold(f32::MAX, f32::min);
        let mx = |v: [f32; 4]| v.iter().copied().fold(f32::MIN, f32::max);
        (mn(xs), mx(xs), mn(ys), mx(ys))
    };
    for (i, b) in boxes.iter().enumerate() {
        if hs[i] >= 0.35 * hmed || rec[i].text.chars().filter(|&c| c != ' ').count() > 3 {
            continue;
        }
        let (x0, x1, y0, y1) = ext(b);
        let touches = boxes.iter().enumerate().any(|(j, c)| {
            let (cx0, cx1, cy0, cy1) = ext(c);
            j != i && hs[j] >= 0.6 * hmed && cx0 <= x1 && x0 <= cx1 && (y0 - cy1).abs().min((cy0 - y1).abs()) <= 0.5 * hmed
        });
        if touches {
            out.insert(i);
        }
    }
    out
}

/// One line box cut at blank stretches at least `ratio` × its height, and trimmed of such a
/// stretch at either end.
fn split_one(img: &Img, b: &Quad, ratio: f32) -> Vec<Quad> {
    let c = crop_line(img, b);
    let (w, h) = (c.w, c.h);
    if w < 4 * h || h < 4 {
        return vec![*b];
    }
    let flat = img::flatten(&c.gray());
    let ink: Vec<bool> = (0..w).map(|x| (0..h).any(|y| flat.at(x, y, 0) < 128)).collect();
    let limit = ratio * h as f32;
    let mut segs = Vec::new();
    let (mut start, mut blank) = (None, 0usize);
    for (x, &on) in ink.iter().enumerate() {
        if on {
            match start {
                None => start = Some(x),
                Some(s) if blank as f32 >= limit => {
                    segs.push((s, x - blank));
                    start = Some(x);
                }
                _ => {}
            }
            blank = 0;
        } else if start.is_some() {
            blank += 1;
        }
    }
    if let Some(s) = start {
        segs.push((s, w - blank));
    }
    if segs.is_empty() || (segs.len() == 1 && (segs[0].0 as f32) < limit && ((w - segs[0].1) as f32) < limit) {
        return vec![*b];
    }
    let top = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
    let bot = [b[2][0] - b[3][0], b[2][1] - b[3][1]];
    let pad = 0.15 * h as f32;
    let at = |o: [f32; 2], d: [f32; 2], t: f32| [o[0] + t * d[0], o[1] + t * d[1]];
    segs.iter()
        .map(|&(x0, x1)| {
            let t0 = ((x0 as f32 - pad) / w as f32).max(0.0);
            let t1 = ((x1 as f32 + pad) / w as f32).min(1.0);
            [at(b[0], top, t0), at(b[0], top, t1), at(b[3], bot, t1), at(b[3], bot, t0)]
        })
        .collect()
}

mod marks;
