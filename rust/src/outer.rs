// Safety checks for an image that has already been cropped by a sender, plus
// an independent detector for a sheet on a similarly bright, textured desk.
use crate::{
    enhance::lum,
    geometry::{valid, Quad, FULL},
    precision, surface,
};
use image::RgbImage;

// Check all four directions, independent of camera rotation. A portrait area
// or printed panel inside an already framed card can mimic a second boundary.
pub fn cuts_content(im: &RgbImage, q: Quad) -> bool {
    if q == FULL || im.width().min(im.height()) < 32 {
        return false;
    }
    let margins = [
        (q[0][1] + q[1][1]) / 2.,
        1. - (q[1][0] + q[2][0]) / 2.,
        1. - (q[2][1] + q[3][1]) / 2.,
        (q[3][0] + q[0][0]) / 2.,
    ];
    let (w, h) = ((im.width() - 1) as f64, (im.height() - 1) as f64);
    for i in 0..4 {
        let cut = margins[i];
        let span = 1. - margins[(i + 1) % 4] - margins[(i + 3) % 4];
        let opposite = margins[(i + 2) % 4];
        if cut < 0.135 || opposite > 0.095 || cut - opposite < 0.12 || span < 0.74 {
            continue;
        }
        let sample = |u: f64, v: f64| {
            let (x, y) = match i {
                0 => (u, v),
                1 => (1. - v, u),
                2 => (1. - u, 1. - v),
                _ => (v, 1. - u),
            };
            lum(im.get_pixel((x * w).round() as u32, (y * h).round() as u32)) as i32
        };
        let mut exposed = 0;
        let mut bright = 0;
        let mut print = 0;
        let mut continuous = 0;
        for j in 1..=48 {
            let t = j as f64 / 49.;
            let mut paper = 0;
            for k in 1..=14 {
                let d = cut * (0.055 + 0.06 * k as f64);
                let v = sample(t, d);
                exposed += i32::from(v > 88);
                if v > 125 {
                    bright += 1;
                    paper += 1;
                }
                if (v - sample(t + 0.008, d)).abs() > 24 || (v - sample(t, d + 0.009)).abs() > 24 {
                    print += 1;
                }
            }
            if paper >= 9 && sample(t, (cut + 0.04).min(1.)) > 130 {
                continuous += 1;
            }
        }
        // Uniformly dark surroundings are a real background. A lone inner
        // divider with usable material on both sides is unsafe to auto-apply.
        let frame = w.max(h) / w.min(h);
        let split_card = (1.3..1.93).contains(&frame)
            && span > 0.82
            && opposite < 0.04
            && (0.17..0.56).contains(&cut)
            && ((i % 2 == 1) == (w > h))
            && exposed > 235;
        if split_card
            || (bright > 280 && print >= 10 && continuous >= 9)
            || (bright > 435 && continuous >= 25 && span > 0.83 && opposite < 0.035)
        {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Default)]
struct Sum {
    level: u32,
    square: u64,
}
struct Field {
    stride: usize,
    prefix: Vec<Sum>,
}
impl Field {
    fn new(im: &RgbImage) -> Self {
        let stride = im.width() as usize + 1;
        let mut prefix = vec![Sum::default(); stride * (im.height() as usize + 1)];
        for (j, row) in im.rows().enumerate() {
            let mut s = Sum::default();
            for (i, p) in row.enumerate() {
                let l = lum(p) as u32;
                s.level += l;
                s.square += (l * l) as u64;
                let at = j * stride + i + 1;
                prefix[at + stride] = Sum {
                    level: prefix[at].level + s.level,
                    square: prefix[at].square + s.square,
                };
            }
        }
        Self { stride, prefix }
    }
    fn patch(&self, vertical: bool, a: usize, b: usize, t: usize, r: usize) -> (f64, f64) {
        let index = |x: usize, y: usize| {
            self.prefix[if vertical {
                x * self.stride + y
            } else {
                y * self.stride + x
            }]
        };
        let (tl, tr, bl, br) = (
            index(a, t - r),
            index(b, t - r),
            index(a, t + r),
            index(b, t + r),
        );
        let n = ((b - a) * 2 * r) as f64;
        let m = (br.level + tl.level - bl.level - tr.level) as f64 / n;
        let v = (br.square + tl.square - bl.square - tr.square) as f64 / n - m * m;
        (m, v.max(0.).sqrt())
    }
}
#[derive(Clone, Copy, Default)]
struct Hit {
    x: f64,
    y: f64,
    strength: f64,
}
#[derive(Clone, Copy)]
struct Line {
    k: f64,
    b: f64,
}

fn edge(field: &Field, axis: usize, along: usize, vertical: bool, reverse: bool) -> Option<Line> {
    let r = (axis.min(along) / 90).clamp(4, 9);
    let step = (r / 3).max(1);
    let mut rays = Vec::new();
    for j in 0..88 {
        let t = r + (along - 2 * r) * (j * 2 + 1) / 176;
        let mut hits = Vec::new();
        for d in (r * 2 + 2..axis * 36 / 100).step_by(step) {
            let at = |a: usize, b: usize| {
                if reverse {
                    field.patch(vertical, axis - b, axis - a, t, r)
                } else {
                    field.patch(vertical, a, b, t, r)
                }
            };
            let (inside, dev) = at(d + 1, d + r + 1);
            if inside < 80. || dev > 13. {
                continue;
            }
            let (outside, rough) = at(d - r - 1, d - 1);
            let (far, _) = at(d - 2 * r - 1, d - r - 1);
            // Require a persistent transition, not the two edges of a rule.
            let diff = (inside - outside).abs().min((inside - far).abs());
            let change = (diff - 0.68 * (dev + rough)).max(0.);
            let grain = (rough - 1.4 * dev).clamp(0., 12.);
            let strength = ((change + 1.45 * grain - 4.) / 24.).clamp(0., 1.) / (1. + dev * 0.045);
            if strength > 0.14 {
                hits.push(Hit {
                    x: t as f64,
                    y: if reverse {
                        (axis - d) as f64 - 0.5
                    } else {
                        d as f64 - 0.5
                    },
                    strength,
                });
            }
        }
        // Suppress nearby duplicate peaks. Keep the outermost point of
        // each plateau rather than the middle of an inner printed border.
        hits.sort_by(|a, b| b.strength.total_cmp(&a.strength));
        let mut top: Vec<Hit> = Vec::new();
        for hit in hits {
            if top.iter().all(|p| (p.y - hit.y).abs() > r as f64 * 2.) {
                top.push(hit);
                if top.len() == 4 {
                    break;
                }
            }
        }
        rays.push(top);
    }
    // At most one vote per scan line for each proposed straight edge.
    let tol = (r as f64 * 0.92).max(3.);
    let mut best = 0.;
    let mut line = Line { k: 0., b: 0. };
    for i in (0..rays.len()).step_by(4) {
        for j in (i + 18..rays.len()).step_by(4) {
            for a in &rays[i] {
                for b in &rays[j] {
                    let k = (b.y - a.y) / (b.x - a.x);
                    if k.abs() > 0.45 {
                        continue;
                    }
                    let offset = a.y - a.x * k;
                    let mut score = 0.;
                    for ray in &rays {
                        let mut weight: f64 = 0.;
                        for p in ray {
                            let e = (p.y - p.x * k - offset) / tol;
                            weight = weight.max(p.strength * (1. - e * e));
                        }
                        score += weight;
                    }
                    if score > best {
                        best = score;
                        line = Line { k, b: offset };
                    }
                }
            }
        }
    }
    if best < 11. {
        return None;
    }
    for _ in 0..2 {
        let (mut sw, mut sx, mut sy, mut sxx, mut sxy, mut n) = (0., 0., 0., 0., 0., 0);
        for ray in &rays {
            let Some(p) = ray
                .iter()
                .find(|p| (p.y - p.x * line.k - line.b).abs() < tol)
            else {
                continue;
            };
            let w = p.strength;
            sw += w;
            sx += p.x * w;
            sy += p.y * w;
            sxx += p.x * p.x * w;
            sxy += p.x * p.y * w;
            n += 1;
        }
        let den = sw * sxx - sx * sx;
        if n < 21 || den <= 0. {
            return None;
        }
        line.k = (sw * sxy - sx * sy) / den;
        line.b = (sy - sx * line.k) / sw;
    }
    Some(line)
}

pub fn recover(im: &RgbImage, previous: Quad) -> Option<Quad> {
    let (iw, ih) = im.dimensions();
    if iw.min(ih) < 162 || iw.max(ih) > 4096 {
        return None;
    }
    // Strong support on all four sides is a better signal than a second
    // rectangle on the surrounding surface. Only repair an incomplete outline.
    if previous != FULL
        && precision::align(im, previous, 0.012)
            .support
            .iter()
            .all(|v| *v >= 0.58)
    {
        return None;
    }
    let sm;
    let photo = if iw.max(ih) > 1280 {
        let s = 1280. / iw.max(ih) as f64;
        sm = image::imageops::thumbnail(
            im,
            (iw as f64 * s).round() as u32,
            (ih as f64 * s).round() as u32,
        );
        &sm
    } else {
        im
    };
    let (w, h) = (photo.width() as usize, photo.height() as usize);
    let field = Field::new(photo);
    let l = edge(&field, w, h, false, false)?;
    let r = edge(&field, w, h, false, true)?;
    let t = edge(&field, h, w, true, false)?;
    let b = edge(&field, h, w, true, true)?;
    let corner = |a: Line, b: Line| {
        let x = (a.b + a.k * b.b) / (1. - a.k * b.k);
        [x / (w - 1) as f64, (b.b + b.k * x) / (h - 1) as f64]
    };
    let q = [corner(l, t), corner(r, t), corner(r, b), corner(l, b)];
    if !valid(&q) || surface::area(q) < 0.32 || surface::area(q) > 0.94 {
        return None;
    }
    if previous != FULL {
        // Replacing a partial detection requires two anchored corners.
        // A different rectangle enclosing a correctly found page can be a clipboard.
        // Verify a shared side as well. Patterned backgrounds may have two
        // nearby intersections at the wrong angle on a completely different line.
        let shared = (0..4).any(|i| {
            let j = (i + 1) % 4;
            let (a, b) = (q[j][0] - q[i][0], q[j][1] - q[i][1]);
            let len = a.hypot(b);
            [i, j].into_iter().all(|idx| {
                let (dx, dy) = (q[idx][0] - previous[idx][0], q[idx][1] - previous[idx][1]);
                dx.hypot(dy) < 0.064 && (a * dy - b * dx).abs() < 0.012 * len
            })
        });
        if !shared || surface::area(q) < surface::area(previous) * 1.26 {
            return None;
        }
        if previous.iter().any(|&[x, y]| {
            (0..4).any(|i| {
                let [a, b] = q[i];
                let [u, v] = q[(i + 1) % 4];
                (u - a) * (y - b) - (v - b) * (x - a) < -0.032
            })
        }) {
            return None;
        }
    }
    let fit = precision::align(im, q, 0.014);
    if fit.confidence() < 0.32 {
        return None;
    }
    Some(fit.quad)
}

// A close-up often has just a sliver of table at one end of a side.
// Estimate signed distance from each image edge, allowing the fitted line
// to leave the sensor. A missing segment is never guessed inside the card.
#[derive(Default, Clone, Copy)]
struct Lip {
    slope: f64,
    intercept: f64,
    coverage: usize,
}

fn lip(im: &RgbImage, side: usize, corroborated: bool) -> Lip {
    let (w, h) = im.dimensions();
    let (across, along) = if side % 2 == 0 { (h, w) } else { (w, h) };
    let span = (across - 1) as f64;
    let gap = (across / 430).clamp(1, 4);
    let mut hits = Vec::new();
    for ray in 0..96 {
        let a = (ray * 2 + 1) * (along - 1) / 192;
        let read = |v: u32| {
            let (x, y) = match side {
                0 => (a, v),
                1 => (w - 1 - v, a),
                2 => (w - 1 - a, h - 1 - v),
                _ => (v, h - 1 - a),
            };
            lum(im.get_pixel(x, y)) as f64
        };
        let edge = read(0);
        if edge > 190. {
            continue;
        }
        let mut best = (0., 0.);
        let mut outer = 0.;
        for d in 1..=across / 9 {
            outer += read(d - 1);
            let v = outer / d as f64;
            if v > 182. {
                break;
            }
            let a = read(d.saturating_sub(gap));
            let b = read(d + gap - 1);
            let mut samples = [read(d + gap), read(d + 2 * gap), read(d + 4 * gap)];
            samples.sort_unstable_by(f64::total_cmp);
            let inside = samples[1];
            let diff = (inside - v).min(inside - edge + 12.);
            if inside < 128. || diff < 23. || b - a < 9. {
                continue;
            }
            let strength = (b - a).min(diff) * 0.7 + diff.min(90.) * 0.3;
            if strength > best.0 {
                best = (strength, d as f64);
            }
            // Stop at the first persistent transition into the card.
            if best.0 > 20. && d as f64 > best.1 + gap as f64 {
                break;
            }
        }
        if best.0 > 20. {
            hits.push((a as f64 / (along - 1) as f64, best.1));
        }
    }
    if hits.len() < 19 {
        return Lip::default();
    }
    let mut line = Lip::default();
    let tol = (span * 0.0035).clamp(1.25, 4.);
    for (ix, &(x, y)) in hits.iter().enumerate().step_by(2) {
        for &(u, v) in hits.iter().skip(ix + 1).step_by(2) {
            if u - x < 0.16 {
                continue;
            }
            let k = (v - y) / (u - x);
            let b = y - k * x;
            if k.abs() > 0.155 * span || b.max(b + k) > 0.125 * span {
                continue;
            }
            let n = hits
                .iter()
                .filter(|&&(x, y)| (y - b - k * x).abs() <= tol)
                .count();
            if n > line.coverage {
                line = Lip {
                    slope: k,
                    intercept: b,
                    coverage: n,
                };
            }
        }
    }
    if line.coverage < 19 {
        return Lip::default();
    }
    let (mut sx, mut sy, mut xx, mut xy, mut count) = (0., 0., 0., 0., 0.);
    for &(x, y) in &hits {
        if (y - line.slope * x - line.intercept).abs() <= tol {
            sx += x;
            sy += y;
            xx += x * x;
            xy += x * y;
            count += 1.;
        }
    }
    let det = xx * count - sx * sx;
    if det < 0.002 * count * count {
        return Lip::default();
    }
    line.slope = (xy * count - sx * sy) / det;
    line.intercept = (sy - line.slope * sx) / count;
    // Require a majority of the rays on which this edge should be visible.
    // This rejects local dark patterns and isolated rounded corners.
    let visible = (0..96)
        .filter(|j| line.intercept + line.slope * (*j as f64 + 0.5) / 96. >= 0.85)
        .count();
    let needed = if corroborated { 38 } else { 59 };
    if line.coverage * 100 < visible * needed || (line.coverage < 49 && line.slope.abs() < 2.5) {
        return Lip::default();
    }
    // Choose the first clean card pixel after a mixed JPEG transition.
    line.intercept = (line.intercept + (span / 680.).clamp(0.35, 1.35)) / span;
    line.slope /= span;
    line
}

pub fn trim(im: &RgbImage) -> (Quad, bool) {
    if im.width().min(im.height()) < 120 {
        return (FULL, false);
    }
    let mut sides = [0, 1, 2, 3].map(|i| lip(im, i, false));
    // A tight crop has evidence on multiple edges and very little desk.
    // One short transition on a nearly clipped side can then be used too.
    let aspect = im.width().max(im.height()) as f64 / im.width().min(im.height()) as f64;
    let close =
        (1.31..1.91).contains(&aspect) && sides.iter().filter(|s| s.coverage >= 19).count() >= 3;
    if close {
        for (i, line) in sides.iter_mut().enumerate() {
            if line.coverage == 0 {
                *line = lip(im, i, true);
            }
        }
    }
    let mut q = FULL;
    for i in 0..4 {
        // Intersect adjacent side equations in local, clockwise coordinates.
        let prev = sides[(i + 3) % 4];
        let next = sides[i];
        let mut u = 0.;
        let mut v = next.intercept.max(0.);
        for _ in 0..4 {
            u = (prev.intercept + prev.slope * (1. - v)).clamp(0., 0.12);
            v = (next.intercept + next.slope * u).clamp(0., 0.12);
        }
        q[i] = match i {
            0 => [u, v],
            1 => [1. - v, u],
            2 => [1. - u, 1. - v],
            _ => [v, 1. - u],
        };
    }
    if valid(&q) && surface::area(q) > 0.72 {
        (q, close && surface::area(q) > 0.88)
    } else {
        (FULL, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    #[test]
    fn internal_panel_excludes_content_but_a_dark_desk_does_not() {
        let q = [[0.32, 0.074], [1., 0.11], [1., 1.], [0.30, 0.99]];
        let mut im = RgbImage::from_fn(720, 470, |x, y| {
            if x >= 220 {
                Rgb([225, 222, 221])
            } else if y < 28 || (y > 350 && y < 375 && x % 18 < 7) {
                Rgb([47; 3])
            } else {
                Rgb([170, 168, 172])
            }
        });
        assert!(cuts_content(&im, q));
        for (x, _, p) in im.enumerate_pixels_mut() {
            if x < 221 {
                *p = Rgb([53, 45, 32]);
            }
        }
        assert!(!cuts_content(&im, q));
    }
}
