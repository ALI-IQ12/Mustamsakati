// Coordinates are relative to the EXIF-corrected, unrotated original.
use crate::{enhance::lum, model::probability};
use image::{Rgb, RgbImage};
pub type Point = [f64; 2];
pub type Quad = [Point; 4];
pub const FULL: Quad = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn valid(p: &Quad) -> bool {
    (0..4).all(|i| {
        let ([x, y], [a, b], [u, v]) = (p[i], p[(i + 1) % 4], p[(i + 2) % 4]);
        (0.0..=1.).contains(&x)
            && (0.0..=1.).contains(&y)
            && (a - x) * (v - b) - (b - y) * (u - a) > 0.008
    })
}
fn rank(p: &Quad, gray: &[u8], w: usize, h: usize, ratio: f64) -> f64 {
    let at = |x: f64, y: f64| {
        gray[(y.round() as usize).min(h - 1) * w + (x.round() as usize).min(w - 1)] as f64
    };
    let len = [0, 1, 2, 3].map(|i| dist(p[i], p[(i + 1) % 4]).max(0.1));
    let shape = (len[0] + len[2]) / (len[1] + len[3]);
    let dev = (shape.max(1. / shape) / ratio).ln().abs();
    let mut area = 0.;
    let mut angle = 0.;
    let mut matches = 0.;
    let mut weak = 1f64;
    let (mut edge, mut inside, mut outside, mut outer) = (0., 0., 0., 0.);
    let mut continuation = 0.;
    let mut polarity = 0.;
    let mut centered = 0.;
    let step = (w.min(h) as f64 * 0.009).clamp(2., 4.);
    for i in 0..4 {
        let ([x, y], [a, b], [u, v]) = (p[i], p[(i + 1) % 4], p[(i + 2) % 4]);
        area += x * b - y * a;
        let (dx, dy) = (a - x, b - y);
        let mut support = 0.;
        let mut signed = 0.;
        angle += ((u - a) * dx + (v - b) * dy).abs() / (len[i] * len[(i + 1) % 4]) / 4.;
        for k in 1..=24 {
            let probe = |d: f64| {
                at(
                    x + dx * k as f64 / 25. - dy * d * step / len[i],
                    y + dy * k as f64 / 25. + dx * d * step / len[i],
                )
            };
            let di = (probe(1.2) - probe(-1.2)).abs();
            let thin = (probe(1.25 / step) - probe(-1.25 / step)).abs();
            centered += ((thin - 3.).max(0.) / (di - 3.).max(13.)).min(1.) / 96.;
            let wide = probe(2.5) - probe(-2.5);
            signed += (wide / 20.).clamp(-1., 1.) / 24.;
            support += (0.55 * (di / 21.).min(1.) + 0.45 * (wide.abs() / 21.).min(1.)) / 24.;
            edge += (di / 85.).min(1.) / 96.;
            inside += ((probe(2.) - probe(5.)).abs() / 45.).min(1.) / 96.;
            outside += ((probe(-2.) - probe(-5.)).abs() / 45.).min(1.) / 96.;
            let mut last = probe(-3.);
            let mut diff = 0f64;
            for j in (5..40).step_by(3) {
                let z = probe(-(j as f64));
                diff = diff.max((last - z).abs());
                last = z;
            }
            outer += (diff / 45.).min(1.) / 96.;
        }
        if support < 0.29 || angle > 0.50 {
            return -1.;
        }
        // A lighting seam or desk stripe continues beyond *both* corners.
        // Defer to a complete perimeter before trusting a high-contrast half.
        let extension = |t: f64| {
            let side = |d: f64| {
                at(
                    x + dx * t - dy * d * step / len[i],
                    y + dy * t + dx * d * step / len[i],
                )
            };
            ((side(1.8) - side(-1.8)) * signed.signum() / 30.).clamp(0., 1.)
        };
        let mut beyond = 0.;
        for k in [0.055, 0.085, 0.115] {
            beyond += extension(-k).min(extension(1. + k)) / 3.;
        }
        continuation += beyond * signed.abs();
        polarity += signed.abs() / 4.;
        matches += support / 4.;
        weak = weak.min(support);
    }
    area /= 2. * (w * h) as f64;
    if !(0.035..0.96).contains(&area)
        || matches < 0.51
        || weak < 0.29
        || angle > 0.50
        || polarity < 0.34
    {
        return -1.;
    }
    let ml = probability([
        area, dev, angle, matches, weak, edge, inside, outside, outer,
    ]);
    let aspect_cost = if ratio > 1.5 {
        0.52 * (dev - 0.065).max(0.).min(0.7)
    } else {
        0.12 * dev
    };
    0.06 * ml
        + 0.20 * area.sqrt()
        + 0.30 * matches
        + 0.215 * weak
        + 0.155 * polarity
        + 0.16 * centered
        - 0.17 * continuation
        - aspect_cost
        - 0.16 * angle
}
// Test bright and dark connected components at several thresholds. Keep the full
// original if the evidence for a four-sided boundary is weak.
pub fn detect(im: &RgbImage, card: bool) -> Quad {
    proposals(im, card).into_iter().next().unwrap_or(FULL)
}
// Use the histogram of this frame rather than fixed luminance cutoffs.
fn levels(gray: &[u8]) -> Vec<u8> {
    let mut hist = [0u64; 256];
    for &v in gray {
        hist[v as usize] += 1;
    }
    let n = gray.len() as u64;
    let total: u64 = hist.iter().enumerate().map(|(i, &v)| i as u64 * v).sum();
    let (mut sum, mut count, mut best, mut t) = (0u64, 0u64, 0f64, 0u8);
    for (i, &v) in hist.iter().enumerate() {
        sum += i as u64 * v;
        count += v;
        if count == 0 || count == n {
            continue;
        }
        let d = sum as f64 / count as f64 - (total - sum) as f64 / (n - count) as f64;
        let score = d * d * count as f64 * (n - count) as f64;
        if score > best {
            best = score;
            t = i as u8;
        }
    }
    let pct = |p| {
        let mut x = 0u64;
        hist.iter()
            .position(|&v| {
                x += v;
                x * 100 >= n * p
            })
            .unwrap_or(255) as u8
    };
    let (lo, hi) = (pct(3u64), pct(97u64));
    if hi.saturating_sub(lo) < 7 {
        return vec![];
    }
    let mut out = vec![t];
    for u in [
        hi - (hi - lo) / 5,
        lo + (hi - lo) / 2,
        pct(31),
        pct(71),
        lo + (hi - lo) / 5,
    ] {
        if out.iter().all(|&k| u.abs_diff(k) > 6) && u < hi {
            out.push(u);
        }
    }
    out
}
struct Plane<'a> {
    g: &'a [u8],
    w: usize,
    h: usize,
    ratio: f64,
}
impl Plane<'_> {
    fn consider(&self, q: Quad, choices: &mut Vec<(f64, Quad)>) {
        let Self { g, w, h, ratio } = *self;
        let norm = |q: Quad| q.map(|[x, y]| [x / (w - 1) as f64, y / (h - 1) as f64]);
        if q.iter()
            .any(|&[x, y]| x < 0.75 || y < 0.75 || x > w as f64 - 1.75 || y > h as f64 - 1.75)
            || !valid(&norm(q))
        {
            return;
        }
        if (0..4).any(|i| dist(q[i], q[(i + 1) % 4]) < w.min(h) as f64 * 0.10) {
            return;
        }
        let score = rank(&q, g, w, h, ratio);
        if score < 0.33 {
            return;
        }
        let fit = refine(q, g, w, h);
        let rescored = rank(&fit, g, w, h, ratio);
        let (score, q) = if rescored + 0.015 >= score && valid(&norm(fit)) {
            (rescored, fit)
        } else {
            (score, q)
        };
        if score > 0.52 {
            choices.push((score, norm(q)))
        }
    }

    fn components(&self, mask: &[u8], thresholds: &[u8], choices: &mut Vec<(f64, Quad)>) {
        let (w, h) = (self.w, self.h);
        // Flood horizontal runs. Mark each run once, including its entire
        // width in the hull. Stack size tracks the frontier, not all pixels.
        let mut stack = Vec::with_capacity(w * 2);
        let mut state = vec![0u8; w * h];
        let mut rows = vec![(w, 0usize); h];
        for &threshold in thresholds {
            for (dest, &value) in state.iter_mut().zip(mask) {
                *dest = u8::from(value > threshold);
            }
            for start in 0..state.len() {
                let label = state[start];
                if label > 1 {
                    continue;
                }
                let mut count = 0;
                let mut frame = 0;
                let (mut top, mut bottom) = (h, 0);
                stack.push(start);
                while let Some(i) = stack.pop() {
                    if state[i] != label {
                        continue;
                    }
                    let y = i / w;
                    let (mut l, mut r) = (i % w, i % w);
                    let base = y * w;
                    while l > 0 && state[base + l - 1] == label {
                        l -= 1;
                    }
                    while r + 1 < w && state[base + r + 1] == label {
                        r += 1;
                    }
                    state[base + l..=base + r].fill(2);
                    count += r + 1 - l;
                    frame += if y == 0 || y + 1 == h {
                        r + 1 - l
                    } else {
                        (l == 0) as usize + (r + 1 == w) as usize
                    };
                    top = top.min(y);
                    bottom = bottom.max(y);
                    rows[y].0 = rows[y].0.min(l);
                    rows[y].1 = rows[y].1.max(r);
                    for row in [y.wrapping_sub(1), y + 1] {
                        if row >= h {
                            continue;
                        }
                        let mut run = false;
                        for (j, &v) in state[row * w + l..=row * w + r].iter().enumerate() {
                            if v == label && !run {
                                stack.push(row * w + l + j);
                            }
                            run = v == label;
                        }
                    }
                }
                if frame <= 4 && count >= w * h / 130 && count <= w * h * 96 / 100 {
                    if let Some(q) = crate::borders::hull(&rows, w) {
                        self.consider(q, choices);
                    }
                }
                rows[top..=bottom].fill((w, 0));
            }
            if choices
                .iter()
                .any(|&(score, q)| score > 0.965 && crate::surface::area(q) < 0.50)
            {
                break;
            }
        }
    }
    // Adaptive threshold fallback for a page with a gradual brightness ramp.
    // Use local statistics to generate candidates, original pixels to verify them.
    fn local_contrast(&self) -> Vec<u8> {
        let Self { w, h, g, .. } = *self;
        let stride = w + 1;
        let mut sum = vec![0u32; stride * (h + 1)];
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                row += g[y * w + x] as u32;
                sum[(y + 1) * stride + x + 1] = sum[y * stride + x + 1] + row;
            }
        }
        let radius = (w.min(h) / 20).clamp(7, 23);
        g.iter()
            .enumerate()
            .map(|(i, &v)| {
                let (x, y) = (i % w, i / w);
                let (l, r) = (x.saturating_sub(radius), (x + radius + 1).min(w));
                let (t, b) = (y.saturating_sub(radius), (y + radius + 1).min(h));
                let area = sum[b * stride + r] + sum[t * stride + l]
                    - sum[t * stride + r]
                    - sum[b * stride + l];
                let mean = area / ((r - l) * (b - t)) as u32;
                (128 + v as i32 - mean as i32).clamp(0, 255) as u8
            })
            .collect()
    }
    fn search(&self, fast: bool, choices: &mut Vec<(f64, Quad)>) {
        let Self { g, w, h, .. } = *self;
        let mut cuts = levels(g);
        if cuts.is_empty() {
            return;
        }
        cuts.truncate(if fast { 3 } else { 5 });
        self.components(g, &cuts, choices);
        if choices
            .iter()
            .any(|&(score, q)| score > 0.90 && crate::surface::area(q) < 0.50)
        {
            return;
        }
        // Dilation bridges short interruptions around shadows and rounded edges.
        let mut edge = vec![0u8; w * h];
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let i = y * w + x;
                let d = g[i + 1]
                    .abs_diff(g[i - 1])
                    .saturating_add(g[i + w].abs_diff(g[i - w]));
                if d >= 16 {
                    for j in [i - w, i, i + w] {
                        for v in &mut edge[j - 1..=j + 1] {
                            *v = (*v).max(d);
                        }
                    }
                }
            }
        }
        self.components(&edge, if fast { &[15] } else { &[15, 38] }, choices);
        if !choices.iter().any(|&(score, _)| score > 0.90) {
            crate::borders::lines(g, w, h, fast, |q| self.consider(q, choices));
        }
        if !fast && !choices.iter().any(|&(score, _)| score > 0.74) {
            self.components(&self.local_contrast(), &[122, 133], choices);
        }
    }
}
// Fit each edge to actual gradients. Intersections are accepted only close to
// the coarse corners. Median rejection keeps stray text out of the fit.
fn refine(q: Quad, g: &[u8], w: usize, h: usize) -> Quad {
    let mut lines = [[0.; 3]; 4];
    for i in 0..4 {
        let ([x, y], [u, v]) = (q[i], q[(i + 1) % 4]);
        let len = (u - x).hypot(v - y).max(1.);
        let (tx, ty) = ((u - x) / len, (v - y) / len);
        let (nx, ny) = (-ty, tx);
        let range = (len * 0.038).clamp(3., 12.) as i32;
        let mut hits = Vec::new();
        for j in 2..30 {
            let t = j as f64 / 31.;
            let at = |off: f64| {
                let a = (x + (u - x) * t + off * nx)
                    .round()
                    .clamp(0., (w - 1) as f64) as usize;
                let b = (y + (v - y) * t + off * ny)
                    .round()
                    .clamp(0., (h - 1) as f64) as usize;
                g[b * w + a] as f64
            };
            let mut best = (6., 0.);
            for k in -range..=range {
                let offset = k as f64;
                let f = (at(offset + 1.) - at(offset - 1.)).abs() / (1. + 0.10 * offset.abs());
                if f > best.0 {
                    best = (f, offset);
                }
            }
            if best.0 > 6. {
                let mut z = 0.;
                let mut mass = 0.;
                for k in -2..=2 {
                    let offset = best.1 + k as f64;
                    let f = (at(offset + 0.5) - at(offset - 0.5)).abs().powi(2);
                    mass += f;
                    z += f * offset;
                }
                hits.push((t, if mass > 1. { z / mass } else { best.1 }));
            }
        }
        let (mut offset, mut slope) = (0., 0.);
        if hits.len() >= 16 {
            hits.sort_by(|a, b| a.1.total_cmp(&b.1));
            let middle = hits[hits.len() / 2].1;
            let (mut a, mut b, mut c, mut d, mut n) = (0., 0., 0., 0., 0.);
            for (t, z) in hits {
                if (z - middle).abs() > 3.5 {
                    continue;
                }
                n += 1.;
                a += t;
                b += z;
                c += t * t;
                d += t * z;
            }
            if n >= 12. && n * c - a * a > 1. {
                slope = (n * d - a * b) / (n * c - a * a);
                offset = (b - slope * a) / n;
            }
        }
        let (a, b) = (nx - slope * tx / len, ny - slope * ty / len);
        lines[i] = [a, b, a * x + b * y + offset];
    }
    let mut result = q;
    for i in 0..4 {
        let [a, b, c] = lines[(i + 3) % 4];
        let [d, e, f] = lines[i];
        let det = a * e - d * b;
        if det.abs() < 0.25 {
            continue;
        }
        let point = [
            ((c * e - b * f) / det).clamp(0., (w - 1) as f64),
            ((a * f - c * d) / det).clamp(0., (h - 1) as f64),
        ];
        if dist(point, q[i]) < w.min(h) as f64 * 0.051 {
            result[i] = point;
        }
    }
    result
}
pub fn proposals(im: &RgbImage, card: bool) -> Vec<Quad> {
    let mut choices = scan(im, card, false);
    let first = choices.first().copied().unwrap_or(FULL);
    let (rim, close) = crate::outer::trim(im);
    if close {
        // Keep the other results available as manual alternatives.
        choices.retain(|&q| q != rim);
        choices.insert(0, rim);
        return choices;
    }
    if crate::outer::cuts_content(im, first) {
        choices.retain(|&q| !crate::outer::cuts_content(im, q));
        choices.insert(0, rim);
    } else if !card && (first == FULL || crate::surface::area(first) < 0.38) {
        if let Some(q) = crate::outer::recover(im, first) {
            choices.insert(0, q);
        }
    }
    if choices.is_empty() {
        let safe = rim;
        if safe != FULL {
            choices.push(safe);
        }
    } else if crate::surface::area(choices[0]) > 0.76 {
        // A confident detector may still clamp one end of a side to the
        // sensor edge. Only adjust those ends with independent rim evidence.
        let safe = rim;
        let mut q = choices[0];
        for i in 0..4 {
            for c in 0..2 {
                if (q[i][c] - FULL[i][c]).abs() < 0.005 && (safe[i][c] - FULL[i][c]).abs() > 0.002 {
                    q[i][c] = safe[i][c];
                }
            }
        }
        if valid(&q) {
            choices[0] = q;
        }
    }
    choices
}
pub fn viewfinder(im: &RgbImage, card: bool) -> Quad {
    let choice = scan(im, card, true).first().copied().unwrap_or_else(|| {
        if im.width().max(im.height()) > 320 {
            detect(im, card)
        } else {
            FULL
        }
    });
    if crate::outer::cuts_content(im, choice) {
        FULL
    } else {
        choice
    }
}
fn scan(im: &RgbImage, card: bool, fast: bool) -> Vec<Quad> {
    let (iw, ih) = im.dimensions();
    let scale = ((if fast { 320. } else { 600. }) / iw.max(ih) as f64).min(1.);
    let (w, h) = (
        (iw as f64 * scale).round() as usize,
        (ih as f64 * scale).round() as usize,
    );
    if w < 30 || h < 30 {
        return vec![];
    }
    let sm = image::imageops::thumbnail(im, w as u32, h as u32);
    let gray: Vec<_> = sm.pixels().map(lum).collect();
    let mut choices = Vec::new();
    let ratio = if card {
        1.586
    } else {
        std::f64::consts::SQRT_2
    };
    Plane {
        g: &gray,
        w,
        h,
        ratio,
    }
    .search(fast, &mut choices);
    if !card {
        crate::paper::proposals(&gray, w, h, &mut |score, q| choices.push((score, q)));
    }
    let weak_or_large = !choices
        .iter()
        .any(|&(score, q)| score > 0.87 && crate::surface::area(q) < 0.5);
    if weak_or_large {
        if let Some(field) = crate::surface::contrast(&sm) {
            let surface = Plane {
                g: &field,
                w,
                h,
                ratio,
            };
            surface.components(
                &field,
                if fast { &[20] } else { &[15, 30, 8] },
                &mut choices,
            );
            if !fast
                && !choices
                    .iter()
                    .any(|&(s, q)| s > 0.85 && crate::surface::area(q) < 0.5)
            {
                crate::borders::lines(&field, w, h, false, |q| surface.consider(q, &mut choices));
            }
        }
    }
    if !choices.iter().any(|&(score, _)| score > 0.83) {
        for c in [0, 2] {
            let chan: Vec<_> = sm
                .pixels()
                .map(|p| (128i16 + p[c] as i16 - p[1] as i16).clamp(0, 255) as u8)
                .collect();
            Plane {
                g: &chan,
                w,
                h,
                ratio,
            }
            .search(fast, &mut choices);
            if choices.iter().any(|&(score, _)| score > 0.83) {
                break;
            }
        }
    }
    choices.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Select a small set of different boundaries before any input-resolution
    // work. Near-identical threshold hits shouldn't occupy the alternatives.
    let mut distinct: Vec<(f64, Quad)> = vec![];
    for (score, q) in choices {
        if distinct.iter().any(|(_, r)| similar(q, *r, 0.013)) {
            continue;
        }

        distinct.push((score, q));
        if distinct.len() == 10 {
            break;
        }
    }
    let mut ranked = Vec::new();
    for (base, q) in distinct {
        if fast && crate::surface::area(q) < 0.5 && ranked.is_empty() {
            return vec![q];
        }
        if fast && ranked.len() >= 4 {
            break;
        }

        let fit = crate::precision::align(im, q, 0.018);
        let evidence = fit.confidence();
        let p = if evidence > 0.29 { fit.quad } else { q };
        ranked.push((base + 0.29 * evidence, p, evidence));
    }
    crate::surface::distinguish(&sm, &mut ranked, ratio);
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out = Vec::new();
    if let Some(&(best, _, _)) = ranked.first() {
        for (score, q, _) in ranked {
            if score < best - 0.32 {
                break;
            }
            if !out.iter().any(|&r| similar(r, q, 0.038)) {
                out.push(q);
            }
        }
    }
    out
}
fn similar(a: Quad, b: Quad, tol: f64) -> bool {
    (0..4).any(|k| (0..4).map(|j| dist(a[j], b[(j + k) % 4])).sum::<f64>() < tol * 4.)
}
pub fn separate(im: &RgbImage) -> Vec<Quad> {
    let mut chosen: Vec<Quad> = vec![];
    let bounds = |q: &Quad| {
        q.iter().fold([1f64, 1., 0., 0.], |[l, t, r, b], &[x, y]| {
            [l.min(x), t.min(y), r.max(x), b.max(y)]
        })
    };
    let all = scan(im, true, false);
    for &q in &all {
        let [l, t, r, b] = bounds(&q);
        let contained = all
            .iter()
            .filter(|p| {
                let [x, y, u, v] = bounds(p);
                let share = (u - x) * (v - y) / ((r - l) * (b - t));
                (0.22..0.67).contains(&share)
                    && x >= l - 0.02
                    && y >= t - 0.02
                    && u <= r + 0.02
                    && v <= b + 0.02
            })
            .map(bounds)
            .collect::<Vec<_>>();
        if contained.iter().any(|&[x, y, u, v]| {
            contained
                .iter()
                .any(|&[a, b, c, d]| u < a || c < x || v < b || d < y)
        }) {
            continue;
        }
        if chosen.iter().all(|p| {
            let [u, v, w, z] = bounds(p);
            (r.min(w) - l.max(u)).max(0.) * (b.min(z) - t.max(v)).max(0.)
                < 0.15 * ((r - l) * (b - t)).min((w - u) * (z - v))
        }) {
            chosen.push(q);
        }
    }
    chosen.sort_by_key(|q| {
        let [x, y] = q[0];
        ((y * 8.) as i32, -(x * 100.) as i32)
    });
    chosen
}
// Inverse projective map with bilinear sampling, keeping slanted lines straight.
pub fn rectify(src: RgbImage, quad: Quad) -> RgbImage {
    warp(src, quad, None)
}
// Resample from the original in a single pass. A local min/max clamp around
// each cubic interpolation prevents ringing around thin handwriting.
pub fn warp(src: RgbImage, quad: Quad, export_limit: Option<u32>) -> RgbImage {
    warp_hd(src, quad, export_limit, 2.)
}
pub(crate) fn warp_hd(
    src: RgbImage,
    quad: Quad,
    export_limit: Option<u32>,
    ceiling: f64,
) -> RgbImage {
    if (quad == FULL && export_limit.is_none())
        || !valid(&quad)
        || src.width() < 2
        || src.height() < 2
    {
        return src;
    }
    let (sw, sh) = (src.width() - 1, src.height() - 1);
    let p = quad.map(|[x, y]| [x * sw as f64, y * sh as f64]);
    let w = dist(p[0], p[1])
        .max(dist(p[3], p[2]))
        .round()
        .clamp(2., 3600.) as u32;
    let h = dist(p[0], p[3])
        .max(dist(p[1], p[2]))
        .round()
        .clamp(2., 3600.) as u32;
    let (w, h) = if let Some(limit) = export_limit {
        let (w, h) = if quad == FULL {
            src.dimensions()
        } else {
            (w, h)
        };
        let factor = (limit as f64 / w.max(h) as f64).clamp(1., ceiling);
        (
            (w as f64 * factor).round() as u32,
            (h as f64 * factor).round() as u32,
        )
    } else {
        (w, h)
    };
    let [[x, y], [a, b], [c, d], [e, f]] = p;
    let (dx, dy) = (x - a + c - e, y - b + d - f);
    let det = (a - c) * (f - d) - (e - c) * (b - d);
    if det.abs() < 1e-6 {
        return src;
    }
    let g = (dx * (f - d) - (e - c) * dy) / det;
    let k = ((a - c) * dy - dx * (b - d)) / det;
    RgbImage::from_fn(w, h, |i, j| {
        let (u, v) = (i as f64 / (w - 1) as f64, j as f64 / (h - 1) as f64);
        let m = 1. + g * u + k * v;
        let q = ((x + ((1. + g) * a - x) * u + ((1. + k) * e - x) * v) / m).clamp(0., sw as f64);
        let r = ((y + ((1. + g) * b - y) * u + ((1. + k) * f - y) * v) / m).clamp(0., sh as f64);
        let (ix, iy) = (q as u32, r as u32);
        let (tx, ty) = (q.fract(), r.fract());
        if export_limit.is_some() {
            let cubic = |t: f32| {
                [
                    -0.5 * t * (1. - t) * (1. - t),
                    1. - 2.5 * t * t + 1.5 * t * t * t,
                    t * (0.5 + 2. * t - 1.5 * t * t),
                    -0.5 * t * t * (1. - t),
                ]
            };
            let wx = cubic(tx as f32);
            let wy = cubic(ty as f32);
            let cols = [ix.saturating_sub(1), ix, (ix + 1).min(sw), (ix + 2).min(sw)];
            let rows = [iy.saturating_sub(1), iy, (iy + 1).min(sh), (iy + 2).min(sh)];
            let mut v = [0f32; 3];
            let mut lo = [255u8; 3];
            let mut hi = [0u8; 3];
            for j in 0..4 {
                for i in 0..4 {
                    let p = src.get_pixel(cols[i], rows[j]).0;
                    let weight = wx[i] * wy[j];
                    for c in 0..3 {
                        v[c] += weight * p[c] as f32;
                        if (i == 1 || i == 2) && (j == 1 || j == 2) {
                            lo[c] = lo[c].min(p[c]);
                            hi[c] = hi[c].max(p[c]);
                        }
                    }
                }
            }
            return Rgb([0, 1, 2].map(|c| v[c].round().clamp(lo[c] as f32, hi[c] as f32) as u8));
        }
        let interp = |z, ch: usize| {
            src.get_pixel(ix, z)[ch] as f64 * (1. - tx)
                + src.get_pixel((ix + 1).min(sw), z)[ch] as f64 * tx
        };
        Rgb([0, 1, 2].map(|ch| {
            (interp(iy, ch) * (1. - ty) + interp((iy + 1).min(sh), ch) * ty).round() as u8
        }))
    })
}

