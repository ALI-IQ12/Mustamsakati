// Correct phone photographs of paper. Sample color from real paper pixels at
// one luminance quantile. Independent channel maxima can bleach colored ink.
use super::{lum, Adjust};
use image::RgbImage;

#[derive(Clone, Copy, Default)]
struct Paper {
    rgb: [f32; 3],
    light: f32,
}

struct Grid {
    cells: Vec<Paper>,
    cols: usize,
    rows: usize,
    step: usize,
}

impl Grid {
    fn new(im: &RgbImage, gray: &[u8]) -> Self {
        let (w, h) = (im.width() as usize, im.height() as usize);
        let step = (w.min(h) / 56).clamp(9, 60);
        let (cols, rows) = (w.div_ceil(step), h.div_ceil(step));
        let mut cells = vec![Paper::default(); cols * rows];
        for j in 0..rows {
            for i in 0..cols {
                // Overlap adjacent windows. Give partial cells at the bottom
                // and right a complete window instead of a one-pixel strip.
                let low = |k: usize, len: usize| {
                    (k * step)
                        .saturating_sub(step / 4)
                        .min(len.saturating_sub(step))
                };
                let (l, t) = (low(i, w), low(j, h));
                let (r, b) = ((l + step + step / 2).min(w), (t + step + step / 2).min(h));
                let mut hist = [0u16; 256];
                for y in t..b {
                    for &v in &gray[y * w + l..y * w + r] {
                        hist[v as usize] += 1;
                    }
                }
                let target = (b - t) * (r - l) * 78 / 100;
                let mut count = 0;
                let level = hist
                    .iter()
                    .position(|&v| {
                        count += v as usize;
                        count > target
                    })
                    .unwrap_or(255) as u8;
                let mut sum = [0u32; 3];
                let mut n = 0;
                for y in t..b {
                    for x in l..r {
                        let id = y * w + x;
                        if gray[id].abs_diff(level) > 5 {
                            continue;
                        }
                        let p = im.as_raw()[id * 3..id * 3 + 3].iter();
                        for (s, &c) in sum.iter_mut().zip(p) {
                            *s += c as u32;
                        }
                        n += 1;
                    }
                }
                let rgb = sum.map(|v| v as f32 / n.max(1) as f32);
                cells[j * cols + i] = Paper {
                    rgb,
                    light: 0.21 * rgb[0] + 0.72 * rgb[1] + 0.07 * rgb[2],
                };
            }
        }
        // A dense word, seal or grid intersection can occupy an entire
        // window. Use nearby paper in place of isolated dark/colored tiles.
        let raw = cells.clone();
        for j in 0..rows {
            for i in 0..cols {
                let ix = j * cols + i;
                let v = raw[ix];
                let mut ring = [Paper::default(); 9];
                let mut n = 0;
                for r in j.saturating_sub(1)..=(j + 1).min(rows - 1) {
                    for c in i.saturating_sub(1)..=(i + 1).min(cols - 1) {
                        ring[n] = raw[r * cols + c];
                        n += 1;
                    }
                }
                ring[..n].sort_unstable_by(|a, b| a.light.total_cmp(&b.light));
                let mid = ring[n / 2];
                let chroma = (0..3)
                    .map(|k| ((v.rgb[k] - v.light) - (mid.rgb[k] - mid.light)).abs())
                    .fold(0., f32::max);
                if v.light + 19. < mid.light || (chroma > 19. && v.light < mid.light + 4.) {
                    cells[ix] = mid;
                }
            }
        }
        Self {
            cells,
            cols,
            rows,
            step,
        }
    }

