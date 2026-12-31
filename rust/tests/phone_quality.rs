use image::{Rgb, RgbImage};
use mustamsakati::{enhance, geometry};

#[test]
fn tilted_trapezoid_rectifies_both_axes() {
    // Parallel paper rulings and converging side rules under a camera tilt.
    let frame = RgbImage::from_fn(600, 450, |x, y| {
        let x = x as f64;
        let y = y as f64 - 0.07 * x;
        let left = 120. - 0.2 * (y - 50.);
        let u = (x - left) / (600. - 2. * left);
        let dark = (y - 210.).abs() < 3. || (u - 0.25).abs() < 0.006;
        Rgb([if dark { 24 } else { 230 }; 3])
    });
    let corners = [[120., 50.], [480., 50.], [550., 400.], [50., 400.]]
        .map(|[x, y]| [x / 599., (y + 0.07 * x) / 449.]);
    let result = geometry::rectify(frame, corners);
    let (w, h) = result.dimensions();
    assert!((499..=503).contains(&w));
    let center = |positions: Vec<u32>| {
        assert!((3..=12).contains(&positions.len()));
        positions.iter().sum::<u32>() as f64 / positions.len() as f64
    };
    let rows: Vec<_> = [w / 10, w / 2, w * 9 / 10]
        .map(|x| {
            center(
                (0..h)
                    .filter(|&y| result.get_pixel(x, y)[0] < 110)
                    .collect(),
            )
        })
        .to_vec();
    let cols: Vec<_> = [h / 10, h * 9 / 10]
        .map(|y| {
            center(
                (0..w)
                    .filter(|&x| result.get_pixel(x, y)[0] < 110)
                    .collect(),
            )
        })
        .to_vec();
    println!("RECTIFIED horizontal y={rows:?}, vertical x={cols:?}");
    assert!(rows.iter().all(|y| (y - rows[0]).abs() < 2.));
    assert!(cols.iter().all(|x| (x - w as f64 * 0.25).abs() < 2.));
}

#[test]
fn noise_control_preserves_thin_ink() {
    let mut seed = 7179u32;
    let mut img = RgbImage::from_fn(400, 250, |x, _| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let paper = 198 + ((seed >> 16) % 5) as u8;
        Rgb([if x == 200 { 65 } else { paper }; 3])
    });
    let error = |im: &RgbImage| {
        im.enumerate_pixels()
            .filter(|(x, _, _)| x.abs_diff(200) > 2)
            .map(|(_, _, p)| i64::from(p[0]).abs_diff(200).pow(2))
            .sum::<u64>()
    };
    let before = error(&img);
    enhance::apply(
        &mut img,
        enhance::Adjust {
            mode: 6,
            values: [0, 0, 0, 100, 50, 50],
        },
    );
    let after = error(&img);
    println!("NOISE squared error before={before} after={after}");
    assert!(after * 2 < before);
    assert!((0..img.height()).all(|y| img.get_pixel(200, y)[0] < 80));
}
