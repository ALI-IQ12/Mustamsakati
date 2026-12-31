// Local, full-input-resolution border estimation. Coordinates of the scan
// are merely a starting point. Fit the visible straight part of each side,
// then intersect the lines so covered or rounded corners need no direct hit.
use crate::geometry::{valid, Point, Quad, FULL};
use image::RgbImage;

#[derive(Clone, Copy)]
struct Line {
    normal: Point,
    rho: f64,
    strength: f64,
}
impl Line {
    fn meet(self, rhs: Line) -> Option<Point> {
        let [a, b] = self.normal;
        let [c, d] = rhs.normal;
        let det = a * d - b * c;
        if det.abs() < 0.28 {
            return None;
        }
        Some([
            (self.rho * d - b * rhs.rho) / det,
            (a * rhs.rho - self.rho * c) / det,
        ])
    }
}
#[derive(Clone, Copy)]
struct Hit {
    t: f64,
    offset: f64,
    weight: f64,
}
fn sample(im: &RgbImage, x: f64, y: f64) -> [f32; 3] {
    let x = x.clamp(0., (im.width() - 1) as f64);
    let y = y.clamp(0., (im.height() - 1) as f64);
    let (ix, iy) = (x as u32, y as u32);
    let (jx, jy) = ((ix + 1).min(im.width() - 1), (iy + 1).min(im.height() - 1));
    let (a, b) = (x.fract() as f32, y.fract() as f32);
    let p = im.get_pixel(ix, iy);
    let q = im.get_pixel(jx, iy);
    let r = im.get_pixel(ix, jy);
    let s = im.get_pixel(jx, jy);
    [0, 1, 2].map(|i| {
        (p[i] as f32 * (1. - a) + q[i] as f32 * a) * (1. - b)
            + (r[i] as f32 * (1. - a) + s[i] as f32 * a) * b
    })
}
// Reward a persistent step. A narrow rule or a letter generally reverses
// contrast on the second side of the stroke.
fn response(row: &[[f32; 3]], i: usize) -> f64 {
    let mut dot = 0.;
    let mut short = 0.;
    let mut long = 0.;
    for k in 0..3 {
        let a = row[i + 1][k] - row[i - 1][k];
        let b = row[i + 3][k] - row[i - 3][k];
        dot += a * b;
        short += a * a;
        long += b * b;
    }
    if dot <= 0. || short < 65. || long < 160. {
        return 0.;
    }
    let agreement = dot / (short * long).sqrt().max(1.);
    ((short.sqrt() * 0.73 + long.sqrt().min(short.sqrt() * 2.4) * 0.27) * agreement * 0.57735)
        as f64
}

