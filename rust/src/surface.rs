// Detect documents on patterned surfaces or on a second sheet. Build a
// distance field to the dominant low-texture colors in the frame. These
// colors may be different in luminance but belong to the same desk.
use crate::geometry::Quad;
use image::RgbImage;
fn difference(a: [u8; 3], b: [u8; 3]) -> u8 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(y))
        .max()
        .unwrap()
}

pub fn contrast(im: &RgbImage) -> Option<Vec<u8>> {
    let mut hist = vec![[0u32; 4]; 4096];
    let (w, h) = im.dimensions();
    let mut total = 0;
    for y in (1..h - 1).step_by(2) {
        for x in (1..w - 1).step_by(2) {
            let [r, g, b] = im.get_pixel(x, y).0;
            if difference(im.get_pixel(x - 1, y).0, im.get_pixel(x + 1, y).0) > 16
                || difference(im.get_pixel(x, y - 1).0, im.get_pixel(x, y + 1).0) > 16
            {
                continue;
            }
            let key = ((r as usize >> 4) << 8) | ((g as usize >> 4) << 4) | (b as usize >> 4);
            let m = if x < w / 12 || y < h / 12 || x > w * 11 / 12 || y > h * 11 / 12 {
                3
            } else {
                1
            };
            let v = &mut hist[key];
            v[0] += m;
            v[1] += m * r as u32;
            v[2] += m * g as u32;
            v[3] += m * b as u32;
            total += m;
        }
    }
    let mut modes = Vec::new();
    for _ in 0..2 {
        let mut best = 0;
        let mut rgb = [0; 3];
        for &[n, r, g, b] in &hist {
            if n <= best || n * 40 < total {
                continue;
            }
            let center = [r, g, b].map(|v| (v / n) as u8);
            if modes.iter().any(|&p| difference(center, p) < 36) {
                continue;
            }
            best = n;
            rgb = center;
        }
        if best == 0 {
            break;
        }
        modes.push(rgb);
    }
    if modes.is_empty() {
        return None;
    }
    Some(
        im.pixels()
            .map(|p| modes.iter().map(|&m| difference(p.0, m)).min().unwrap())
            .collect(),
    )
}

pub fn area(q: Quad) -> f64 {
    (0..4)
        .map(|i| {
            let [a, b] = q[i];
            let [c, d] = q[(i + 1) % 4];
            a * d - b * c
        })
        .sum::<f64>()
        * 0.5
}
fn contains(outer: Quad, inner: Quad) -> bool {
    inner.iter().all(|&[x, y]| {
        (0..4).all(|i| {
            let [a, b] = outer[i];
            let [c, d] = outer[(i + 1) % 4];
            (c - a) * (y - b) - (d - b) * (x - a) > 0.003
        })
    })
}

// A clipboard often has a sharp, perfectly rectangular rim. If there is
// another complete border inside, compare its content, geometry and center
// to the outer surface. Keep the other rectangle as an explicit alternative.
pub fn distinguish(im: &RgbImage, ranked: &mut [(f64, Quad, f64)], ratio: f64) {
    if ranked.len() < 2 {
        return;
    }
    let (w, h) = ((im.width() - 1) as f64, (im.height() - 1) as f64);
    let metrics = ranked
        .iter()
        .map(|&(_, q, _)| {
            let lengths = [0, 1, 2, 3].map(|i| {
                let [a, b] = q[i];
                let [c, d] = q[(i + 1) % 4];
                ((a - c) * w).hypot((b - d) * h)
            });
            let aspect = (lengths[0] + lengths[2]) / (lengths[1] + lengths[3]);
            let dev = (aspect.max(1. / aspect) / ratio).ln().abs();
            let center = [0, 1].map(|i| q.iter().map(|p| p[i]).sum::<f64>() / 4.);
            let at = |u: f64, v: f64| {
                let [x, y] = [0, 1].map(|i| {
                    ((1. - u) * q[0][i] + u * q[1][i]) * (1. - v)
                        + ((1. - u) * q[3][i] + u * q[2][i]) * v
                });
                im.get_pixel((x * w).round() as u32, (y * h).round() as u32)
                    .0
            };
            let mut texture = 0.;
            for j in 1..=24 {
                for i in 1..=24 {
                    let (u, v) = (i as f64 / 25., j as f64 / 25.);
                    let p = at(u, v);
                    let delta =
                        difference(p, at(u + 0.012, v)).max(difference(p, at(u, v + 0.012)));
                    texture += ((delta as f64 - 8.) / 35.).clamp(0., 1.) / 576.;
                }
            }
            (area(q), dev, center, texture)
        })
        .collect::<Vec<_>>();
    for i in 0..ranked.len() {
        let (a, d, c, texture) = metrics[i];
        if a < 0.25 {
            continue;
        }
        let mut penalty: f64 = 0.;
        for j in 0..ranked.len() {
            let (b, dev, k, ink) = metrics[j];
            if i == j
                || !(0.18..0.77).contains(&(b / a))
                || dev > 0.23
                || dev > d + 0.065
                || ranked[j].2 < 0.45
                || (c[0] - k[0]).hypot(c[1] - k[1]) > 0.13
                || !contains(ranked[i].1, ranked[j].1)
            {
                continue;
            }
            // Plain embedded rectangles or rows of a table are not documents.
            if ink > 0.014 && ink > texture * 0.85 && (d > 0.12 || ink > texture * 1.3) {
                penalty = penalty.max(0.23 + 0.34 * (d - dev).max(0.));
            }
        }
        ranked[i].0 -= penalty;
    }
}
