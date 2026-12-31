//! Floating Thai marks (old letterpress books, some display fonts): tone marks and upper vowels
//! the detector boxed apart from their line are put back into it, and the line is read again.
//! Only boxes the line filter drops anyway are candidates, and a re-read is kept only if it
//! changes no digit and, unless the page floats its marks, no letter either.

use std::collections::{BTreeMap, BTreeSet};

use super::img::{Img, Quad};
use super::order::{box_h, line_height};
use super::{PageState, ThaiError, ThaiOcr, norm};

const MAX_GAP: f32 = 0.35;
const MAX_EXT: f32 = 0.9;
const MAX_HEIGHT: f32 = 0.9;
const PAGE_SHARE: f32 = 0.25;
const PAGE_MIN: usize = 3;
/// Gentle upward headroom tried on Thai lines whose top tone marks may sit right at the crop edge.
const TOP_HEADROOM: f64 = 0.14;

fn thai_mark_count(text: &str) -> usize {
    text.chars().filter(|&c| matches!(c, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')).count()
}

fn has_thai(text: &str) -> bool {
    text.chars().any(|c| ('\u{0E01}'..='\u{0E4E}').contains(&c))
}

/// A kept full-height line's frame: origin, unit vectors along and across, width, height.
#[derive(Clone, Copy)]
struct Frame {
    o: [f64; 2],
    u: [f64; 2],
    v: [f64; 2],
    w: f64,
    h: f64,
}

impl Frame {
    /// Box `q` in this frame: (s0, s1, t0, t1), along and across.
    fn proj(&self, q: &Quad) -> (f64, f64, f64, f64) {
        let (mut s0, mut s1, mut t0, mut t1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in q {
            let d = [f64::from(p[0]) - self.o[0], f64::from(p[1]) - self.o[1]];
            let s = d[0] * self.u[0] + d[1] * self.u[1];
            let t = d[0] * self.v[0] + d[1] * self.v[1];
            s0 = s0.min(s);
            s1 = s1.max(s);
            t0 = t0.min(t);
            t1 = t1.max(t);
        }
        (s0, s1, t0, t1)
    }
}

fn frames(boxes: &[Quad], junk: &[bool], hmed: f32) -> BTreeMap<usize, Frame> {
    let mut out = BTreeMap::new();
    for (a, b) in boxes.iter().enumerate() {
        if junk[a] {
            continue;
        }
        let p = b.map(|p| [f64::from(p[0]), f64::from(p[1])]);
        let along = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
        let across = [p[3][0] - p[0][0], p[3][1] - p[0][1]];
        let (wa, ha) = (along[0].hypot(along[1]), across[0].hypot(across[1]));
        if wa >= 1.0 && ha >= 0.5 * f64::from(hmed) {
            out.insert(a, Frame { o: p[0], u: [along[0] / wa, along[1] / wa], v: [across[0] / ha, across[1] / ha], w: wa, h: ha });
        }
    }
    out
}

/// Each candidate mark box's nearest line, and how far marks reach above/below each line.
fn owners(boxes: &[Quad], junk: &[bool], frame: &BTreeMap<usize, Frame>) -> (BTreeMap<usize, usize>, BTreeMap<usize, [f64; 2]>) {
    let mut reach: BTreeMap<usize, [f64; 2]> = frame.keys().map(|&a| (a, [0.0, 0.0])).collect();
    let mut owner = BTreeMap::new();
    for (j, q) in boxes.iter().enumerate() {
        if !junk[j] {
            continue;
        }
        let mut best: Option<((f64, usize), usize, usize, f64)> = None;
        for (&a, f) in frame {
            let (s0, s1, t0, t1) = f.proj(q);
            if t1 - t0 > f64::from(MAX_HEIGHT) * f.h || s1.min(f.w) - s0.max(0.0) < 0.5 * (s1 - s0) {
                continue;
            }
            let (gap, side, ext) = if t1 <= 0.5 * f.h {
                ((-t1).max(0.0), 0, -t0)
            } else if t0 >= 0.5 * f.h {
                ((t0 - f.h).max(0.0), 1, t1 - f.h)
            } else {
                continue;
            };
            if gap > f64::from(MAX_GAP) * f.h || ext > f64::from(MAX_EXT) * f.h {
                continue;
            }
            if best.is_none_or(|b| (gap, side) < b.0) {
                best = Some(((gap, side), a, side, ext));
            }
        }
        if let Some((_, a, side, ext)) = best {
            owner.insert(j, a);
            if let Some(r) = reach.get_mut(&a) {
                r[side] = r[side].max(ext);
            }
        }
    }
    (owner, reach)
}

/// When enough lines had marks attached, the typeface floats its marks: every other line grows
/// by the median reach too, short of its neighbour's core. Returns whether the page floats.
fn spread(frame: &BTreeMap<usize, Frame>, boxes: &[Quad], reach: &mut BTreeMap<usize, [f64; 2]>) -> bool {
    let mut floating = false;
    for side in 0..2 {
        let mut lifted: Vec<f64> = frame.iter().filter(|(a, _)| reach[a][side] > 0.0).map(|(a, f)| reach[a][side] / f.h).collect();
        if (lifted.len() as f32) < (PAGE_MIN as f32).max(PAGE_SHARE * frame.len() as f32) {
            continue;
        }
        floating = true;
        lifted.sort_by(f64::total_cmp);
        let n = lifted.len();
        let typ = if n % 2 == 1 { lifted[n / 2] } else { (lifted[n / 2 - 1] + lifted[n / 2]) / 2.0 };
        for (&a, f) in frame {
            if reach[&a][side] > 0.0 {
                continue;
            }
            let mut room = typ * f.h;
            for &b in frame.keys() {
                if b == a {
                    continue;
                }
                let (s0, s1, t0, t1) = f.proj(&boxes[b]);
                if s1.min(f.w) - s0.max(0.0) <= 0.0 {
                    continue;
                }
                if side == 0 && t1 <= 0.5 * f.h {
                    room = room.min((-t1 * 0.9).max(0.0));
                } else if side == 1 && t0 >= 0.5 * f.h {
                    room = room.min(((t0 - f.h) * 0.9).max(0.0));
                }
            }
            if let Some(r) = reach.get_mut(&a) {
                r[side] = room;
            }
        }
    }
    floating
}

impl ThaiOcr {
    /// Returns the absorbed mark boxes of lines read again (skipped like fragments).
    pub(super) fn attach_marks(&self, img: &Img, p: &mut PageState, frag: &BTreeSet<usize>) -> Result<BTreeSet<usize>, ThaiError> {
        let n = p.boxes.len();
        let hmed = line_height(&p.boxes);
        let junk: Vec<bool> =
            (0..n).map(|i| frag.contains(&i) || self.dropped(&Self::clean(&p.rec[i].text), p.rec[i].conf, Some(box_h(&p.boxes[i]) / hmed))).collect();
        if junk.iter().all(|&j| j) {
            return Ok(BTreeSet::new());
        }
        let kept: Vec<Quad> = (0..n).filter(|&i| !junk[i]).map(|i| p.boxes[i]).collect();
        let frame = frames(&p.boxes, &junk, line_height(&kept));
        if frame.is_empty() {
            return Ok(BTreeSet::new());
        }
        let (owner, mut reach) = owners(&p.boxes, &junk, &frame);
        let had_owner: BTreeSet<usize> = owner.values().copied().collect();
        let floating = if owner.is_empty() { false } else { spread(&frame, &p.boxes, &mut reach) };
        // Also try a gentle upward headroom on Thai lines without separate mark boxes, in case
        // stacked tone marks (่ ้ ๊ ๋) were clipped at the top edge of the detector's tight box.
        for (&a, f) in &frame {
            if reach.get(&a).is_some_and(|r| r[0] > 0.0) || !has_thai(&p.rec[a].text) {
                continue;
            }
            let mut room = TOP_HEADROOM * f.h;
            for &b in frame.keys() {
                if b == a {
                    continue;
                }
                let (s0, s1, _t0, t1) = f.proj(&p.boxes[b]);
                if s1.min(f.w) - s0.max(0.0) <= 0.0 {
                    continue;
                }
                if t1 <= 0.5 * f.h {
                    room = room.min((-t1 * 0.85).max(0.0));
                }
            }
            if room > 0.5
                && let Some(r) = reach.get_mut(&a)
            {
                r[0] = room;
            }
        }
        let (mut grown, mut new_boxes) = (Vec::new(), Vec::new());
        let (wmax, hmax) = ((img.w - 1) as f64, (img.h - 1) as f64);
        for (&a, f) in &frame {
            let [up, down] = reach[&a];
            if up <= 0.0 && down <= 0.0 {
                continue;
            }
            let mut b = p.boxes[a].map(|q| [f64::from(q[0]), f64::from(q[1])]);
            for (k, pt) in b.iter_mut().enumerate() {
                let d = if k < 2 { -up.max(0.0) } else { down.max(0.0) };
                pt[0] = (pt[0] + f.v[0] * d).clamp(0.0, wmax);
                pt[1] = (pt[1] + f.v[1] * d).clamp(0.0, hmax);
            }
            grown.push(a);
            new_boxes.push(b.map(|q| [q[0] as f32, q[1] as f32]));
        }
        let mut done = BTreeSet::new();
        let reads = if new_boxes.is_empty() { Vec::new() } else { self.read_boxes(img, &new_boxes)? };
        for ((a, b), r) in grown.into_iter().zip(new_boxes).zip(reads) {
            let new = Self::clean(&r.text);
            if self.dropped(&new, r.conf, None) {
                continue;
            }
            let old = Self::clean(&p.rec[a].text);
            let changed = if floating { norm::digits(&new) != norm::digits(&old) } else { norm::base(&new) != norm::base(&old) };
            if changed {
                continue;
            }
            // For headroom-only retries (no separate mark box), accept only when it actually
            // recovers at least one Thai mark without hurting confidence.
            if !had_owner.contains(&a) && !floating && thai_mark_count(&new) <= thai_mark_count(&old) {
                continue;
            }
            p.boxes[a] = b;
            p.rec[a] = r;
            done.insert(a);
        }
        Ok(owner.into_iter().filter(|(_, a)| done.contains(a)).map(|(j, _)| j).collect())
    }
}
