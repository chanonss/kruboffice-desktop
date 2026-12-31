//! The few raster operations the Thai pipeline needs, on 8-bit images with 1 (grey) or 3 (BGR)
//! channels: resizing, cutting a line out along a quadrilateral, turning and straightening a
//! page. The sampling follows the conventions the models were trained with (pixel centres at
//! half-integers, BGR channel order).

/// An 8-bit image, rows top to bottom, channels interleaved (B, G, R when there are three).
#[derive(Clone, Debug)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub ch: usize,
    pub data: Vec<u8>,
}

pub type Pt = [f32; 2];
/// Four corners: top-left, top-right, bottom-right, bottom-left.
pub type Quad = [Pt; 4];

impl Img {
    pub fn new(w: usize, h: usize, ch: usize) -> Img {
        Img { w, h, ch, data: vec![0; w * h * ch] }
    }

    /// From an RGB or RGBA buffer (alpha composited onto white), as BGR.
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> Img {
        let mut out = Img::new(w, h, 3);
        for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate().take(w * h) {
            let a = u32::from(px[3]);
            let over = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
            out.data[i * 3] = over(px[2]);
            out.data[i * 3 + 1] = over(px[1]);
            out.data[i * 3 + 2] = over(px[0]);
        }
        out
    }

    #[inline]
    pub fn at(&self, x: usize, y: usize, c: usize) -> u8 {
        self.data[(y * self.w + x) * self.ch + c]
    }

    /// Luminance (BT.601, the fixed-point weights OpenCV-style converters use).
    pub fn gray(&self) -> Img {
        if self.ch == 1 {
            return self.clone();
        }
        let mut out = Img::new(self.w, self.h, 1);
        for (o, px) in out.data.iter_mut().zip(self.data.as_chunks::<3>().0.iter()) {
            let v = u32::from(px[0]) * 1868 + u32::from(px[1]) * 9617 + u32::from(px[2]) * 4899;
            *o = ((v + (1 << 13)) >> 14) as u8;
        }
        out
    }

