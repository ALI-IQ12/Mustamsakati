// Similar framing to two field examples. No user pixels, handwriting or text.
// The second sheet partly leaves the frame and contains a heavy printed grid.
use image::{Rgb, RgbImage};
use mustamsakati::geometry::{self, Quad};
fn mock(form: bool, seed: usize) -> (RgbImage, Quad) {
    let w = 720u32;
    let h = 1280u32;
    let mut q = if form {
        [[8., 190.], [719., 183.], [705., 1208.], [3., 1181.]]
    } else {
        [[98., 230.], [634., 225.], [702., 1038.], [47., 1043.]]
    };
    for (i, p) in q.iter_mut().enumerate() {
        p[1] += ((seed * (i + 1)) as f64 * 1.9).sin() * 13.;
    }
    let im = RgbImage::from_fn(w, h, |x, y| {
        let (x, y) = (x as f64, y as f64);
        let inside = (0..4).all(|i| {
            let [a, b] = q[i];
            let [u, v] = q[(i + 1) % 4];
            (x - a) * (v - b) <= (y - b) * (u - a) || (form && i == 1 && y < 745.)
        });
        let desk = if form { 63. } else { 115. };
        let noise = (x * 72.73 + y * 34.53 + seed as f64).sin() * 6.;
        if !inside {
            let z = desk
                + noise
                + 17. * (x * 0.012 + y * 2.3).cos()
                + 12. * (x * 0.031 + y * 1.13).sin();
            return Rgb(if form {
                [(z + 21.) as u8, z as u8, (z - 14.) as u8]
            } else {
                [z as u8, z as u8, (z + 12.) as u8]
            });
        }
        let mut l = 198. - y * 0.018 + noise * 0.35;
        if form {
            if y > 605. && x < 370. {
                l -= 62. * ((370. - x) / 190.).clamp(0., 1.);
            }
            if (53.0..680.).contains(&x)
                && (266.0..1136.).contains(&y)
                && ((y - 266. + 0.024 * x) % 86. < 3. || (x - 53. + 0.013 * y) % 114. < 3.)
            {
                l = 28.;
            }
        } else if (109.0..624.).contains(&x)
            && y > 265.
            && y < 972.
            && y % 24. < 5.
            && x % 83. < 72.
        {
            l = 37.;
        }
        Rgb([(l - 11.) as u8, l as u8, (l + 23.) as u8])
    });
    let mut im = im;
    if !form {
        for (x, y) in [(514, 222), (80, 981)] {
            for j in y..y + 87 {
                for i in x..x + 105 {
                    im.put_pixel(i, j, Rgb([253; 3]));
                }
            }
        }
    }
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 81)
        .encode_image(&im)
        .unwrap();
    let decoded = image::load_from_memory(&bytes).unwrap().into_rgb8();
    (
        image::imageops::resize(&decoded, 473, 840, image::imageops::FilterType::Triangle),
        q,
    )
}
#[test]
fn close_up_sheets() {
    if std::env::var_os("CROP_CASES").is_none() {
        return;
    }
    for form in [false, true] {
        let mut results = Vec::new();
        for k in 0..5 {
            let (im, q) = mock(form, k);
            let found = geometry::detect(&im, false);
            let error = (0..4)
                .map(|i| (q[i][0] - found[i][0] * 719.).hypot(q[i][1] - found[i][1] * 1279.))
                .fold(0., f64::max);
            println!("SHEET form={form} k={k} err={error:.2} {found:.3?}");
            results.push(error);
        }
        if std::env::var_os("CHECK_CROP").is_some() {
            assert!(
                results.iter().all(|&e| e < 4.),
                "Portrait regression {results:?}"
            );
        }
        println!(
            "FIELD {} portrait-{form} {results:.2?}",
            env!("CARGO_PKG_VERSION")
        );
    }
}
