// The Android reference stack can only propose boundaries. Rust validates
// those against the full input. An intentional FULL frame and confident
// native outlines always win. User edits never enter this function.
use crate::{
    geometry::{valid, Quad, FULL},
    precision, surface,
};
use image::RgbImage;

#[derive(Clone, Copy, Debug)]
pub struct Proposal {
    pub confidence: f64,
    pub quad: Quad,
}

#[cfg(target_os = "android")]
pub use crate::android_vision::reference;
#[cfg(not(target_os = "android"))]
pub fn reference(_: &RgbImage, _: bool, _: bool) -> Vec<Proposal> {
    Vec::new()
}

fn accepted(im: &RgbImage, p: Proposal, card: bool) -> Option<Quad> {
    let q = p.quad;
    if !(0.58..=1.0001).contains(&p.confidence)
        || !valid(&q)
        || q == FULL
        || crate::outer::cuts_content(im, q)
        || surface::area(q) < 0.04
    {
        return None;
    }
    let fit = precision::align(im, q, 0.016);
    if fit.confidence() < 0.43 || fit.support.iter().any(|v| *v < 0.32) {
        return None;
    }
    let q = fit.quad;
    if !valid(&q) || crate::outer::cuts_content(im, q) {
        return None;
    }
    // A hard internal rule can have support on all four sides. A true paper
    // perimeter must also explain what we see OUTSIDE the candidate.
    let (w, h) = ((im.width() - 1) as f64, (im.height() - 1) as f64);
    let lengths = [0, 1, 2, 3].map(|i| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        ((a[0] - b[0]) * w).hypot((a[1] - b[1]) * h)
    });
    let aspect = (lengths[0] + lengths[2]) / (lengths[1] + lengths[3]);
    let ratio = aspect.max(1. / aspect);
    if card && !(1.1..=2.35).contains(&ratio) {
        return None;
    }
    let mut strong = 0;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let nx = (a[1] - b[1]) * h / lengths[i];
        let ny = (b[0] - a[0]) * w / lengths[i];
        let sample = |x: f64, y: f64| {
            im.get_pixel(x.round().clamp(0., w) as u32, y.round().clamp(0., h) as u32)
                .0
        };
        let mut steps = 0;
        for j in 1..=24 {
            let t = j as f64 / 25.;
            let x = (a[0] + (b[0] - a[0]) * t) * w;
            let y = (a[1] + (b[1] - a[1]) * t) * h;
            let offset = (w.min(h) * 0.012).clamp(4., 16.);
            let inside = sample(x + nx * offset, y + ny * offset);
            let outside = sample(x - nx * offset, y - ny * offset);
            if (0..3).any(|k| inside[k].abs_diff(outside[k]) >= 17) {
                steps += 1;
            }
        }
        if steps >= 14 {
            strong += 1;
        }
    }
    (strong >= 3).then_some(q)
}

