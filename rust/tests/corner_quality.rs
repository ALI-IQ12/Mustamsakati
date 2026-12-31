// This harness is also copied into the previous trial, without changes.
use image::RgbImage;
use mustamsakati::geometry::{self, Quad};
use std::{env, fs, path::PathBuf};

#[test]
fn same_frames_as_v4() {
    let Ok(dir) = env::var("CROP_CASES") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let rows = fs::read_to_string(dir.join("cases.txt")).unwrap();
    assert_eq!(rows.lines().count(), 11);
    let mut failed = Vec::new();
    for row in rows.lines() {
        let mut fields = row.split_whitespace();
        let name = fields.next().unwrap();
        let card = fields.next().unwrap() == "true";
        let mut read = || -> Quad {
            std::array::from_fn(|_| {
                std::array::from_fn(|_| fields.next().unwrap().parse().unwrap())
            })
        };
        let truth = read();
        let original = read();
        let frame =
            RgbImage::from_raw(440, 330, fs::read(dir.join(format!("{name}.rgb"))).unwrap())
                .unwrap();
        let q = geometry::detect(&frame, card);
        if let Some(dir) = std::env::var_os("FIELD_ASSETS") {
            let case = name;
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{case}.baseline")),
                q.iter()
                    .flatten()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
            .unwrap();
        }
        let errors = |p: Quad| {
            [0, 1, 2, 3]
                .map(|i| ((p[i][0] - truth[i][0]) * 439.).hypot((p[i][1] - truth[i][1]) * 329.))
        };
        let worst = |p| errors(p).into_iter().fold(0.0, f64::max);
        let live = geometry::viewfinder(&frame, card);
        println!(
            "CROP {} {} v4={:.3} test={:.3} live={:.3} px={:.2?}",
            env!("CARGO_PKG_VERSION"),
            name,
            worst(original),
            worst(q),
            worst(live),
            errors(q)
        );
        // The capture path sees JPEG compression, portrait orientation and
        // a separate resampling step. Report it separately from raw v4 parity.
        let big =
            image::imageops::resize(&frame, 1320, 990, image::imageops::FilterType::CatmullRom);
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 81)
            .encode_image(&big)
            .unwrap();
        let portrait =
            image::imageops::rotate90(&image::load_from_memory(&jpeg).unwrap().into_rgb8());
        let decoded =
            image::imageops::resize(&portrait, 630, 840, image::imageops::FilterType::Triangle);
        let found = geometry::detect(&decoded, card);
        let mut mapped = found.map(|[u, v]| [v, 1. - u]);
        mapped.rotate_left(1);
        println!(
            "CROP-JPEG {} {} equivalent={:.3}",
            env!("CARGO_PKG_VERSION"),
            name,
            worst(mapped)
        );
        if [q, live, mapped]
            .into_iter()
            .any(|p| !geometry::valid(&p) || worst(p) > 5.0)
        {
            failed.push(format!("{name} {q:.4?} live {live:.4?} jpeg {mapped:.4?}"));
        }
    }
    if env::var_os("CHECK_CROP").is_some() {
        assert!(failed.is_empty(), "CROP missed {failed:?}");
    }
}