// dx/dy are relative to the displayed image, not to the whole view. Keep the
// grab offset. Edge drags are projected in physical image space (non-square).
pub fn drag(q: Quad, handle: usize, mut dx: f64, mut dy: f64, aspect: f64) -> Quad {
    if handle >= 8
        || !valid(&q)
        || !dx.is_finite()
        || !dy.is_finite()
        || !aspect.is_finite()
        || aspect <= 0.
    {
        return q;
    }
    let i = handle % 4;
    let j = (i + 1) % 4;
    if handle >= 4 {
        let (nx, ny) = (q[i][1] - q[j][1], (q[j][0] - q[i][0]) * aspect);
        let f = (nx * dx * aspect + ny * dy) / (nx * nx + ny * ny);
        dx = nx * f / aspect;
        dy = ny * f;
    }
    let translate = |t: f64| {
        let mut p = q;
        for k in [i, j] {
            p[k] = [q[k][0] + t * dx, q[k][1] + t * dy];
            if handle < 4 {
                p[k] = p[k].map(|a| a.clamp(0., 1.));
                break;
            }
        }
        p
    };
    let dest = translate(1.);
    // Reserve a small margin above the validity threshold for Android float coordinates.
    let good = |p: &Quad| valid(p) && valid(&p.map(|pt| pt.map(|v| v as f32 as f64)));
    if good(&dest) {
        return dest;
    }
    let (mut a, mut b) = (0., 1.);
    for _ in 0..22 {
        let t = (a + b) * 0.5;
        if good(&translate(t)) {
            a = t;
        } else {
            b = t;
        }
    }
    translate(a)
}