    // Bilateral interpolation uses the paper on the correct side of a hard
    // shadow. A local bright sample keeps a thin stroke from steering it.
    #[inline]
    fn at(&self, x: usize, y: usize, gray: &[u8], w: usize, h: usize) -> [f32; 3] {
        let axis = |n: usize, len: usize| {
            let z = ((n as f32 + 0.5) / self.step as f32 - 0.5).max(0.);
            let a = (z as usize).min(len - 1);
            (a, (a + 1).min(len - 1), z.fract())
        };
        let (i, k, u) = axis(x, self.cols);
        let (j, l, v) = axis(y, self.rows);
        let p = [
            j * self.cols + i,
            j * self.cols + k,
            l * self.cols + i,
            l * self.cols + k,
        ]
        .map(|n| self.cells[n]);
        let mut scale = 1.;
        let mut weights = [(1. - u) * (1. - v), u * (1. - v), (1. - u) * v, u * v];
        let min = p.iter().map(|s| s.light).fold(255., f32::min);
        let max = p.iter().map(|s| s.light).fold(0., f32::max);
        if max - min > 12. {
            let r = (self.step / 6).max(1);
            let mut probe = [
                gray[y * w + x],
                gray[y * w + x.saturating_sub(r)],
                gray[y * w + (x + r).min(w - 1)],
                gray[y.saturating_sub(r) * w + x],
                gray[(y + r).min(h - 1) * w + x],
            ];
            // A monotone ramp in either direction is usually a cast shadow.
            // A hairline, even when long and horizontal, is a valley instead.
            let centre = probe[0] as f32;
            let ramp = [(probe[1], probe[2]), (probe[3], probe[4])]
                .into_iter()
                .any(|(a, b)| {
                    let d = centre - a as f32;
                    let e = b as f32 - centre;
                    d * e > 1.5 && (d - e).abs() < 5. && (d + e).abs() < 38.
                });
            probe.sort_unstable();
            let light = probe[3] as f32;
            if light >= min - 12. || (ramp && light >= min - 28.) {
                let mut total = 0.;
                for k in 0..4 {
                    let d = (p[k].light - light) / 10.;
                    weights[k] = (weights[k] + 0.012) / (1. + d * d);
                    total += weights[k];
                }
                for t in &mut weights {
                    *t /= total;
                }
                // Refine the paper estimate across a smooth shadow boundary.
                // An ink stroke (dark valley across the probe) must not steer it.

                let mid = probe[2] as f32;
                let spread = probe[4] - probe[0];
                if spread < 40
                    && (mid - centre).abs() < 4.
                    && (light >= min || ramp)
                    && mid <= max + 3.
                {
                    let guess = (0..4).map(|k| weights[k] * p[k].light).sum::<f32>();
                    let projected = (0.85 * mid + 0.15 * light + 0.65)
                        .clamp(if ramp { min - 25. } else { min }, max);
                    scale = 1. + 0.97 * (projected / guess.max(60.) - 1.).clamp(-0.23, 0.21);
                }
            }
        }
        [0, 1, 2].map(|c| {
            scale
                * (weights[0] * p[0].rgb[c]
                    + weights[1] * p[1].rgb[c]
                    + weights[2] * p[2].rgb[c]
                    + weights[3] * p[3].rgb[c])
        })
    }
}

// Confidence that an apparent mark continues along a stroke. Opposed samples
// also work for diagonal one-pixel lines and distinguish them from JPEG grit.
fn continuation(gray: &[u8], i: usize, w: usize, x: usize, y: usize, h: usize, paper: f32) -> f32 {
    if x == 0 || y == 0 || x + 1 >= w || y + 1 >= h {
        return 0.;
    }
    let mut best = 255;
    for step in [1, w, w + 1, w - 1] {
        best = best.min(gray[i - step].max(gray[i + step]));
    }
    ((paper - best as f32 - 3.) / 12.).clamp(0., 1.)
}

fn luma(v: [f32; 3]) -> f32 {
    0.21 * v[0] + 0.72 * v[1] + 0.07 * v[2]
}
fn chroma(v: [f32; 3]) -> f32 {
    v.into_iter().fold(0., f32::max) - v.into_iter().fold(255., f32::min)
}

// Project highlights back into gamut with a single shift rather than clipping
// individual colour channels. Do not interpolate ink hues toward white.
fn paint(rgb: [f32; 3], target: f32, sat: f32) -> [u8; 3] {
    let y = luma(rgb);
    let sat = sat.min(255. / chroma(rgb).max(1.));
    let v = rgb.map(|c| (c - y) * sat);
    let lo = -v.into_iter().fold(0., f32::min);
    let hi = 255. - v.into_iter().fold(0., f32::max);
    let out = target.max(lo).min(hi);
    v.map(|c| (out + c).round().clamp(0., 255.) as u8)
}

