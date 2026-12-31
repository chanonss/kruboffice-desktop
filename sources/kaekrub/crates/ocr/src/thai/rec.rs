//! Line recognition: crops scaled to 48 pixels high, flattened to dark-on-white grey, batched by
//! width through the CTC recognizer, and decoded greedily with each character's place along the
//! line.

use rten_tensor::{AsView, Layout, NdTensor};

use super::ThaiError;
use super::img::{Img, flatten};

pub const HEIGHT: usize = 48;
const MAX_W: usize = 3200;
const BATCH: usize = 16;

/// One character as read: the character, and its place along the crop as shares of the crop's
/// width.
#[derive(Clone, Debug)]
pub struct Ch {
    pub c: char,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub text: String,
    pub conf: f32,
    /// None when the line was read turned (no positions along the box).
    pub chars: Option<Vec<Ch>>,
}

/// CTC classes: 0 = blank, then the dictionary, then a space.
pub fn classes(dict: &str) -> Vec<Option<char>> {
    let mut v = vec![None];
    v.extend(dict.split('\n').filter(|l| !l.is_empty()).map(|l| l.chars().next()));
    v.push(Some(' '));
    v
}

/// A crop as the recognizer sees it: 48 high, grey, background flattened.
fn prep(crop: &Img) -> Img {
    let w = ((HEIGHT as f32 * crop.w as f32 / crop.h.max(1) as f32).ceil() as usize).max(1);
    flatten(&crop.resize(w, HEIGHT).gray())
}

fn ctc(p: &[f32], t_len: usize, n_cls: usize, stride: f32, width: usize, classes: &[Option<char>]) -> Reading {
    let mut ids = Vec::with_capacity(t_len);
    let mut conf = Vec::with_capacity(t_len);
    for t in 0..t_len {
        let row = &p[t * n_cls..(t + 1) * n_cls];
        let (best, &v) = row.iter().enumerate().fold((0, &f32::MIN), |acc, (i, v)| if *v > *acc.1 { (i, v) } else { acc });
        ids.push(best);
        conf.push(v);
    }
    let mut chars = Vec::new();
    let mut t = 0;
    while t < t_len {
        let mut end = t + 1;
        while end < t_len && ids[end] == ids[t] {
            end += 1;
        }
        if ids[t] != 0 {
            let c = classes.get(ids[t]).copied().flatten();
            chars.push((c, (t as f32 * stride / width as f32).min(1.0), (end as f32 * stride / width as f32).min(1.0), conf[t]));
        }
        t = end;
    }
    let probs: Vec<f32> = chars.iter().map(|c| c.3).collect();
    let text: String = chars.iter().filter_map(|c| c.0).collect();
    let conf = if probs.is_empty() { 0.0 } else { probs.iter().sum::<f32>() / probs.len() as f32 };
    // A class outside the dictionary contributes no character but still counts in the mean.
    let chars = chars.into_iter().filter_map(|(c, x0, x1, _)| c.map(|c| Ch { c, x0, x1 })).collect();
    Reading { text, conf, chars: Some(chars) }
}

/// Read every crop with `model`.
pub fn recognize(model: &rten::Model, classes: &[Option<char>], crops: &[Img]) -> Result<Vec<Reading>, ThaiError> {
    let prepped: Vec<Img> = crops.iter().map(prep).collect();
    let ratios: Vec<f32> = prepped.iter().map(|c| c.w as f32 / c.h.max(1) as f32).collect();
    let mut out = vec![Reading::default(); crops.len()];
    let mut order: Vec<usize> = (0..crops.len()).collect();
    order.sort_by(|&a, &b| ratios[a].total_cmp(&ratios[b]));
    for idx in order.chunks(BATCH) {
        let max_ratio = idx.iter().map(|&i| ratios[i]).fold(0.0f32, f32::max);
        let w = MAX_W.min(16usize.max((HEIGHT as f32 * max_ratio).ceil() as usize));
        let mut x = NdTensor::<f32, 4>::zeros([idx.len(), 3, HEIGHT, w]);
        let mut widths = Vec::with_capacity(idx.len());
        for (n, &i) in idx.iter().enumerate() {
            let rw = w.min(((HEIGHT as f32 * ratios[i]).ceil() as usize).max(1));
            widths.push(rw);
            let im = prepped[i].resize(rw, HEIGHT);
            for y in 0..HEIGHT {
                for xx in 0..rw {
                    let v = (f32::from(im.at(xx, y, 0)) / 255.0 - 0.5) / 0.5;
                    for c in 0..3 {
                        x[[n, c, y, xx]] = v;
                    }
                }
            }
        }
        let probs: NdTensor<f32, 3> = model
            .run_one(x.into(), None)
            .map_err(|e| ThaiError::Run(e.to_string()))?
            .try_into()
            .map_err(|e: rten::TryFromValueError| ThaiError::Run(e.to_string()))?;
        let [_, t_len, n_cls] = probs.shape();
        for (n, &i) in idx.iter().enumerate() {
            let p: Vec<f32> = probs.slice(n).iter().copied().collect();
            out[i] = ctc(&p, t_len, n_cls, w as f32 / t_len as f32, widths[n], classes);
        }
    }
    Ok(out)
}

/// 48×80 grey window of a line image centred on the character read from `x0..x1` (shares of its
/// width), for the ๙ judge.
pub fn nine_window(line: &Img, x0: f32, x1: f32) -> Img {
    let g = line.gray();
    let (w, h) = (g.w as i64, g.h as i64);
    let cx = (x0 + x1) / 2.0 * w as f32;
    let half = h as f32; // 2 * h / 2
    let a = (cx - half).round() as i64;
    let b = (cx + half).round() as i64;
    let ww = (b - a).max(1) as usize;
    let mut win = Img::new(ww, g.h, 1);
    for y in 0..g.h {
        for (k, x) in (a..b).enumerate() {
            win.data[y * ww + k] = g.at(x.clamp(0, w - 1) as usize, y, 0);
        }
    }
    let r = if g.h > 48 { win.resize_area(96, 48) } else { win.resize(96, 48) };
    let mut out = Img::new(80, 48, 1);
    for y in 0..48 {
        for x in 0..80 {
            out.data[y * 80 + x] = r.at(x + 8, y, 0);
        }
    }
    out
}

/// The judge's probability that each window shows ๙.
pub fn judge_nines(model: &rten::Model, wins: &[Img]) -> Result<Vec<f32>, ThaiError> {
    let mut out = Vec::with_capacity(wins.len());
    for chunk in wins.chunks(64) {
        let mut x = NdTensor::<f32, 4>::zeros([chunk.len(), 1, 48, 80]);
        for (n, w) in chunk.iter().enumerate() {
            for y in 0..48 {
                for xx in 0..80 {
                    x[[n, 0, y, xx]] = f32::from(w.at(xx, y, 0)) / 127.5 - 1.0;
                }
            }
        }
        let p: NdTensor<f32, 1> = model
            .run_one(x.into(), None)
            .map_err(|e| ThaiError::Run(e.to_string()))?
            .try_into()
            .map_err(|e: rten::TryFromValueError| ThaiError::Run(e.to_string()))?;
        out.extend(p.iter().copied());
    }
    Ok(out)
}