pub fn assist(
    im: &RgbImage,
    card: bool,
    native: Vec<Quad>,
    lookup: impl FnOnce() -> Vec<Proposal>,
) -> Vec<Quad> {
    let mut native = native;
    let first = native.first().copied();
    let mut baseline = 0.;
    if let Some(q) = first {
        if q == FULL || !valid(&q) || im.width().min(im.height()) < 48 {
            return native;
        }
        let fit = precision::align(im, q, 0.009);
        baseline = fit.confidence();
        // The quality of the least supported side matters as much as mean
        // confidence. Only challenge weak frames. Keep explicit frame guards.
        if baseline >= 0.56
            && fit.support.iter().all(|s| *s >= 0.37)
            && !crate::outer::cuts_content(im, q)
        {
            return native;
        }
        let (lo, hi) = im
            .pixels()
            .step_by(37)
            .map(crate::enhance::lum)
            .fold((255u8, 0u8), |(a, b), v| (a.min(v), b.max(v)));
        if hi - lo < 10 {
            return native;
        }
    }
    let mut candidates = vec![];
    for p in lookup().into_iter().take(7) {
        let Some(other) = accepted(im, p, card) else {
            continue;
        };
        if let Some(q) = first {
            // Only permit an automatic switch to the same piece of paper.
            // Every corner of the native result must remain in frame, with
            // 0.6% tolerance for sub-pixel fitting and small rotations.
            let area = surface::area(other) / surface::area(q);
            if !(1.012..=1.95).contains(&area) || p.confidence < 0.71 {
                continue;
            }
            let contains = (0..4).all(|i| {
                let [x, y] = other[i];
                let [a, b] = other[(i + 1) % 4];
                q.iter().all(|&[u, v]| {
                    (a - x) * (v - y) - (b - y) * (u - x) >= -0.006 * (a - x).hypot(b - y)
                })
            });
            if !contains {
                continue;
            }
            let fit = precision::align(im, other, 0.009);
            if fit.confidence() < 0.56
                || fit.confidence() < baseline + 0.14
                || fit.support.iter().any(|&z| z < 0.39)
            {
                continue;
            }
            candidates.push((fit.confidence(), other));
        } else {
            candidates.push((p.confidence, other));
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    if let Some((_, q)) = candidates.first() {
        native.insert(0, *q);
    }
    native
}
pub fn auto(im: &RgbImage, card: bool, native: Vec<Quad>) -> Vec<Quad> {
    assist(im, card, native, || reference(im, card, false))
}
pub fn batch(im: &RgbImage, mut native: Vec<Quad>) -> Vec<Quad> {
    if native.len() >= 2 {
        return native;
    }
    let anchors = reference(im, true, true);
    let mut cards = Vec::new();
    for p in anchors {
        // V4's batch routine only returns supported non-overlapping cards.
        if let Some(q) = accepted(
            im,
            Proposal {
                confidence: 0.6,
                ..p
            },
            true,
        ) {
            cards.push(q);
        }
    }
    if cards.len() >= 2 {
        // Never replace an existing detection. Require a match in the group.
        if let Some(&q) = native.first() {
            let Some(idx) = cards.iter().position(|other| {
                q.iter()
                    .zip(other)
                    .all(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.045)
            }) else {
                return native;
            };
            cards[idx] = q;
        }
        native = cards;
    }
    native
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    #[test]
    fn preserve_success_and_explicit_safety_decisions() {
        let im = RgbImage::new(480, 360);
        for native in [
            vec![FULL],
            vec![[[0.1, 0.2], [0.85, 0.16], [0.88, 0.83], [0.11, 0.79]], FULL],
        ] {
            assert_eq!(
                assist(&im, true, native.clone(), || panic!(
                    "must not launch a second scan"
                )),
                native
            );
        }
    }
    #[test]
    fn compare_weak_inner_crop_without_trimming_good_native_content() {
        let im = RgbImage::from_fn(600, 400, |x, y| {
            Rgb([if (60..540).contains(&x) && (50..350).contains(&y) {
                232
            } else {
                30
            }; 3])
        });
        let outer = [[0.1, 0.125], [0.9, 0.125], [0.9, 0.875], [0.1, 0.875]];
        let weak = [[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]];
        let p = Proposal {
            confidence: 0.94,
            quad: outer,
        };
        let recovered = assist(&im, true, vec![weak], || vec![p]);
        assert_eq!(recovered.len(), 2);
        assert!(surface::area(recovered[0]) > 0.58);
        assert_eq!(recovered[1], weak);
        let good = assist(&im, true, vec![outer], || {
            panic!("strong native frame was challenged")
        });
        assert_eq!(good, vec![outer]);
        let offset = [[0.03, 0.24], [0.7, 0.24], [0.7, 0.84], [0.03, 0.84]];
        assert_eq!(assist(&im, true, vec![offset], || vec![p]), vec![offset]);
        assert_eq!(
            assist(&im, true, vec![weak], || vec![Proposal {
                confidence: 0.6,
                ..p
            }]),
            vec![weak]
        );
    }
    #[test]
    fn recover_only_supported_edges() {
        let im = RgbImage::from_fn(600, 400, |x, y| {
            Rgb([if (60..540).contains(&x) && (50..350).contains(&y) {
                230
            } else {
                60
            }; 3])
        });
        let p = Proposal {
            confidence: 0.9,
            quad: [[0.1, 0.125], [0.9, 0.125], [0.9, 0.875], [0.1, 0.875]],
        };
        assert_eq!(assist(&im, true, vec![], || vec![p]).len(), 1);
        assert!(assist(&RgbImage::new(600, 400), true, vec![], || vec![p]).is_empty());
        assert!(assist(&im, true, vec![], || vec![Proposal {
            confidence: 0.2,
            ..p
        }])
        .is_empty());
    }
}