    /// Bilinear resize, pixel centres aligned (`x_src = (x + 0.5) * scale - 0.5`), edges clamped.
    pub fn resize(&self, nw: usize, nh: usize) -> Img {
        let (nw, nh) = (nw.max(1), nh.max(1));
        if nw == self.w && nh == self.h {
            return self.clone();
        }
        let mut out = Img::new(nw, nh, self.ch);
        let sx = self.w as f32 / nw as f32;
        let sy = self.h as f32 / nh as f32;
        let taps = |n: usize, s: f32, len: usize| -> Vec<(usize, usize, f32)> {
            (0..n)
                .map(|i| {
                    let f = ((i as f32 + 0.5) * s - 0.5).max(0.0);
                    let i0 = (f.floor() as usize).min(len - 1);
                    let i1 = (i0 + 1).min(len - 1);
                    (i0, i1, f - i0 as f32)
                })
                .collect()
        };
        let xt = taps(nw, sx, self.w);
        let yt = taps(nh, sy, self.h);
        for (y, &(y0, y1, fy)) in yt.iter().enumerate() {
            for (x, &(x0, x1, fx)) in xt.iter().enumerate() {
                for c in 0..self.ch {
                    let a = f32::from(self.at(x0, y0, c)) * (1.0 - fx) + f32::from(self.at(x1, y0, c)) * fx;
                    let b = f32::from(self.at(x0, y1, c)) * (1.0 - fx) + f32::from(self.at(x1, y1, c)) * fx;
                    out.data[(y * nw + x) * self.ch + c] = (a * (1.0 - fy) + b * fy).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }

    /// Area-average resize (for shrinking): each output pixel is the mean of the source area it
    /// covers, partial pixels weighted by their share.
    pub fn resize_area(&self, nw: usize, nh: usize) -> Img {
        if nw >= self.w || nh >= self.h {
            return self.resize(nw, nh);
        }
        let weights = |n: usize, len: usize| -> Vec<Vec<(usize, f32)>> {
            let s = len as f32 / n as f32;
            (0..n)
                .map(|i| {
                    let (a, b) = (i as f32 * s, (i + 1) as f32 * s);
                    let mut v = Vec::new();
                    let mut p = a.floor() as usize;
                    while (p as f32) < b && p < len {
                        let lo = a.max(p as f32);
                        let hi = b.min(p as f32 + 1.0);
                        if hi > lo {
                            v.push((p, (hi - lo) / s));
                        }
                        p += 1;
                    }
                    v
                })
                .collect()
        };
        let xw = weights(nw, self.w);
        let yw = weights(nh, self.h);
        let mut out = Img::new(nw, nh, self.ch);
        for (y, ys) in yw.iter().enumerate() {
            for (x, xs) in xw.iter().enumerate() {
                for c in 0..self.ch {
                    let mut acc = 0.0f32;
                    for &(sy, wy) in ys {
                        for &(sx, wx) in xs {
                            acc += f32::from(self.at(sx, sy, c)) * wx * wy;
                        }
                    }
                    out.data[(y * nw + x) * self.ch + c] = acc.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }

    /// A constant border of `pad` pixels on every side.
    pub fn pad(&self, pad: usize, value: u8) -> Img {
        let mut out = Img { w: self.w + 2 * pad, h: self.h + 2 * pad, ch: self.ch, data: Vec::new() };
        out.data = vec![value; out.w * out.h * out.ch];
        for y in 0..self.h {
            let src = &self.data[y * self.w * self.ch..(y + 1) * self.w * self.ch];
            let start = ((y + pad) * out.w + pad) * out.ch;
            out.data[start..start + src.len()].copy_from_slice(src);
        }
        out
    }

    /// Quarter turns counter-clockwise (`k` = 1), clockwise (`k` = -1) or half a turn (2).
    pub fn rot90(&self, k: i32) -> Img {
        let (w, h) = if k == 2 { (self.w, self.h) } else { (self.h, self.w) };
        let mut out = Img::new(w, h, self.ch);
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = match k {
                    1 => (self.w - 1 - y, x),
                    -1 => (y, self.h - 1 - x),
                    _ => (self.w - 1 - x, self.h - 1 - y),
                };
                for c in 0..self.ch {
                    out.data[(y * w + x) * self.ch + c] = self.at(sx, sy, c);
                }
            }
        }
        out
    }

    /// Bicubic sample at (x, y) with replicated edges, or `fill` outside when it is given.
    fn cubic(&self, x: f32, y: f32, c: usize, fill: Option<u8>) -> f32 {
        if let Some(f) = fill
            && (x < -1.0 || y < -1.0 || x > self.w as f32 || y > self.h as f32)
        {
            return f32::from(f);
        }
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let wx = cubic_weights(fx);
        let wy = cubic_weights(fy);
        let mut acc = 0.0;
        for (j, wyj) in wy.iter().enumerate() {
            let yy = y0 as i64 - 1 + j as i64;
            for (i, wxi) in wx.iter().enumerate() {
                let xx = x0 as i64 - 1 + i as i64;
                let inside = xx >= 0 && yy >= 0 && (xx as usize) < self.w && (yy as usize) < self.h;
                let v = match (inside, fill) {
                    (false, Some(f)) => f32::from(f),
                    _ => {
                        let cx = xx.clamp(0, self.w as i64 - 1) as usize;
                        let cy = yy.clamp(0, self.h as i64 - 1) as usize;
                        f32::from(self.at(cx, cy, c))
                    }
                };
                acc += v * wxi * wyj;
            }
        }
        acc
    }

    /// The image under the inverse map `m` (output pixel -> source point), bicubic.
    fn warp(&self, w: usize, h: usize, m: &[[f64; 3]; 3], fill: Option<&[u8]>) -> Img {
        let mut out = Img::new(w, h, self.ch);
        for y in 0..h {
            for x in 0..w {
                let (xf, yf) = (x as f64, y as f64);
                let z = m[2][0] * xf + m[2][1] * yf + m[2][2];
                let z = if z.abs() < 1e-12 { 1e-12 } else { z };
                let sx = ((m[0][0] * xf + m[0][1] * yf + m[0][2]) / z) as f32;
                let sy = ((m[1][0] * xf + m[1][1] * yf + m[1][2]) / z) as f32;
                for c in 0..self.ch {
                    let v = self.cubic(sx, sy, c, fill.map(|f| f[c.min(f.len() - 1)]));
                    out.data[(y * w + x) * self.ch + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }

    /// Rectify one quadrilateral into a `w` × `h` image (edges replicated).
    pub fn warp_quad(&self, q: &Quad, w: usize, h: usize) -> Img {
        let dst: Quad = [[0.0, 0.0], [w as f32, 0.0], [w as f32, h as f32], [0.0, h as f32]];
        let m = perspective(&dst, q).unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        self.warp(w, h, &m, None)
    }

    /// Rotate by `angle` degrees (counter-clockwise for a positive angle, as image rotation
    /// matrices are usually written) about the centre, canvas grown to fit and filled with the
    /// page's median border colour. Returns the image and the forward 3×3 map.
    pub fn deskew(&self, angle: f64) -> (Img, [[f64; 3]; 3]) {
        let (wf, hf) = (self.w as f64, self.h as f64);
        let a = angle.to_radians();
        let (c, s) = (a.cos(), a.sin());
        let (cx, cy) = (wf / 2.0, hf / 2.0);
        // OpenCV-style getRotationMatrix2D: [[c, s, (1-c)cx - s cy], [-s, c, s cx + (1-c) cy]]
        let mut m = [[c, s, (1.0 - c) * cx - s * cy], [-s, c, s * cx + (1.0 - c) * cy], [0.0, 0.0, 1.0]];
        let nw = (hf * s.abs() + wf * c.abs()).round() as usize;
        let nh = (hf * c.abs() + wf * s.abs()).round() as usize;
        m[0][2] += nw as f64 / 2.0 - cx;
        m[1][2] += nh as f64 / 2.0 - cy;
        let fill = self.border_median();
        let inv = invert3(&m).unwrap_or(m);
        (self.warp(nw.max(1), nh.max(1), &inv, Some(&fill)), m)
    }

    fn border_median(&self) -> Vec<u8> {
        (0..self.ch)
            .map(|c| {
                let mut v: Vec<u8> = Vec::new();
                for x in 0..self.w {
                    v.push(self.at(x, 0, c));
                    v.push(self.at(x, self.h - 1, c));
                }
                for y in 0..self.h {
                    v.push(self.at(0, y, c));
                    v.push(self.at(self.w - 1, y, c));
                }
                v.sort_unstable();
                let n = v.len();
                if n % 2 == 1 { v[n / 2] } else { ((u16::from(v[n / 2 - 1]) + u16::from(v[n / 2])) / 2) as u8 }
            })
            .collect()
    }
}

/// Bicubic weights with a = -0.75.
fn cubic_weights(t: f32) -> [f32; 4] {
    let a = -0.75f32;
    let w0 = ((a * (t + 1.0) - 5.0 * a) * (t + 1.0) + 8.0 * a) * (t + 1.0) - 4.0 * a;
    let w1 = ((a + 2.0) * t - (a + 3.0)) * t * t + 1.0;
    let w2 = ((a + 2.0) * (1.0 - t) - (a + 3.0)) * (1.0 - t) * (1.0 - t) + 1.0;
    [w0, w1, w2, 1.0 - w0 - w1 - w2]
}

/// The 3×3 projective map taking `src[i]` to `dst[i]`.
pub fn perspective(src: &Quad, dst: &Quad) -> Option<[[f64; 3]; 3]> {
    let mut a = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let (x, y) = (f64::from(src[i][0]), f64::from(src[i][1]));
        let (u, v) = (f64::from(dst[i][0]), f64::from(dst[i][1]));
        a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    for col in 0..8 {
        let piv = (col..8).max_by(|&p, &q| a[p][col].abs().total_cmp(&a[q][col].abs()))?;
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        let pivot = a[col];
        for (r, row) in a.iter_mut().enumerate() {
            if r != col {
                let f = row[col] / pivot[col];
                for (v, p) in row.iter_mut().zip(&pivot).skip(col) {
                    *v -= f * p;
                }
            }
        }
    }
    let h: Vec<f64> = (0..8).map(|i| a[i][8] / a[i][i]).collect();
    Some([[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], 1.0]])
}

pub fn invert3(m: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    let d = 1.0 / det;
    Some([
        [(m[1][1] * m[2][2] - m[1][2] * m[2][1]) * d, (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * d, (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * d],
        [(m[1][2] * m[2][0] - m[1][0] * m[2][2]) * d, (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * d, (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * d],
        [(m[1][0] * m[2][1] - m[1][1] * m[2][0]) * d, (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * d, (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * d],
    ])
}

pub fn mul3(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut o = [[0.0; 3]; 3];
    for (i, row) in o.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}

pub fn apply3(m: &[[f64; 3]; 3], q: &Quad) -> Quad {
    q.map(|p| {
        let (x, y) = (f64::from(p[0]), f64::from(p[1]));
        let z = m[2][0] * x + m[2][1] * y + m[2][2];
        [((m[0][0] * x + m[0][1] * y + m[0][2]) / z) as f32, ((m[1][0] * x + m[1][1] * y + m[1][2]) / z) as f32]
    })
}

/// The 3×3 map from an image of `w` × `h` to its `rot90(k)` coordinates.
pub fn rot90_matrix(k: i32, w: usize, h: usize) -> [[f64; 3]; 3] {
    let (wf, hf) = (w as f64, h as f64);
    match k {
        1 => [[0.0, 1.0, 0.0], [-1.0, 0.0, wf - 1.0], [0.0, 0.0, 1.0]],
        -1 => [[0.0, -1.0, hf - 1.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        _ => [[-1.0, 0.0, wf - 1.0], [0.0, -1.0, hf - 1.0], [0.0, 0.0, 1.0]],
    }
}

pub fn dist(a: Pt, b: Pt) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Cut one line out along its quadrilateral: the rectified crop, `max` of the opposite edges
/// wide and tall (truncated, at least 1).
pub fn crop_line(img: &Img, q: &Quad) -> Img {
    let w = dist(q[0], q[1]).max(dist(q[2], q[3])) as usize;
    let h = dist(q[0], q[3]).max(dist(q[1], q[2])) as usize;
    img.warp_quad(q, w.max(1), h.max(1))
}

/// Dark text on white from any grey line crop: each column's background is the median of the
/// crop's top and bottom margin rows, smoothed along the line, and text is whatever differs from
/// it, light or dark.
pub fn flatten(g: &Img) -> Img {
    let (w, h) = (g.w, g.h);
    let k = (h / 6).max(2).min(h);
    let mut bg = vec![0u8; w];
    let mut col: Vec<u8> = Vec::with_capacity(2 * k);
    for (x, b) in bg.iter_mut().enumerate() {
        col.clear();
        for y in 0..k {
            col.push(g.at(x, y, 0));
        }
        for y in h.saturating_sub(k)..h {
            col.push(g.at(x, y, 0));
        }
        col.sort_unstable();
        let n = col.len();
        *b = if n % 2 == 1 { col[n / 2] } else { ((u16::from(col[n / 2 - 1]) + u16::from(col[n / 2])) / 2) as u8 };
    }
    // A median filter along the row (window `win`, edges replicated).
    let win = (h | 1).clamp(3, 255);
    let r = win / 2;
    let mut smooth = vec![0f32; w];
    let mut hist = [0u32; 256];
    let clampi = |i: i64| i.clamp(0, w as i64 - 1) as usize;
    for i in -(r as i64)..=(r as i64) {
        hist[bg[clampi(i)] as usize] += 1;
    }
    let half = (win / 2 + 1) as u32;
    for (x, s) in smooth.iter_mut().enumerate() {
        if x > 0 {
            hist[bg[clampi(x as i64 - 1 - r as i64)] as usize] -= 1;
            hist[bg[clampi(x as i64 + r as i64)] as usize] += 1;
        }
        let mut acc = 0;
        for (v, &n) in hist.iter().enumerate() {
            acc += n;
            if acc >= half {
                *s = v as f32;
                break;
            }
        }
    }
    let mut d = vec![0f32; w * h];
    let mut counts = [0u64; 256];
    for y in 0..h {
        for x in 0..w {
            let v = (f32::from(g.at(x, y, 0)) - smooth[x]).abs();
            d[y * w + x] = v;
            counts[(v as usize).min(255)] += 1;
        }
    }
    let total = (w * h) as f64;
    let mut acc = 0u64;
    let mut hi = 255.0f32;
    for (v, &n) in counts.iter().enumerate() {
        acc += n;
        if acc as f64 >= 0.98 * total {
            hi = v as f32;
            break;
        }
    }
    let hi = hi.max(24.0);
    let mut out = Img::new(w, h, 1);
    for (o, &v) in out.data.iter_mut().zip(d.iter()) {
        *o = (255.0 - (v * (255.0 / hi)).clamp(0.0, 255.0)) as u8;
    }
    out
}
