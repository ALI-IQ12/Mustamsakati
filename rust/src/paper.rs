// Large sheets can touch the sensor border. Recover the four outside lines
// independently from many scan lines. Extrapolate only within the photograph.
// Reject internal text boxes unless the surrounding material really changes.
use crate::geometry::{valid, Quad};

#[derive(Clone, Copy)]
struct Line {
    slope: f64,
    intercept: f64,
}
fn estimate(samples: &[(f64, f64)], extent: f64) -> Option<Line> {
    if samples.len() < 14 {
        return None;
    }
    let tol = (extent * 0.007).max(1.6);
    let mut best = 0.;
    let mut line = Line {
        slope: 0.,
        intercept: 0.,
    };
    for (i, &(x, y)) in samples.iter().enumerate().step_by(3) {
        for &(u, v) in samples.iter().skip(i + 9).step_by(3) {
            let k = (v - y) / (u - x);
            if k.abs() > 0.53 {
                continue;
            }
            let b = y - k * x;
            let score = samples
                .iter()
                .map(|&(x, y)| (1. - ((y - k * x - b) / tol).powi(2)).max(0.))
                .sum::<f64>();
            if score > best {
                best = score;
                line = Line {
                    slope: k,
                    intercept: b,
                };
            }
        }
    }
    if best < 0.30 * samples.len() as f64 {
        return None;
    }
    for scale in [1.6, 1.] {
        let (mut sx, mut sy, mut xy, mut xx, mut n) = (0., 0., 0., 0., 0.);
        for &(x, y) in samples {
            if (y - line.intercept - x * line.slope).abs() > tol * scale {
                continue;
            }
            sx += x;
            sy += y;
            xy += x * y;
            xx += x * x;
            n += 1.;
        }
        let det = n * xx - sx * sx;
        if n < 10. || det <= 1. {
            return None;
        }
        line.slope = (n * xy - sx * sy) / det;
        line.intercept = (sy - line.slope * sx) / n;
    }
    Some(line)
}
fn sides(g: &[u8], w: usize, h: usize, vertical: bool, threshold: u8) -> Option<[Line; 2]> {
    let (across, along) = if vertical { (h, w) } else { (w, h) };
    let mut first = Vec::new();
    let mut last = Vec::new();
    let minimum = (across / 30).max(5);
    for i in 0..80 {
        let t = along * (i * 2 + 1) / 160;
        let mut start = across;
        let mut end = 0;
        let mut run = 0;
        let mut count = 0;
        for j in 0..across {
            let pixel = if vertical { g[j * w + t] } else { g[t * w + j] };
            if pixel < threshold {
                run = 0;
                continue;
            }
            run += 1;
            count += 1;
            if run >= minimum {
                start = start.min(j + 1 - run);
                end = j;
            }
        }
        if end <= start || end - start < across / 3 || count * 2 < end - start {
            continue;
        }
        first.push((t as f64, start as f64 - 0.5));
        last.push((t as f64, end as f64 + 0.5));
    }
    Some([
        estimate(&first, across as f64)?,
        estimate(&last, across as f64)?,
    ])
}

pub fn proposals(g: &[u8], w: usize, h: usize, submit: &mut impl FnMut(f64, Quad)) {
    let (sw, sh) = ((w - 1) as f64, (h - 1) as f64);
    let mut hist = [0usize; 256];
    for &pixel in g {
        hist[pixel as usize] += 1;
    }
    let quantile = |pct: usize| {
        let mut acc = 0;
        hist.iter()
            .position(|&n| {
                acc += n;
                acc * 100 >= pct * g.len()
            })
            .unwrap_or(255) as f64
    };
    let (lo, hi) = (quantile(7), quantile(94));
    if hi < 125. || hi - lo < 21. {
        return;
    }
    for t in [0.58, 0.76, 0.40, 0.88] {
        let cut = (lo + (hi - lo) * t) as u8;
        let Some([left, right]) = sides(g, w, h, false, cut) else {
            continue;
        };
        let Some([top, bottom]) = sides(g, w, h, true, cut) else {
            continue;
        };
        let cross = |a: Line, b: Line| {
            let x = (a.intercept + a.slope * b.intercept) / (1. - a.slope * b.slope);
            let y = b.intercept + b.slope * x;
            [(x / sw).clamp(0., 1.), (y / sh).clamp(0., 1.)]
        };
        let q = [
            cross(left, top),
            cross(right, top),
            cross(right, bottom),
            cross(left, bottom),
        ];
        let area = crate::surface::area(q);
        if !valid(&q) || !(0.16..0.96).contains(&area) {
            continue;
        }
        let mut support = [0.; 4];
        let mut clipped = [0; 4];
        let mut continuation = 0.;
        for i in 0..4 {
            let [x, y] = q[i];
            let [u, v] = q[(i + 1) % 4];
            let (dx, dy) = ((u - x) * sw, (v - y) * sh);
            let length = dx.hypot(dy);
            let step = sw.min(sh) * 0.017;
            let at = |t: f64, d: f64| {
                let a = ((x + (u - x) * t) * sw - d * step * dy / length).round();
                let b = ((y + (v - y) * t) * sh + d * step * dx / length).round();
                if a < 0. || b < 0. || a > sw || b > sh {
                    return None;
                }
                Some(g[b as usize * w + a as usize] as f64)
            };
            // A lighting boundary can divide a real sheet into two equally
            // sharp rectangles. Penalize it only when the same signed step
            // persists past BOTH ends. Never extrapolate outside the photo.
            let extension = |t: f64| match (at(t, 1.), at(t, -1.)) {
                (Some(a), Some(b)) => ((a - b - 9.) / 35.).clamp(0., 1.),
                _ => 0.,
            };
            for d in [0.06, 0.10, 0.14] {
                continuation += extension(-d).min(extension(1. + d)) / 3.;
            }
            for j in 1..=28 {
                let t = j as f64 / 29.;
                let sample = |d: f64| at(t, d);
                let inside = sample(1.).unwrap_or(0.).max(sample(1.7).unwrap_or(0.));
                if inside < (cut as f64 - 16.) {
                    continue;
                }
                if let Some(outside) = sample(-1.).or_else(|| sample(-0.45)) {
                    support[i] += ((inside - outside - 6.) / 37.).clamp(0., 1.) / 28.;
                } else {
                    clipped[i] += 1;
                }
            }
        }
        let missing = clipped.iter().filter(|&&n| n >= 11).count();
        if missing > 2 || (missing > 0 && area < 0.38) {
            continue;
        }
        let mut total = 0.;
        let mut weak = 1f64;
        for k in 0..4 {
            let score = support[k] + 0.85 * clipped[k] as f64 / 28.;
            total += score * 0.25;
            weak = weak.min(score);
        }
        if weak < 0.39 || total < 0.69 {
            continue;
        }
        submit(
            0.41 + total * 0.32 + weak * 0.14 + 0.22 * area.sqrt() - 0.23 * continuation,
            q,
        );
    }
}
