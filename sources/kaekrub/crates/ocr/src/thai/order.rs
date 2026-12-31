//! Reading order: rows top to bottom, each left to right, in deskewed coordinates, with prose
//! columns read one after the other and tables and lists kept in row order (a recursive XY cut
//! whose vertical cuts need prose on both sides). Ported from the OpenThai runtime's
//! `reading_order` and its helpers.

use super::img::{Quad, dist};
use super::norm::{enumerator, is_digit, start_rep};

/// (x0, x1, y0, y1) of each box.
type Ext = [f32; 4];

fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

fn mean(v: &[f32]) -> f32 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
}

pub fn box_h(b: &Quad) -> f32 {
    dist(b[0], b[3])
}

pub fn box_w(b: &Quad) -> f32 {
    dist(b[0], b[1])
}

/// Typical text-line height: the median over boxes at least twice as wide as tall (all boxes
/// when fewer than 3 are).
pub fn line_height(boxes: &[Quad]) -> f32 {
    if boxes.is_empty() {
        return 1.0;
    }
    let hs: Vec<f32> = boxes.iter().map(|b| box_h(b).max(1.0)).collect();
    let lines: Vec<f32> = boxes.iter().zip(&hs).filter(|(b, h)| box_w(b) >= 2.0 * **h).map(|(_, h)| *h).collect();
    if lines.len() >= 3 { median(lines) } else { median(hs) }
}

/// Median text-line angle in degrees, from boxes at least 3× wider than tall.
pub fn page_skew(boxes: &[Quad]) -> f32 {
    let angles: Vec<f32> = boxes
        .iter()
        .filter_map(|b| {
            let (dx, dy) = (b[1][0] - b[0][0], b[1][1] - b[0][1]);
            (dx.hypot(dy) >= 3.0 * box_h(b).max(1.0)).then(|| dy.atan2(dx).to_degrees())
        })
        .collect();
    median(angles)
}

struct Ctx<'a> {
    ext: Vec<Ext>,
    hmed: f32,
    texts: &'a [String],
}

fn gaps(mut iv: Vec<(f32, f32)>, min_gap: f32) -> Vec<(f32, f32)> {
    if iv.is_empty() {
        return Vec::new();
    }
    iv.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut out = Vec::new();
    let mut reach = iv[0].1;
    for &(lo, hi) in &iv[1..] {
        if lo - reach >= min_gap {
            out.push((reach, lo));
        }
        reach = reach.max(hi);
    }
    out
}