pub(super) fn restore(im: &mut RgbImage, adjust: Adjust) {
    let (w, h) = (im.width() as usize, im.height() as usize);
    let [shadows, ink, sharp, noise, color, ev] = adjust.values.map(|x| x.min(100) as f32 * 0.01);
    let mode = adjust.mode as usize;
    let gray: Vec<u8> = im.pixels().map(lum).collect();
    let grid = Grid::new(im, &gray);
    let radius = (w.min(h) / 395).clamp(2, 7);
    let exposure = (ev - 0.5) * 140.;
    for (x, y, p) in im.enumerate_pixels_mut() {
        let (x, y) = (x as usize, y as usize);
        let i = y * w + x;
        let light = gray[i] as f32;
        let raw = p.0.map(f32::from);
        let local = grid.at(x, y, &gray, w, h);
        let bg = luma(local);
        let cross = |r: usize| {
            (gray[y * w + x.saturating_sub(r)] as f32
                + gray[y * w + (x + r).min(w - 1)] as f32
                + gray[y.saturating_sub(r) * w + x] as f32
                + gray[(y + r).min(h - 1) * w + x] as f32)
                * 0.25
        };
        let fine = light - cross(1);
        let broad = light - cross(radius);
        let edge = ((fine.abs() + broad.abs() * 0.65 - 2.) / 12.).clamp(0., 1.);
        let smooth = -fine.clamp(-7., 7.) * noise * (1. - edge);
        if mode == super::CARD_HD {
            // ID photos, laminates and microprinting: limit tonal changes,
            // preserve colour and compress sharpening on saturated edges.
            let lift = (236. - bg).clamp(0., 68.)
                * shadows
                * (light / 165.).clamp(0., 1.)
                * ((light - 18.) / 98.).clamp(0., 1.)
                * (1. - chroma(raw) / 250.);
            let crisp = (fine * 0.78 + broad * 0.85).clamp(-27., 19.) * sharp * edge;
            let contrast = ink * (light - 133.) * 0.28;
            p.0 = paint(
                raw,
                light + lift + crisp + smooth + contrast + exposure,
                color * 2.,
            );
            continue;
        }
        let paper = ((bg - 38.) / 39.).clamp(0., 1.) * ((101. - chroma(local)) / 35.).clamp(0., 1.);
        let gain = shadows * paper;
        let norm = [0, 1, 2].map(|c| {
            let fixed = (raw[c] * 252. / local[c].max(60.)).min(255.);
            raw[c] + (fixed - raw[c]) * gain
        });
        let y0 = luma(norm);
        let chrom = chroma(norm);
        let pigment = ((chrom - 7.) / 32.).clamp(0., 1.);
        let d = ((bg - light) * 252. / bg.max(65.)).clamp(0., 252.);
        let line = continuation(&gray, i, w, x, y, h, bg);
        let signal = line.max(pigment).max(((d - 8.) / 20.).clamp(0., 1.));
        // Weak coherent strokes need gain, not an increased global contrast.
        // Suppress low-level isolated noise without deleting dots/diacritics.
        let floor = 1.6 + noise * 5.8 * (1. - signal);
        let density = (d - floor).max(0.);
        let strength = match mode {
            11 => 3.35,
            super::PEN => 3.9,
            super::CLEAN => 3.25,
            2 => 2.55,
            3 => 1.2,
            7 => 2.25,
            12 => 1.92,
            _ => 2.1,
        };
        let extra = ink * strength * density * (1. - d / 252.) / (1. + d / 78.)
            * (0.22 + 0.78 * signal)
            * (1. - 0.68 * pigment);
        let white = ((13. - d) / 10.).clamp(0., 1.) * (1. - pigment) * (1. - line);
        let clean = white
            * noise
            * gain
            * (255. - y0).clamp(-3., 13.)
            * if mode == super::CLEAN { 1.65 } else { 1. };
        let detail = (fine * 0.7 + broad * 0.84).clamp(-33., 14.) * sharp * edge;
        let mut dst = y0 + exposure + paper * (smooth + detail - extra) + clean;
        // Soft near-binary output in print mode, colour retained for stamps.
        // Do not use a hard cut-off on a light signature.
        if mode == super::CLEAN || mode == 7 {
            let z = ((d - 6.) / 114.).clamp(0., 1.);
            let curve = z * z * (3. - 2. * z);
            dst -= paper
                * ink
                * (1. - pigment)
                * curve
                * dst.max(0.)
                * if mode == 7 { 0.72 } else { 1.1 };
        }
        let sat = color
            * 2.
            * (1. - white * noise * 0.75)
            * (1. + pigment * if mode == 3 { 0.16 } else { 0. });
        p.0 = paint(norm, dst, sat);
    }
}
