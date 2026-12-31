//! Text-line detection: the DB detector's probability map turned into line quadrilaterals
//! (threshold, contours, minimum-area rectangles, box score, unclip), as the OpenThai runtime does.

use rten_imageproc::{PointF, RetrievalMode, find_contours};
use rten_tensor::{AsView, Layout, NdTensor};

use super::img::{Img, Quad, dist};
use super::{Cfg, ThaiError};

const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

/// Corners in the order top-left, top-right, bottom-right, bottom-left: sorted by x, each pair
/// by y.
pub fn order_points(mut p: [PointF; 4]) -> Quad {
    p.sort_by(|a, b| a.x.total_cmp(&b.x));
    let (mut l, mut r) = ([p[0], p[1]], [p[2], p[3]]);
    l.sort_by(|a, b| a.y.total_cmp(&b.y));
    r.sort_by(|a, b| a.y.total_cmp(&b.y));
    [[l[0].x, l[0].y], [r[0].x, r[0].y], [r[1].x, r[1].y], [l[1].x, l[1].y]]
}

/// Convex hull (monotone chain), counter-clockwise in a y-down frame does not matter here.
fn hull(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut p = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower: Vec<[f32; 2]> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<[f32; 2]> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The minimum-area rectangle around `points` (one side on a hull edge) as four corners, and its
/// shorter side.
fn mini_box(points: &[[f32; 2]]) -> Option<(Quad, f32)> {
    let h = hull(points);
    if h.is_empty() {
        return None;
    }
    if h.len() < 3 {
        let a = h[0];
        let b = *h.last()?;
        return Some((order_points([a, b, b, a].map(|p| PointF::from_yx(p[1], p[0]))), 0.0));
    }
    let mut best: Option<(f32, Quad, f32)> = None;
    for i in 0..h.len() {
        let (a, b) = (h[i], h[(i + 1) % h.len()]);
        let len = dist(a, b);
        if len <= 0.0 {
            continue;
        }
        let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let v = [-u[1], u[0]];
        let (mut s0, mut s1, mut t0, mut t1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &h {
            let d = [p[0] - a[0], p[1] - a[1]];
            let s = d[0] * u[0] + d[1] * u[1];
            let t = d[0] * v[0] + d[1] * v[1];
            s0 = s0.min(s);
            s1 = s1.max(s);
            t0 = t0.min(t);
            t1 = t1.max(t);
        }
        let area = (s1 - s0) * (t1 - t0);
        if best.as_ref().is_none_or(|b| area < b.0) {
            let at = |s: f32, t: f32| PointF::from_yx(a[1] + s * u[1] + t * v[1], a[0] + s * u[0] + t * v[0]);
            let q = order_points([at(s0, t0), at(s1, t0), at(s1, t1), at(s0, t1)]);
            best = Some((area, q, (s1 - s0).min(t1 - t0)));
        }
    }
    best.map(|(_, q, side)| (q, side))
}

/// Mean probability inside the quadrilateral (pixel centres on or inside its edges).
fn box_score(prob: &[f32], pw: usize, ph: usize, q: &Quad) -> f32 {
    let xs = q.map(|p| p[0]);
    let ys = q.map(|p| p[1]);
    let clampi = |v: f32, hi: usize| (v as i64).clamp(0, hi as i64 - 1) as usize;
    let x0 = clampi(xs.iter().copied().fold(f32::MAX, f32::min).floor(), pw);
    let x1 = clampi(xs.iter().copied().fold(f32::MIN, f32::max).ceil(), pw);
    let y0 = clampi(ys.iter().copied().fold(f32::MAX, f32::min).floor(), ph);
    let y1 = clampi(ys.iter().copied().fold(f32::MIN, f32::max).ceil(), ph);
    // The polygon as integer pixel coordinates, as the fill would see it.
    let qi: Vec<[f32; 2]> = q.iter().map(|p| [p[0].trunc(), p[1].trunc()]).collect();
    let area2: f32 = (0..4).map(|i| qi[i][0] * qi[(i + 1) % 4][1] - qi[(i + 1) % 4][0] * qi[i][1]).sum();
    let sign = if area2 >= 0.0 { 1.0 } else { -1.0 };
    let (mut sum, mut n) = (0.0f64, 0usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32, y as f32);
            let inside = (0..4).all(|i| {
                let (a, b) = (qi[i], qi[(i + 1) % 4]);
                let len = dist(a, b).max(1e-6);
                sign * ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / len >= -0.5
            });
            if inside {
                sum += f64::from(prob[y * pw + x]);
                n += 1;
            }
        }
    }
    if n == 0 { 0.0 } else { (sum / n as f64) as f32 }
}

