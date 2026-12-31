// Procedural stress scenes. Each engine receives identical RGB from the same
// JPEG, using synthetic sample artwork only. Coordinates are never given to it.
use image::{Rgb, RgbImage};
use mustamsakati::geometry::{self, Quad};
use std::{env, time::Instant};
const KINDS: [&str; 12] = [
    "grain",
    "near-white",
    "pattern",
    "tilt",
    "partial-shadow",
    "soft",
    "small",
    "clutter",
    "perspective",
    "nested",
    "gloss",
    "occlusion",
];
const W: u32 = 800;
const H: u32 = 640;
fn scene(kind: usize, seed: usize, art: &RgbImage, card: bool) -> (RgbImage, Quad) {
    let t = seed as f64;
    let angle = (if kind == 3 {
        29. + t * 2.25
    } else {
        4. + (seed * 7 + kind * 5) as f64 % 14.
    }) * if seed % 2 == 1 { -1. } else { 1. };
    let (s, c) = angle.to_radians().sin_cos();
    let size = if kind == 6 {
        108. + t * 8.
    } else if kind == 9 {
        201.
    } else if kind == 8 {
        177.
    } else if kind == 3 {
        216.
    } else {
        223. + (seed % 3) as f64 * 8.
    };
    let (a, b) = if card {
        (size, size / 1.586)
    } else {
        (size / 1.414, size)
    };
    let px = if kind == 8 { 0.19 } else { 0.04 + 0.009 * t };
    let py = if kind == 8 { -0.115 } else { -0.04 + t * 0.01 };
    let (cx, cy) = (399. + 13. * (t - 2.5), 320. + (t * 1.8).sin() * 13.);
    let project = |u: f64, v: f64| {
        let f = 1. + px * u + py * v;
        [
            (cx + (c * u * a - s * v * b) / f) / 799.,
            (cy + (s * u * a + c * v * b) / f) / 639.,
        ]
    };
    let q = [
        project(-1., -1.),
        project(1., -1.),
        project(1., 1.),
        project(-1., 1.),
    ];
    assert!(geometry::valid(&q), "{kind}/{seed} {q:?}");
    let mut state = (kind * 93 + seed + 5) as u32;
    let mut frame = RgbImage::from_fn(W, H, |x, y| {
        let (x, y) = (x as f64, y as f64);
        let (dx, dy) = (x - cx, y - cy);
        let (u, v) = ((dx * c + dy * s) / a, (dy * c - dx * s) / b);
        let div = 1. - px * u - py * v;
        let (u, v) = (u / div, v / div);
        let r = if card { 9. } else { 1. };
        let inside = ((u.abs() - 1.) * a + r)
            .max(0.)
            .hypot(((v.abs() - 1.) * b + r).max(0.))
            <= r;
        let grain = 8. * (0.16 * y + 0.009 * x + 2. * (x * 0.014).sin()).sin()
            + 6. * (0.051 * y + 0.019 * x).cos();
        let mut ink = match kind {
            1 => [225., 224., 218.],
            2 => {
                let z = if ((x / 39.).floor() as i32 + (y / 34.).floor() as i32) % 2 == 0 {
                    155.
                } else {
                    88.
                };
                [z + 15., z, z - 8.]
            }
            7 if ((x + 0.15 * y - 100.).abs() < 35. || (y - 0.25 * x - 460.).abs() < 16.) => {
                [221., 224., 231.]
            }
            9 if dx.abs() < 309. && dy.abs() < 288. => [173., 169., 161.],
            _ => [112. + grain, 91. + grain, 78. + grain],
        };
        if inside {
            let p = art.get_pixel(
                ((u + 1.) * 0.5 * (art.width() - 1) as f64).round() as u32,
                ((v + 1.) * 0.5 * (art.height() - 1) as f64).round() as u32,
            );
            ink = p.0.map(|z| z as f64);
        }
        if kind == 11 && ((u - 0.94) * a).hypot((v + 0.89) * b) < 56. {
            ink = [186., 120., 98.];
        }
        if kind == 10 {
            let glare = (1. - ((x - 0.27 * y - 255.) / 62.).abs()).max(0.);
            ink = ink.map(|v| v + (255. - v) * glare);
        }
        let shadow = if kind == 4 || kind == 1 {
            1. - 0.48 * ((x + y * 0.45 - 520.) / 30.).clamp(0., 1.)
        } else {
            1.
        };
        let noise = if kind == 0 { 23. } else { 5. };
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = ((state >> 16) as f64 / 32768. - 1.) * noise;
        Rgb(ink.map(|v| (v * shadow * (0.84 + x / 5300.) + n).clamp(0., 255.) as u8))
    });
    if kind == 5 {
        frame = image::imageops::blur(&frame, 2.2);
    }
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 80)
        .encode_image(&frame)
        .unwrap();
    if let Some(dir) = env::var_os("FIELD_ASSETS") {
        use std::io::Write;
        let path = std::path::Path::new(&dir);
        let name = format!("scene-{}-{seed}", KINDS[kind]);
        std::fs::write(path.join(format!("{name}.jpg")), &bytes).unwrap();
        let mut index = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.join("field.txt"))
            .unwrap();
        write!(index, "{name} {card}").unwrap();
        for [x, y] in q {
            write!(index, " {x} {y}").unwrap();
        }
        writeln!(index).unwrap();
    }
    (image::load_from_memory(&bytes).unwrap().into_rgb8(), q)
}