impl Ctx<'_> {
    fn cy(&self, i: usize) -> f32 {
        (self.ext[i][2] + self.ext[i][3]) / 2.0
    }

    fn prose(&self, col: &[usize]) -> bool {
        if col.len() < 12 {
            return false;
        }
        let widths: Vec<f32> = col.iter().map(|&i| self.ext[i][1] - self.ext[i][0]).collect();
        let span = col.iter().map(|&i| self.ext[i][1]).fold(f32::MIN, f32::max) - col.iter().map(|&i| self.ext[i][0]).fold(f32::MAX, f32::min);
        let full = widths.iter().filter(|&&w| w >= 0.75 * span).count() as f32 / widths.len() as f32;
        if median(widths) < 7.0 * self.hmed || full < 0.35 {
            return false;
        }
        let chars: Vec<char> = col.iter().flat_map(|&i| self.texts[i].chars()).filter(|c| !c.is_whitespace()).collect();
        if !chars.is_empty() && chars.iter().filter(|&&c| is_digit(c)).count() as f32 > 0.3 * chars.len() as f32 {
            return false;
        }
        let distinct: std::collections::HashSet<&str> = col.iter().map(|&i| self.texts[i].trim()).collect();
        (distinct.len() as f32) >= 0.8 * col.len() as f32
    }

    fn numbered_across(&self, l: &[usize], r: &[usize]) -> bool {
        let mut pairs = 0;
        for &i in l {
            let Some(a) = enumerator(&self.texts[i]) else { continue };
            if r.iter().any(|&j| enumerator(&self.texts[j]) == Some(a + 1) && (self.cy(j) - self.cy(i)).abs() <= 0.5 * self.hmed) {
                pairs += 1;
            }
        }
        pairs as f32 >= 0.5 * l.len().min(r.len()) as f32
    }

    /// The list guard with the shipped rules (list_rep 0.6, the other two off).
    fn list_pair(&self, l: &[usize], r: &[usize]) -> bool {
        if l.is_empty() || r.is_empty() {
            return false;
        }
        let rep = |col: &[usize]| start_rep(&col.iter().map(|&i| self.texts[i].as_str()).collect::<Vec<_>>());
        (rep(l) + rep(r)) / 2.0 >= 0.6
    }

    fn next_to(&self, side: &[usize], gutter_on_right: bool) -> Vec<usize> {
        let g = gaps(side.iter().map(|&i| (self.ext[i][0], self.ext[i][1])).collect(), 0.8 * self.hmed);
        match (g.first(), g.last()) {
            (Some(first), Some(last)) => {
                if gutter_on_right {
                    side.iter().copied().filter(|&i| self.ext[i][0] >= last.1).collect()
                } else {
                    side.iter().copied().filter(|&i| self.ext[i][1] <= first.0).collect()
                }
            }
            _ => side.to_vec(),
        }
    }

    fn splits(&self, l: &[usize], r: &[usize]) -> bool {
        self.prose(l) && self.prose(r) && !self.numbered_across(l, r) && !self.list_pair(l, r)
    }

    fn blocks(&self, idx: Vec<usize>, depth: usize) -> Vec<Vec<usize>> {
        if idx.len() < 6 || depth > 12 {
            return vec![idx];
        }
        let mut best: Option<(f32, Vec<usize>, Vec<usize>)> = None;
        for (g0, g1) in gaps(idx.iter().map(|&i| (self.ext[i][0], self.ext[i][1])).collect(), 0.8 * self.hmed) {
            let left: Vec<usize> = idx.iter().copied().filter(|&i| self.ext[i][1] <= g0).collect();
            let right: Vec<usize> = idx.iter().copied().filter(|&i| self.ext[i][0] >= g1).collect();
            if self.splits(&self.next_to(&left, true), &self.next_to(&right, false)) && best.as_ref().is_none_or(|b| g1 - g0 > b.0) {
                best = Some((g1 - g0, left, right));
            }
        }
        if let Some((_, left, right)) = best {
            let mut out = self.blocks(left, depth + 1);
            out.extend(self.blocks(right, depth + 1));
            return out;
        }
        let hg = gaps(idx.iter().map(|&i| (self.ext[i][2], self.ext[i][3])).collect(), 0.8 * self.hmed);
        let Some(&(g0, g1)) = hg.iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))) else {
            return self.banded(&idx, depth).unwrap_or_else(|| vec![idx]);
        };
        let top: Vec<usize> = idx.iter().copied().filter(|&i| self.ext[i][3] <= g0).collect();
        let bottom: Vec<usize> = idx.iter().copied().filter(|&i| self.ext[i][2] >= g1).collect();
        let mut out = self.blocks(top, depth + 1);
        out.extend(self.blocks(bottom, depth + 1));
        out
    }

    /// Prose columns that a few full-width lines cross (a title, a footer): see _banded_columns.
    fn banded(&self, idx: &[usize], depth: usize) -> Option<Vec<Vec<usize>>> {
        let x0 = idx.iter().map(|&i| self.ext[i][0]).fold(f32::MAX, f32::min);
        let x1 = idx.iter().map(|&i| self.ext[i][1]).fold(f32::MIN, f32::max);
        let wide: Vec<usize> = idx.iter().copied().filter(|&i| self.ext[i][1] - self.ext[i][0] >= 0.55 * (x1 - x0)).collect();
        if wide.len() as f32 > 0.15 * idx.len() as f32 {
            return None;
        }
        let rest: Vec<usize> = idx.iter().copied().filter(|i| !wide.contains(i)).collect();
        if rest.len() < 24 {
            return None;
        }
        let runs = self.gutter_runs(&rest, x0, x1);
        let mut best: Option<(f32, f32, f32)> = None;
        for (k, &(g0, g1)) in runs.iter().enumerate() {
            let lcol: Vec<usize> = rest.iter().copied().filter(|&i| self.ext[i][1] <= g0 && (k == 0 || self.ext[i][0] >= runs[k - 1].1)).collect();
            let rcol: Vec<usize> =
                rest.iter().copied().filter(|&i| self.ext[i][0] >= g1 && (k == runs.len() - 1 || self.ext[i][1] <= runs[k + 1].0)).collect();
            if self.splits(&lcol, &rcol) && best.is_none_or(|b| g1 - g0 > b.0) {
                best = Some((g1 - g0, g0, g1));
            }
        }
        let (_, g0, g1) = best?;
        let mid: Vec<usize> = rest.iter().copied().filter(|&i| self.ext[i][0] < g0 && self.ext[i][1] > g1).collect();
        let mut seps: Vec<usize> = wide.iter().chain(mid.iter()).copied().collect();
        seps.sort_by(|&a, &b| self.cy(a).total_cmp(&self.cy(b)));
        let cx = |i: usize| (self.ext[i][0] + self.ext[i][1]) / 2.0;
        let mut out = Vec::new();
        for b in 0..=seps.len() {
            let lo = if b > 0 { self.cy(seps[b - 1]) } else { f32::NEG_INFINITY };
            let hi = if b < seps.len() { self.cy(seps[b]) } else { f32::INFINITY };
            let band: Vec<usize> = rest.iter().copied().filter(|i| !mid.contains(i) && lo < self.cy(*i) && self.cy(*i) <= hi).collect();
            let half = (g0 + g1) / 2.0;
            for side in
                [band.iter().copied().filter(|&i| cx(i) < half).collect::<Vec<_>>(), band.iter().copied().filter(|&i| cx(i) >= half).collect()]
            {
                if !side.is_empty() {
                    out.extend(self.blocks(side, depth + 1));
                }
            }
            if b < seps.len() {
                out.push(vec![seps[b]]);
            }
        }
        Some(out)
    }

    fn gutter_runs(&self, rest: &[usize], x0: f32, x1: f32) -> Vec<(f32, f32)> {
        let lo = (x0 + 0.15 * (x1 - x0)) as i64;
        let n = (0.7 * (x1 - x0)) as usize + 1;
        let mut cover = vec![0u32; n];
        for &i in rest {
            let a = ((self.ext[i][0] as i64) - lo).max(0) as usize;
            let b = ((self.ext[i][1].ceil() as i64) - lo).clamp(0, n as i64) as usize;
            for c in cover.iter_mut().take(b).skip(a) {
                *c += 1;
            }
        }
        let limit = 1u32.max((0.03 * rest.len() as f32) as u32);
        let mut runs = Vec::new();
        let mut start: Option<usize> = None;
        for (x, free) in cover.iter().map(|&c| c <= limit).chain(std::iter::once(false)).enumerate() {
            match (free, start) {
                (true, None) => start = Some(x),
                (false, Some(s)) => {
                    if (x - s) as f32 >= 0.4 * self.hmed {
                        runs.push(((lo + s as i64) as f32, (lo + x as i64) as f32));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        runs
    }
}

fn extents(pts: &[Quad]) -> Vec<Ext> {
    pts.iter()
        .map(|p| {
            let xs = p.map(|q| q[0]);
            let ys = p.map(|q| q[1]);
            [
                xs.iter().copied().fold(f32::MAX, f32::min),
                xs.iter().copied().fold(f32::MIN, f32::max),
                ys.iter().copied().fold(f32::MAX, f32::min),
                ys.iter().copied().fold(f32::MIN, f32::max),
            ]
        })
        .collect()
}

/// Rows of box indices in reading order. `texts` are the boxes' readings.
pub fn reading_order(boxes: &[Quad], angle: f32, texts: &[String]) -> Vec<Vec<usize>> {
    if boxes.is_empty() {
        return Vec::new();
    }
    let a = (-angle).to_radians();
    let (c, s) = (a.cos(), a.sin());
    let rotated: Vec<Quad> = boxes.iter().map(|b| b.map(|p| [c * p[0] - s * p[1], s * p[0] + c * p[1]])).collect();
    let hmed = line_height(boxes);
    let idx: Vec<usize> = (0..boxes.len()).collect();
    let ctx = Ctx { ext: extents(&rotated), hmed, texts };
    let mut blocks = ctx.blocks(idx.clone(), 0);
    if a != 0.0 {
        let flat = Ctx { ext: extents(boxes), hmed, texts };
        let alt = flat.blocks(idx, 0);
        if alt.len() > blocks.len() {
            blocks = alt;
        }
    }
    let ext = &ctx.ext;
    let cy: Vec<f32> = ext.iter().map(|e| (e[2] + e[3]) / 2.0).collect();
    let rx: Vec<f32> = ext.iter().map(|e| (e[0] + e[1]) / 2.0).collect();
    let hs: Vec<f32> = boxes.iter().map(|b| box_h(b).max(1.0)).collect();
    let tol = 0.5 * hmed;
    let mut rows = Vec::new();
    for blk in blocks {
        let mut full: Vec<usize> = blk.iter().copied().filter(|&i| hs[i] >= 0.6 * hmed).collect();
        if full.is_empty() {
            full = blk.clone();
        }
        let small: Vec<usize> = blk.iter().copied().filter(|i| !full.contains(i)).collect();
        full.sort_by(|&a, &b| cy[a].total_cmp(&cy[b]));
        let mut brows: Vec<Vec<usize>> = Vec::new();
        for i in full {
            match brows.last_mut() {
                Some(last) if (cy[i] - mean(&last.iter().map(|&j| cy[j]).collect::<Vec<_>>())).abs() <= tol => last.push(i),
                _ => brows.push(vec![i]),
            }
        }
        let mut centre: Vec<f32> = brows.iter().map(|r| mean(&r.iter().map(|&j| cy[j]).collect::<Vec<_>>())).collect();
        for i in small {
            let nearest = centre.iter().enumerate().map(|(k, &c)| (k, (cy[i] - c).abs())).min_by(|a, b| a.1.total_cmp(&b.1));
            match nearest {
                Some((k, d)) if d <= tol + 0.5 * hs[i] => brows[k].push(i),
                _ => {
                    brows.push(vec![i]);
                    centre.push(cy[i]);
                }
            }
        }
        let mut order: Vec<usize> = (0..brows.len()).collect();
        order.sort_by(|&a, &b| centre[a].total_cmp(&centre[b]));
        for r in order {
            let mut row = brows[r].clone();
            row.sort_by(|&a, &b| rx[a].total_cmp(&rx[b]));
            rows.push(row);
        }
    }
    rows
}