/// DB's unclip of a rectangle: offset by `area × ratio / perimeter` with round joins; the
/// minimum-area rectangle of that is the same rectangle grown by the offset on every side.
fn unclip(q: &Quad, ratio: f32) -> Option<Quad> {
    let area: f32 = 0.5 * (0..4).map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1]).sum::<f32>().abs();
    let len: f32 = (0..4).map(|i| dist(q[i], q[(i + 1) % 4])).sum();
    if len <= 0.0 {
        return None;
    }
    let d = area * ratio / len;
    let unit = |a: [f32; 2], b: [f32; 2]| {
        let l = dist(a, b).max(1e-6);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let along = unit(q[0], q[1]);
    let across = unit(q[0], q[3]);
    let grow = |p: [f32; 2], sa: f32, sc: f32| [p[0] + d * (sa * along[0] + sc * across[0]), p[1] + d * (sa * along[1] + sc * across[1])];
    let g = [grow(q[0], -1.0, -1.0), grow(q[1], 1.0, -1.0), grow(q[2], 1.0, 1.0), grow(q[3], -1.0, 1.0)];
    Some(order_points(g.map(|p| PointF::from_yx(p[1], p[0]))))
}

/// Line quadrilaterals in `img`'s coordinates, the page scaled so its long side is `limit`.
pub fn detect(model: &rten::Model, img: &Img, cfg: &Cfg) -> Result<Vec<Quad>, ThaiError> {
    let (w0, h0) = (img.w, img.h);
    let pad = 8usize.max((0.05 * w0.min(h0) as f32) as usize);
    let padded = img.pad(pad, 255);
    let (w, h) = (padded.w, padded.h);
    let s = (cfg.det_limit / w.max(h) as f32).min(4.0);
    let rh = 32usize.max(((h as f32 * s / 32.0).round() as usize) * 32);
    let rw = 32usize.max(((w as f32 * s / 32.0).round() as usize) * 32);
    let small = padded.resize(rw, rh);
    let mut x = NdTensor::<f32, 4>::zeros([1, 3, rh, rw]);
    for y in 0..rh {
        for xx in 0..rw {
            for c in 0..3 {
                let v = f32::from(small.at(xx, y, c.min(small.ch - 1))) / 255.0;
                x[[0, c, y, xx]] = (v - MEAN[c]) / STD[c];
            }
        }
    }
    let out: NdTensor<f32, 4> = model
        .run_one(x.into(), None)
        .map_err(|e| ThaiError::Run(e.to_string()))?
        .try_into()
        .map_err(|e: rten::TryFromValueError| ThaiError::Run(e.to_string()))?;
    let [_, _, ph, pw] = out.shape();
    let prob: Vec<f32> = out.slice((0, 0)).iter().copied().collect();
    let mask = NdTensor::from_data([ph, pw], prob.iter().map(|&p| p > cfg.det_thresh).collect::<Vec<bool>>());
    let contours = find_contours(mask.view(), RetrievalMode::List);
    let (sx, sy) = (w as f32 / pw as f32, h as f32 / ph as f32);
    let mut boxes = Vec::new();
    for poly in contours.iter().take(3000) {
        let pts: Vec<[f32; 2]> = poly.iter().map(|p| [p.x as f32, p.y as f32]).collect();
        let Some((q, side)) = mini_box(&pts) else { continue };
        if side < cfg.det_min_size || box_score(&prob, pw, ph, &q) < cfg.det_box_thresh {
            continue;
        }
        let Some(big) = unclip(&q, cfg.det_unclip) else { continue };
        let side = dist(big[0], big[1]).min(dist(big[0], big[3]));
        if side < cfg.det_min_size + 2.0 {
            continue;
        }
        let b: Quad = big.map(|p| [(p[0] * sx - pad as f32).clamp(0.0, w0 as f32 - 1.0), (p[1] * sy - pad as f32).clamp(0.0, h0 as f32 - 1.0)]);
        let span = |k: usize| {
            let v = b.map(|p| p[k]);
            v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
        };
        if span(0) >= 2.0 && span(1) >= 2.0 {
            boxes.push(b);
        }
    }
    Ok(boxes)
}
