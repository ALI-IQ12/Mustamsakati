// Perimeter proposals for broken contours. A vote is local to the gradient's
// normal, so we need only a small part of the Hough accumulator per pixel.
use crate::geometry::{Point, Quad};
fn cross([x, y]: Point, [u, v]: Point, [s, t]: Point) -> f64 {
    (u - x) * (t - y) - (v - y) * (s - x)
}
pub fn order(mut q: Quad) -> Quad {
    if cross(q[0], q[1], q[2]) < 0. {
        q.swap(1, 3);
    }
    // Start with the most horizontal of the top and left sides. Unlike an
    // independent x+y extremum, this cannot assign two corners to one point.
    let top = (0..4)
        .max_by(|&i, &j| {
            let horizontal = |i: usize| {
                let [x, y] = q[i];
                let [a, b] = q[(i + 1) % 4];
                (a - x) / (a - x).hypot(b - y).max(1.)
            };
            horizontal(i).total_cmp(&horizontal(j))
        })
        .unwrap();
    q.rotate_left(top);
    q
}
// The two extreme pixels in each row suffice to reconstruct a convex hull.
pub fn hull(rows: &[(usize, usize)], width: usize) -> Option<Quad> {
    let mut chain = Vec::with_capacity(rows.len() * 2);
    let mut add = |pt, base| {
        while chain.len() >= base + 2
            && cross(chain[chain.len() - 2], chain[chain.len() - 1], pt) <= 0.
        {
            chain.pop();
        }
        chain.push(pt);
        chain.len()
    };
    let mut n = 0;
    for (y, &(lo, hi)) in rows.iter().enumerate() {
        if lo < width {
            n = add([hi as f64, y as f64], 0);
        }
    }
    // Complete both horizontal ends too, including perfectly vertical cards.
    for (y, &(lo, _)) in rows.iter().enumerate().rev() {
        if lo < width {
            add([lo as f64, y as f64], n.saturating_sub(1));
        }
    }
    chain.dedup();
    if chain.first() == chain.last() {
        chain.pop();
    }
    if chain.len() < 4 {
        return None;
    }
    let area = |v: &[Point]| {
        (1..v.len() - 1)
            .map(|i| cross(v[0], v[i], v[i + 1]))
            .sum::<f64>()
            .abs()
    };
    let initial = area(&chain);
    while chain.len() > 4 {
        let n = chain.len();
        let cost = |i: usize| cross(chain[(i + n - 1) % n], chain[i], chain[(i + 1) % n]).abs();
        let i = (0..n).min_by(|&a, &b| cost(a).total_cmp(&cost(b))).unwrap();
        chain.remove(i);
    }
    if area(&chain) < 0.76 * initial {
        return None;
    }
    Some(order(chain.try_into().ok()?))
}
#[derive(Clone, Copy)]
struct Line {
    x: f64,
    y: f64,
    r: f64,
}
impl Line {
    fn align(self, b: Self) -> f64 {
        self.x * b.x + self.y * b.y
    }
    fn meet(self, b: Self, cx: f64, cy: f64) -> Option<Point> {
        let det = self.x * b.y - b.x * self.y;
        if det.abs() < 0.45 {
            return None;
        }
        let x = cx + (self.r * b.y - b.r * self.y) / det;
        let y = cy + (self.x * b.r - b.x * self.r) / det;
        (x >= 1. && y >= 1. && x < cx * 2. && y < cy * 2.).then_some([x, y])
    }
}
pub fn lines(g: &[u8], w: usize, h: usize, fast: bool, mut receive: impl FnMut(Quad)) {
    const N: usize = 90;
    let (cx, cy) = ((w - 1) as f64 * 0.5, (h - 1) as f64 * 0.5);
    let bin = if fast { 1.35 } else { 1.8 };
    let half = (cx.hypot(cy) / bin).ceil() as i32 + 2;
    let bins = (2 * half + 1) as usize;
    let basis: [(f64, f64); N] =
        std::array::from_fn(|i| (i as f64 * std::f64::consts::PI / N as f64).sin_cos());
    let mut acc = vec![0u32; bins * N];
    for y in (2..h - 2).step_by(2) {
        for x in (2..w - 2).step_by(2) {
            let i = y * w + x;
            let grad = |j: usize, s: usize| g[j - s] as i32 + 2 * g[j] as i32 + g[j + s] as i32;
            let gx = grad(i + 2, w) - grad(i - 2, w);
            let gy = grad(i + 2 * w, 1) - grad(i - 2 * w, 1);
            let strength = gx.abs() + gy.abs();
            if strength < 45 {
                continue;
            }
            let angle =
                ((gy as f64).atan2(gx as f64) * N as f64 / std::f64::consts::PI).round() as i32;
            for k in -4..=4 {
                let a = (angle + k).rem_euclid(N as i32) as usize;
                let (s, c) = basis[a];
                let r = ((x as f64 - cx) * c + (y as f64 - cy) * s) / bin;
                acc[a * bins + (half + r.round() as i32) as usize] +=
                    6 + (strength / 28).min(10) as u32;
            }
        }
    }
    let mut peaks = Vec::new();
    for (a, row) in acc.chunks_exact(bins).enumerate() {
        for (j, r) in row.windows(3).enumerate() {
            let score = r[0] + 2 * r[1] + r[2];
            if r[1] >= r[0] && r[1] >= r[2] && score > (w.min(h) as u32).max(110) {
                peaks.push((score, a, j as i32 + 1 - half));
            }
        }
    }
    peaks.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let mut selected: Vec<Line> = Vec::new();
    let mut pairs = Vec::new();
    for (_, angle, rho) in peaks {
        let (y, x) = basis[angle];
        let a = Line {
            x,
            y,
            r: rho as f64 * bin,
        };
        let apart = |b: Line| (a.r - b.r * a.align(b).signum()).abs();
        if selected
            .iter()
            .any(|&b| a.align(b).abs() > 0.99 && apart(b) < bin * 4.)
        {
            continue;
        }
        for &b in &selected {
            if a.align(b).abs() > 0.84 && apart(b) > w.min(h) as f64 * 0.15 {
                pairs.push((a, b));
            }
        }
        selected.push(a);
        if selected.len() >= if fast { 12 } else { 22 } {
            break;
        }
    }
    let mut checked = 0;
    for (i, &(a, b)) in pairs.iter().enumerate() {
        for &(c, d) in &pairs[..i] {
            if a.align(c).abs() > 0.64 || b.align(d).abs() > 0.64 {
                continue;
            }
            if let [Some(p), Some(q), Some(r), Some(s)] = [
                a.meet(c, cx, cy),
                b.meet(c, cx, cy),
                b.meet(d, cx, cy),
                a.meet(d, cx, cy),
            ] {
                receive(order([p, q, r, s]));
                checked += 1;
                if checked >= if fast { 80 } else { 390 } {
                    return;
                }
            }
        }
    }
}