pub fn handle(q: Quad, which: usize) -> Point {
    let i = which % 4;
    if which < 4 {
        q[i]
    } else {
        [0, 1].map(|k| (q[i][k] + q[(i + 1) % 4][k]) * 0.5)
    }
}
// Inspect original RGB across the chosen edge, independent of the plane that
// generated the proposal. Only flag a persistently unsupported side.
pub fn weak_side(im: &RgbImage, q: Quad) -> Option<usize> {
    if q == FULL || !valid(&q) || im.width() < 10 || im.height() < 10 {
        return None;
    }
    let (w, h) = ((im.width() - 1) as f64, (im.height() - 1) as f64);
    let p = q.map(|[u, v]| [u * w, v * h]);
    let radius = (w.min(h) * 0.009).clamp(2., 10.);
    let mut lowest = 0.58;
    let mut side = None;
    for i in 0..4 {
        let [x, y] = p[i];
        let [a, b] = p[(i + 1) % 4];
        let (dx, dy) = (a - x, b - y);
        let len = dx.hypot(dy);
        let mut hits = 0.;
        for k in 1..=32 {
            let t = k as f64 / 33.;
            let at = |s: f64| {
                let u = (x + dx * t - dy * s * radius / len).round().clamp(0., w);
                let v = (y + dy * t + dx * s * radius / len).round().clamp(0., h);
                im.get_pixel(u as u32, v as u32)
            };
            let gap = |s| {
                let (a, b) = (at(s), at(-s));
                (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap() as f64
            };
            hits += ((gap(0.85) + gap(1.7)) / 44.).min(1.) / 32.;
        }
        if hits < lowest {
            lowest = hits;
            side = Some(i);
        }
    }
    side
}

// Search inside a user-drawn rectangle. Padding gives the detector samples on
// both sides even if the user's stroke lands exactly on a document boundary.
// A failed search returns None: the caller can use the rectangle as drawn.
pub fn in_region(im: &RgbImage, rect: Quad, card: bool) -> Option<Quad> {
    if !valid(&rect) || im.width() < 32 || im.height() < 32 {
        return None;
    }
    let ([l, t], [r, b]) = (rect[0], rect[2]);
    if r - l < 0.02 || b - t < 0.02 {
        return None;
    }
    let (w, h) = ((im.width() - 1) as f64, (im.height() - 1) as f64);
    let (dx, dy) = ((r - l) * 0.12, (b - t) * 0.12);
    let (x0, y0) = (
        ((l - dx) * w).floor().max(0.) as u32,
        ((t - dy) * h).floor().max(0.) as u32,
    );
    let (x1, y1) = (
        ((r + dx) * w).ceil().min(w) as u32,
        ((b + dy) * h).ceil().min(h) as u32,
    );
    if x1 <= x0 + 16 || y1 <= y0 + 16 {
        return None;
    }
    let roi = image::imageops::crop_imm(im, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    let mut best = None;
    let mut confidence = 0.;
    for (k, local) in crate::vision::auto(&roi, card, proposals(&roi, card))
        .into_iter()
        .enumerate()
    {
        let q = local.map(|[x, y]| {
            [
                (x0 as f64 + x * (x1 - x0) as f64) / w,
                (y0 as f64 + y * (y1 - y0) as f64) / h,
            ]
        });
        if !valid(&q) {
            continue;
        }
        let [a, c, u, v] = q.iter().fold([1f64, 1., 0., 0.], |[a, c, u, v], &[x, y]| {
            [a.min(x), c.min(y), u.max(x), v.max(y)]
        });
        let overlap = (u.min(r) - a.max(l)).max(0.) * (v.min(b) - c.max(t)).max(0.);
        let iou = overlap / ((r - l) * (b - t) + (u - a) * (v - c) - overlap);
        let score = iou - 0.045 * k as f64;
        if iou > 0.33 && score > confidence {
            best = Some(q);
            confidence = score;
        }
    }
    best
}

// A detected transition lies halfway between desk and paper. Move only
// automatic document boundaries just past the mixed edge pixel. No operation
// on a full frame, a side clipped by the camera, or manually placed handles.
pub fn document_candidates(im: &RgbImage, card: bool, sheet: bool) -> Vec<Quad> {
    let mut found = proposals(im, card);
    if !sheet || im.width().min(im.height()) < 32 {
        return found;
    }
    let (w, h) = ((im.width() - 1) as f64, (im.height() - 1) as f64);
    for q in &mut found {
        if *q == FULL || crate::surface::area(*q) < 0.20 || crate::surface::area(*q) > 0.90 {
            continue;
        }
        let p = q.map(|[x, y]| [x * w, y * h]);
        let mut next = p;
        let shift = (w.min(h) * 0.002).clamp(0.5, 1.4);
        for i in 0..4 {
            let j = (i + 1) % 4;
            let ([x, y], [u, v]) = (p[i], p[j]);
            if (x.max(u) < 2.) || (y.max(v) < 2.) || (x.min(u) > w - 2.) || (y.min(v) > h - 2.) {
                continue;
            }
            let len = (u - x).hypot(v - y);
            for ix in [i, j] {
                next[ix][0] += shift * (y - v) / len;
                next[ix][1] += shift * (u - x) / len;
            }
        }
        let inner = next.map(|[x, y]| [(x / w).clamp(0., 1.), (y / h).clamp(0., 1.)]);
        if valid(&inner) {
            *q = inner;
        }
    }
    found
}
