use image::{Rgb, RgbImage};
use mustamsakati::enhance::{apply, lum, PRESETS};
#[test]
fn weak_ink_and_colour() {
    // Same pixel samples and JPEG decoder for both builds, no personal images.
    for q in [92, 65, 43] {
        let page = RgbImage::from_fn(720, 960, |x, y| {
            let paper = [187., 202., 226.];
            let mark = if (70..645).contains(&x) && (247..=249).contains(&y) {
                [171., 186., 210.]
            } else if (48..690).contains(&x) && (400..405).contains(&y) {
                [26., 68., 165.]
            } else if (48..690).contains(&x) && (478..484).contains(&y) {
                [146., 43., 54.]
            } else if y == 597 && x > 32 && x < 685 {
                [26., 26., 27.]
            } else {
                paper
            };
            let g = if x < 346 && y > 131 { 0.56 } else { 1. };
            let noise = ((x * 59 + y * 31 + x * y * 7) % 9) as f32 - 4.;
            Rgb(mark.map(|v| (v * g + noise) as u8))
        });
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, q)
            .encode_image(&page)
            .unwrap();
        let im = image::load_from_memory(&data).unwrap().into_rgb8();
        for mode in [0, 13, 2, 11, 12, 15, 16]
            .into_iter()
            .filter(|i| *i < PRESETS.len())
        {
            let mut out = im.clone();
            apply(&mut out, PRESETS[mode].1);
            let row = |y| {
                (88..635)
                    .map(|x| lum(out.get_pixel(x, y)) as f32)
                    .sum::<f32>()
                    / 547.
            };
            let gap = row(219) - row(248);
            let white = out.get_pixel(180, 212);
            let blue = out.get_pixel(168, 402);
            let red = out.get_pixel(492, 481);
            let shadow = lum(white).abs_diff(lum(out.get_pixel(511, 212)));
            let b = blue[2].saturating_sub(blue[0]);
            let r = red[0].saturating_sub(red[1]);
            println!(
                "FILTER {} Q{q} mode={mode} pencil={gap:.1} shadow={shadow} blue={b} red={r}",
                env!("CARGO_PKG_VERSION")
            );
            if std::env::var_os("VERIFY_PAPER").is_some() && matches!(mode, 13 | 15 | 16) {
                assert!(
                    gap > 26. && b > 52 && r > 53 && shadow < 12 && row(597) < 105.,
                    "Q{q} mode={mode} {gap} {b} {r} {shadow}"
                );
            }
        }
    }
}