#[test]
fn jpeg_documents() {
    if env::var_os("CROP_CASES").is_none() {
        return;
    }
    let photo = image::load_from_memory(include_bytes!("../assets/00.jpg"))
        .unwrap()
        .into_rgb8();
    let card_art = image::imageops::crop_imm(&photo, 90, 90, 1140, 718).to_image();
    let sheet = image::load_from_memory(include_bytes!("../assets/sheet0.png"))
        .unwrap()
        .into_rgb8();
    let mut latency = Vec::new();
    let mut hit = 0;
    let mut errors = Vec::new();
    for (i, kind) in KINDS.iter().enumerate() {
        let mut row = Vec::new();
        for seed in 0..6 {
            let card = seed % 2 == 0;
            let (im, target) = scene(i, seed, if card { &card_art } else { &sheet }, card);
            let t = Instant::now();
            let result = geometry::detect(&im, card);
            if let Some(dir) = std::env::var_os("FIELD_ASSETS") {
                let scaled =
                    image::imageops::resize(&im, 700, 560, image::imageops::FilterType::Triangle);
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("scene-{kind}-{seed}.rgb")),
                    scaled.as_raw(),
                )
                .unwrap();
                let case = format!("scene-{kind}-{seed}");
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("{case}.baseline")),
                    result
                        .iter()
                        .flatten()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>()
                        .join(" "),
                )
                .unwrap();
            }
            latency.push(t.elapsed().as_micros());
            // Correspond the same physical corners even when rotated by >45 degrees.
            let err = (0..4)
                .map(|k| {
                    (0..4)
                        .map(|j| {
                            let [a, b] = target[j];
                            let [x, y] = result[(j + k) % 4];
                            ((a - x) * 799.).hypot((b - y) * 639.)
                        })
                        .fold(0.0, f64::max)
                })
                .fold(f64::INFINITY, f64::min);
            if err < 8. {
                hit += 1;
            }
            errors.push(err);
            row.push(err);
            if err >= 8. {
                println!("MISS {kind}/{seed} {result:.3?} expected {target:.3?}");
            }
        }
        println!("FIELD {} {kind} {row:.2?}", env!("CARGO_PKG_VERSION"));
    }
    if env::var_os("CHECK_CROP").is_some() {
        assert_eq!(hit, 72, "JPEG field regression");
    }
    latency.sort_unstable();
    errors.sort_by(f64::total_cmp);
    println!(
        "FIELD {} hits={hit}/{} worst-corner median={:.2} p90={:.2} median_us={} p90_us={}",
        env!("CARGO_PKG_VERSION"),
        errors.len(),
        errors[36],
        errors[64],
        latency[36],
        latency[64]
    );
}