fn fit(im: &RgbImage, a: Point, b: Point, radius: i32) -> Line {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy).max(0.1);
    let (tx, ty) = (dx / length, dy / length);
    let (nx, ny) = (-ty, tx);
    let (cx, cy) = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5);
    let original = Line {
        normal: [nx, ny],
        rho: nx * cx + ny * cy,
        strength: 0.,
    };
    let n = ((length / 9.).round() as usize).clamp(28, 64);
    let mut hits = Vec::with_capacity(n);
    let margin = radius + 4;
    let count = 2 * margin as usize + 1;
    let mut row = vec![[0f32; 3]; count];
    let mut peak = vec![0f64; count];
    for j in 0..n {
        let t = 0.89 * ((j as f64 + 0.5) / n as f64 - 0.5);
        let (x, y) = (cx + t * dx, cy + t * dy);
        for (i, p) in row.iter_mut().enumerate() {
            let off = (i as i32 - margin) as f64;
            *p = sample(im, x + nx * off, y + ny * off);
        }
        let mut best = 0.;
        let mut index = 0;
        for i in 3..count - 3 {
            peak[i] = response(&row, i);
            let d = (i as f64 - margin as f64).abs() / radius as f64;
            let quality = peak[i].min(115.) / (1. + 1.65 * d * d);
            if d <= 1. && quality > best {
                best = quality;
                index = i;
            }
        }
        if best < 6. {
            continue;
        }
        let (l, m, r) = (peak[index - 1], peak[index], peak[index + 1]);
        let shift = (0.5 * (r - l) / (2. * m - l - r).max(0.01)).clamp(-0.5, 0.5);
        let z = index as f64 - margin as f64 + shift;
        hits.push(Hit {
            t,
            offset: z,
            weight: (m / 38.).clamp(0.18, 1.),
        });
    }
    if hits.len() * 3 < n {
        return original;
    }
    // Deterministic sample consensus, followed by robust weighted regression.
    // A long shadow, a thumb or the bottom decoration cannot steer the fit
    // unless the same line is supported across the span of the card.
    let mut best = 0.;
    let (mut intercept, mut slope) = (0., 0.);
    let tolerance = (1.25 + length / 1600.).min(2.5);
    for a in hits.iter().step_by(2) {
        for b in hits.iter().rev().step_by(2) {
            if b.t - a.t < 0.27 {
                break;
            }
            let s = (b.offset - a.offset) / (b.t - a.t);
            let d = a.offset - a.t * s;
            if d.abs() + s.abs() * 0.5 > radius as f64 * 1.7 {
                continue;
            }
            let score = hits
                .iter()
                .map(|p| {
                    let e = (p.offset - p.t * s - d).abs() / tolerance;
                    p.weight * (1. - e * e * 0.5).max(0.)
                })
                .sum::<f64>();
            if score > best {
                best = score;
                intercept = d;
                slope = s;
            }
        }
    }
    let mut strength = 0.;
    for band in [2.0, 1.2, 0.95] {
        let (mut w, mut x, mut y, mut xx, mut xy) = (0., 0., 0., 0., 0.);
        let mut used = 0;
        for hit in &hits {
            let e = (hit.offset - intercept - hit.t * slope) / (band * tolerance);
            if e.abs() >= 1. {
                continue;
            }
            let weight = hit.weight * (1. - e * e);
            used += 1;
            w += weight;
            x += weight * hit.t;
            y += weight * hit.offset;
            xx += weight * hit.t * hit.t;
            xy += weight * hit.t * hit.offset;
        }
        let det = w * xx - x * x;
        if used * 100 < n * 32 || w < 0.12 * n as f64 || det < 0.013 * w * w {
            return original;
        }
        slope = (w * xy - x * y) / det;
        intercept = (y - slope * x) / w;
        strength = (w * 0.55 + used as f64 * 0.45) / n as f64;
    }
    let normal = [nx - slope * tx / length, ny - slope * ty / length];
    Line {
        normal,
        rho: normal[0] * cx + normal[1] * cy + intercept,
        strength,
    }
}
pub struct Fit {
    pub quad: Quad,
    pub support: [f64; 4],
}
impl Fit {
    pub fn confidence(&self) -> f64 {
        self.support.iter().sum::<f64>() * 0.17 + 0.32 * self.support.into_iter().fold(1., f64::min)
    }
}
pub fn align(im: &RgbImage, q: Quad, reach: f64) -> Fit {
    let unsupported = Fit {
        quad: q,
        support: [0.; 4],
    };
    if im.width() < 16 || im.height() < 16 || !valid(&q) {
        return unsupported;
    }
    let w = (im.width() - 1) as f64;
    let h = (im.height() - 1) as f64;
    let p = q.map(|[x, y]| [x * w, y * h]);
    let radius = (w.min(h) * reach).round().clamp(4., 40.) as i32;
    let lines = [0, 1, 2, 3].map(|i| fit(im, p[i], p[(i + 1) % 4], radius));
    let mut out = q;
    for i in 0..4 {
        let (a, b) = (lines[(i + 3) % 4], lines[i]);
        if let Some([x, y]) = a.meet(b) {
            if (p[i][0] - x).hypot(p[i][1] - y) <= radius as f64 * 1.9
                && x >= -0.5
                && y >= -0.5
                && x <= w + 0.5
                && y <= h + 0.5
            {
                out[i] = [(x / w).clamp(0., 1.), (y / h).clamp(0., 1.)];
            }
        }
    }
    if !valid(&out) {
        return unsupported;
    }
    Fit {
        quad: out,
        support: lines.map(|l| l.strength),
    }
}

// Snap only the released handle. Never replace the other manually chosen corners.
pub fn snap(im: &RgbImage, q: Quad, handle: usize) -> Quad {
    if handle >= 8 || q == FULL {
        return q;
    }
    let fit = align(im, q, 0.023);
    let i = handle % 4;
    let mut out = q;
    if handle < 4 {
        if fit.support[i].min(fit.support[(i + 3) % 4]) < 0.36 {
            return q;
        }
        out[i] = fit.quad[i];
    } else {
        if fit.support[i] < 0.36 {
            return q;
        }
        let old = crate::geometry::handle(q, handle);
        let new = crate::geometry::handle(fit.quad, handle);
        out = crate::geometry::drag(
            q,
            handle,
            new[0] - old[0],
            new[1] - old[1],
            im.width() as f64 / im.height() as f64,
        );
    }
    if valid(&out) {
        out
    } else {
        q
    }
}

// Offset all four lines by the same image-space distance. Intersecting the
// shifted lines preserves the slope of each individual side under perspective.
pub fn margin(q: Quad, aspect: f64, widen: bool) -> Quad {
    if !valid(&q) || !aspect.is_finite() || aspect <= 0. {
        return q;
    }
    let p = q.map(|[x, y]| [x * aspect, y]);
    let lengths = [0, 1, 2, 3].map(|i| {
        let [a, b] = p[(i + 1) % 4];
        (a - p[i][0]).hypot(b - p[i][1])
    });
    let delta =
        lengths.into_iter().fold(f64::INFINITY, f64::min) * if widen { -0.009 } else { 0.009 };
    let lines = [0, 1, 2, 3].map(|i| {
        let [x, y] = p[i];
        let [u, v] = p[(i + 1) % 4];
        let normal = [(y - v) / lengths[i], (u - x) / lengths[i]];
        Line {
            normal,
            rho: normal[0] * x + normal[1] * y + delta,
            strength: 1.,
        }
    });
    let mut dest = q;
    for i in 0..4 {
        let Some([x, y]) = lines[(i + 3) % 4].meet(lines[i]) else {
            return q;
        };
        dest[i] = [x / aspect, y];
    }
    if valid(&dest) {
        dest
    } else {
        q
    }
}
