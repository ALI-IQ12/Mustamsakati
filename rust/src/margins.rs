// Opt-in removal of thin, connected strips left outside paper after rectification.
// Estimate the paper colour locally. Never trim canvas dimensions or copy text.
use crate::enhance::lum;
use image::RgbImage;
pub fn clean(im: &mut RgbImage) {
    let (w, h) = im.dimensions();
    if w.min(h) < 80 {
        return;
    }
    let depth = (w.min(h) / 64).clamp(2, 40);
    for edge in 0..4 {
        let len = if edge < 2 { w } else { h };
        let at = |u: u32, d: u32| match edge {
            0 => (u, d),
            1 => (u, h - 1 - d),
            2 => (d, u),
            _ => (w - 1 - d, u),
        };
        let mut strips = vec![None; len as usize];
        for u in 0..len {
            let get = |d| {
                let (x, y) = at(u, d);
                *im.get_pixel(x, y)
            };
            let mut sample = [0, 1, 2, 3, 4].map(|v| get(depth + 1 + v));
            sample.sort_unstable_by_key(lum);
            let white = sample[2];
            let level = lum(&white);
            // A writing stroke crossing into this strip invalidates it.
            if level < 136
                || lum(&sample[4]) - lum(&sample[0]) > 16
                || white.0.iter().max().unwrap() - white.0.iter().min().unwrap() > 64
            {
                continue;
            }
            let mut d = 0;
            while d < depth && level.saturating_sub(lum(&get(d))) > 40 {
                d += 1;
            }
            if d == 0 || (d..=depth).any(|v| lum(&get(v)).abs_diff(level) > 22) {
                continue;
            }
            let first = get(0);
            if (1..d).any(|t| lum(&get(t)).abs_diff(lum(&first)) > 40) {
                continue;
            }
            strips[u as usize] = Some((d, white, first));
        }
        // Require a long continuous segment with consistent width and colour.
        // Preserve small fragments, abrupt incursions and coloured marks.
        let mut i = 0;
        while i < strips.len() {
            let start = i;
            let Some((mut thickness, _, mut outer)) = strips[i] else {
                i += 1;
                continue;
            };
            i += 1;
            while let Some(Some(&(d, _, rgb))) = strips.get(i).map(Option::as_ref) {
                if d.abs_diff(thickness) > 2 || (0..3).any(|k| rgb[k].abs_diff(outer[k]) > 28) {
                    break;
                }
                thickness = d;
                outer = rgb;
                i += 1;
            }
            if i - start < (len as usize / 9).max(16) {
                continue;
            }
            for (j, v) in strips[start..i].iter().enumerate() {
                let (d, paper, _) = v.unwrap();
                for t in 0..d {
                    let (x, y) = at((start + j) as u32, t);
                    im.put_pixel(x, y, paper);
                }
            }
        }
    }
}
#[test]
fn clean_only_long_exterior_bands() {
    use image::Rgb;
    let mut im = RgbImage::from_fn(480, 660, |x, y| {
        if (190..207).contains(&x) && y < 20 {
            Rgb([23, 52, 185])
        } else if y < 4 {
            Rgb([66, 47, 40])
        } else if (y == 8 && x > 250) || (x < 4 && (240..253).contains(&y)) {
            Rgb([13; 3])
        } else {
            Rgb([220; 3])
        }
    });
    clean(&mut im);
    assert_eq!(im.get_pixel(82, 1).0, [220; 3]);
    assert_eq!(im.get_pixel(200, 1).0, [23, 52, 185]);
    assert_eq!(im.get_pixel(300, 8).0, [13; 3]);
    assert_eq!(im.get_pixel(1, 243).0, [13; 3]);
}
