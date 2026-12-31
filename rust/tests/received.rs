// End-to-end stress test for incoming phone photos. Use the trial's bundled
// Arabic artwork only. No photos, identifiers, text or signatures from users.
use anyhow::Result;
use image::{imageops, Rgb, RgbImage};
use mustamsakati::{
    app::App,
    geometry::Quad,
    library::{jpeg, original},
};
use std::{env, fs, path::PathBuf};

fn phone(art: &RgbImage, form: bool, k: usize) -> (RgbImage, Quad) {
    let mut q: Quad = if form {
        [[9., 190.], [728., 183.], [705., 1208.], [3., 1181.]]
    } else {
        [[98., 230.], [634., 225.], [702., 1038.], [47., 1043.]]
    };
    let phase = k as f64;
    for (i, p) in q.iter_mut().enumerate() {
        let z = phase * (i as f64 + 1.2);
        p[0] += (if form { 6. } else { 19. }) * z.sin();
        p[1] += 24. * (z * 1.6).sin();
    }
    // Homogeneous inverse of the four-corner projection.
    let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = q;
    let (a, b, c, d) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
    let (rx, ry) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    let (g, h) = (
        (rx * d - b * ry) / (a * d - b * c),
        (a * ry - rx * c) / (a * d - b * c),
    );
    let (a, b, c, d) = (
        x1 * (1. + g) - x0,
        x3 * (1. + h) - x0,
        y1 * (1. + g) - y0,
        y3 * (1. + h) - y0,
    );
    let mut rng = 8333 + k as u32;
    let rgb = RgbImage::from_fn(720, 1280, |x, y| {
        let (x, y) = (x as f64, y as f64);
        let det = (a - x * g) * (d - y * h) - (b - x * h) * (c - y * g);
        let u = ((x - x0) * (d - y * h) - (y - y0) * (b - x * h)) / det;
        let v = ((y - y0) * (a - x * g) - (x - x0) * (c - y * g)) / det;
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let grain = (rng as f64 / u32::MAX as f64 - 0.5) * 2.;
        if !form
            && ((u > 0.77 && u < 0.965 && v > -0.012 && v < 0.11)
                || (u > 0.05 && u < 0.21 && v > 0.94 && v < 1.03))
        {
            return Rgb([251, 251, 250]);
        }
        if !(0.0..=1.).contains(&u) || !(0.0..=1.).contains(&v) {
            let pattern = 16. * (y * 2.18 + x * 0.014).sin()
                + 13. * (y * 1.03 + x * 0.027).sin()
                + 11. * grain;
            let timber = if form {
                [82., 59., 35.]
            } else {
                [126., 125., 141.]
            };
            let glow = if form {
                0.
            } else {
                (1. - (y - 530.).abs() / 555.).max(0.) * (37. + 3. * phase)
            };
            return Rgb(timber.map(|c| (c + pattern + glow) as u8));
        }
        let (i, j) = (u * 720., v * 1020.);
        let shadow = if form {
            ((v - 0.41 - 0.02 * phase) * 42.).clamp(0., 1.)
                * ((0.65 - u) * 2.5).clamp(0., 1.)
                * (0.48 + 0.035 * phase)
        } else {
            (u + v * 0.2 - 0.7).max(0.) * 0.14 * phase
        };
        let tint = if form {
            [177., 197., 225.]
        } else {
            [194., 192., 213.]
        };
        let mut paper = tint.map(|z| z * (1. - 0.09 * v) * (1. - shadow));
        let p = art.get_pixel(
            (u * (art.width() - 1) as f64) as u32,
            (v * (art.height() - 1) as f64) as u32,
        );
        for c in 0..3 {
            paper[c] *= ((p[c] as f64 - 28.) / 214.).clamp(0.06, 1.);
        }
        if form && (33.0..683.).contains(&i) && (122.0..952.).contains(&j) {
            // Grid, fine pen lines and a two-ring colored stamp.
            if (j - 122.) % 92. < 2.1 || (i - 33.) % 162. < 1.8 {
                paper = paper.map(|c| c * 0.2);
            }
            let r = ((i - 154.) * 0.77).hypot((j - 879.) * 1.2);
            if (r - 57.).abs() < 2.1 || (r - 48.).abs() < 1.2 {
                paper = [paper[0] * 0.25, paper[1] * 0.46, paper[2] * 0.89];
            }
            if (j % 92. - 43. - 9. * (i * 0.077).sin() - 6. * (i * 0.156).cos()).abs() < 1.18
                && i % 162. < 114.
            {
                paper = [paper[0] * 0.65, paper[1] * 0.71, paper[2] * 0.91];
            }
        }
        Rgb(paper.map(|z| (z + grain * 4.).round().clamp(0., 255.) as u8))
    });
    let rgb = imageops::blur(&rgb, 0.46 + 0.15 * k as f32);
    (rgb, q.map(|[x, y]| [x.clamp(0., 719.), y.clamp(0., 1279.)]))
}

#[test]
fn received_pages_follow_the_real_import_path() -> Result<()> {
    let Some(root) = env::var_os("PAPER_CASES") else {
        return Ok(());
    };
    let root = PathBuf::from(root);
    let version = env!("CARGO_PKG_VERSION");
    let appdir = root.join(format!("temp-{version}"));
    fs::create_dir_all(&appdir)?;
    let mut app = App::load(&appdir)?;
    app.event("kind:8", "")?;
    let mut errors = Vec::new();
    for (k, quality) in [79, 65, 52, 43, 35].into_iter().enumerate() {
        for form in [false, true] {
            let input = if form {
                include_bytes!("../assets/sheet1.png").as_slice()
            } else {
                include_bytes!("../assets/sheet0.png").as_slice()
            };
            let art = image::load_from_memory(input)?.into_rgb8();
            let (scene, q) = phone(&art, form, k);
            let name = if form { "grid" } else { "page" };
            let path = appdir.join("inbox1.tmp");
            jpeg(&path, &scene, quality)?;
            let bytes = fs::read(&path)?;
            if k == 0 || k == 4 {
                let suffix = if k == 0 { "input" } else { "compressed" };
                fs::write(root.join(format!("{name}-{suffix}.jpg")), &bytes)?;
            }
            assert_eq!(app.event("gallery", "")?, "images");
            app.event("import", "inbox1.tmp")?;
            if app.screen == mustamsakati::app::Screen::Crop {
                app.event("acceptcrop", "")?;
                app.event("apply", "")?;
            }
            let page = app.current()?.pages.last().unwrap();
            assert_eq!(fs::read(original(&appdir, page.id))?, bytes);
            let e = (0..4)
                .map(|i| {
                    (q[i][0] - page.crop[i][0] * 719.).hypot(q[i][1] - page.crop[i][1] * 1279.)
                })
                .fold(0., f64::max);
            errors.push(e);
            println!(
                "INCOMING {version} {name} jpeg={quality} error={e:.2} filter={} crop={:.3?}",
                page.adjust.mode, page.crop
            );
            if k == 0 || k == 4 {
                if k == 0 {
                    for m in [15, 16] {
                        let mut p = page.clone();
                        p.adjust = mustamsakati::enhance::PRESETS[m].1;
                        jpeg(
                            &root.join(format!("{name}-look-{m}-{version}.jpg")),
                            &p.render(&appdir, 3200, true)?,
                            95,
                        )?;
                    }
                }
                let out = page.render(&appdir, 3200, true)?;
                println!(
                    "PAPER {version} {name} jpeg={quality} dimensions={:?}",
                    out.dimensions()
                );
                jpeg(
                    &root.join(format!("{name}-{quality}-{version}.jpg")),
                    &out,
                    95,
                )?;
            }
        }
    }
    assert_eq!(app.current()?.pages.len(), 10);
    println!("CORNERS {version} {errors:.2?}");
    if env::var_os("VERIFY_PAPER").is_some() {
        assert!(
            errors.iter().all(|e| *e <= 8.),
            "Some pages missed the outer paper edge: {errors:?}"
        );
        assert!(app.current()?.pages.iter().all(|p| p.adjust.mode == 13));
    }
    Ok(())
}

#[test]
fn preserve_entire_near_frame_id() -> Result<()> {
    let Some(root) = env::var_os("PAPER_CASES") else {
        return Ok(());
    };
    let root = PathBuf::from(root);
    let version = env!("CARGO_PKG_VERSION");
    let source = image::load_from_memory(include_bytes!("../assets/00.jpg"))?.into_rgb8();
    let face = imageops::crop_imm(&source, 90, 90, 1140, 718).to_image();
    let mut sample = imageops::resize(&face, 720, 448, imageops::FilterType::Triangle);
    // A dark margin at the top and a lightly shaded portrait panel on
    // the left. The internal divider must never replace the outer edge.
    for (x, _, p) in sample.enumerate_pixels_mut() {
        if x < 229 {
            p.0 = p.0.map(|z| (z as f32 * 0.48 + 51.) as u8);
        } else {
            p.0 = p.0.map(|z| (z as f32 * 0.58 + 103.) as u8);
        }
    }
    let mut full = RgbImage::from_pixel(720, 472, Rgb([68, 63, 61]));
    imageops::overlay(&mut full, &sample, 0, 24);
    let appdir = root.join(format!("cards-{version}"));
    fs::create_dir_all(&appdir)?;
    let mut app = App::load(&appdir)?;
    let mut missed = Vec::new();
    for kind in [8, 0] {
        app.event(&format!("kind:{kind}"), "")?;
        for rot in 0..4 {
            let path = appdir.join("inbox2.tmp");
            jpeg(&path, &full, 65)?;
            if kind == 8 && rot == 0 {
                fs::copy(&path, root.join("id-input.jpg"))?;
            }
            app.event("gallery", "")?;
            app.event("import", "inbox2.tmp")?;
            if app.screen == mustamsakati::app::Screen::Crop {
                app.event("acceptcrop", "")?;
                app.event("apply", "")?;
            }
            let p = app.current()?.pages.last().unwrap();
            println!(
                "CLOSE {version} kind={kind} rotate={rot} crop={:.3?}",
                p.crop
            );
            if kind == 8 && rot == 0 {
                jpeg(
                    &root.join(format!("id-{version}.jpg")),
                    &p.render(&appdir, 3200, true)?,
                    95,
                )?;
            }
            let mut corners = p.crop;
            for _ in 0..rot {
                corners = corners.map(|[x, y]| [y, 1. - x]);
                corners.rotate_left(1);
            }
            if corners[0][0] > 0.04
                || corners[3][0] > 0.04
                || corners[1][0] < 0.96
                || corners[2][0] < 0.96
                || corners[0][1] < 0.035
                || corners[1][1] < 0.035
                || corners[0][1] > 0.09
                || corners[1][1] > 0.09
                || corners[2][1] < 0.96
                || corners[3][1] < 0.96
            {
                missed.push((kind, rot));
            }
            full = imageops::rotate90(&full);
        }
    }
    if env::var_os("VERIFY_PAPER").is_some() {
        assert!(missed.is_empty(), "lost a section of the ID {missed:?}");
    }
    Ok(())
}

#[test]
fn diagonal_rim_in_tight_phone_crop() -> Result<()> {
    let Some(root) = env::var_os("PAPER_CASES") else {
        return Ok(());
    };
    let root = PathBuf::from(root);
    let version = env!("CARGO_PKG_VERSION");
    let appdir = root.join(format!("rim-{version}"));
    fs::create_dir_all(&appdir)?;
    let source = image::load_from_memory(include_bytes!("../assets/00.jpg"))?.into_rgb8();
    let face = imageops::crop_imm(&source, 90, 90, 1140, 718).to_image();
    let mut app = App::load(&appdir)?;
    let mut errors = vec![];
    for (case, (top, bottom, shade)) in [(12., 9., 78.), (7., 6., 116.), (16., 12., 94.)]
        .into_iter()
        .enumerate()
    {
        let mut sample = imageops::resize(&face, 720, 470, imageops::FilterType::Triangle);
        for (x, y, p) in sample.enumerate_pixels_mut() {
            let t = x as f64 / 719.;
            let s = y as f64 / 469.;
            if (y as f64) < t * (top + 3.) - 3.
                || ((469 - y) as f64) < bottom - (bottom + 3.) * t
                || (x as f64) < 5. - 6. * s
                || ((719 - x) as f64) < 4. * s - 1.
            {
                *p = Rgb([(shade + 9. * (0.17 * x as f64 + 0.27 * y as f64).sin()) as u8; 3]);
            } else {
                p.0 = p.0.map(|z| (z as f32 * 0.65 + 78.) as u8);
            }
        }
        for kind in [8, 0] {
            app.event(&format!("kind:{kind}"), "")?;
            let mut full = sample.clone();
            for rot in 0..4 {
                let path = appdir.join("inbox3.tmp");
                jpeg(&path, &full, 72)?;
                let save = case == 0 && kind == 8 && rot == 0;
                if save {
                    fs::copy(&path, root.join("rim-input.jpg"))?;
                }
                app.event("gallery", "")?;
                app.event("import", "inbox3.tmp")?;
                if app.screen == mustamsakati::app::Screen::Crop {
                    app.event("acceptcrop", "")?;
                    app.event("apply", "")?;
                }
                let p = app.current()?.pages.last().unwrap();
                let mut q = p.crop;
                for _ in 0..rot {
                    q = q.map(|[x, y]| [y, 1. - x]);
                    q.rotate_left(1);
                }
                let target = [[5., 0.], [719., top], [716., 469.], [0., 469. - bottom]];
                let e = (0..4)
                    .map(|i| {
                        (q[i][0] * 719. - target[i][0])
                            .abs()
                            .max((q[i][1] * 469. - target[i][1]).abs())
                    })
                    .fold(0., f64::max);
                println!("RIM {version} {case} kind={kind} rot={rot} e={e:.2} crop={q:.4?}");
                errors.push(e);
                if save {
                    jpeg(
                        &root.join(format!("rim-{version}.jpg")),
                        &p.render(&appdir, 3200, true)?,
                        95,
                    )?;
                }
                full = imageops::rotate90(&full);
            }
        }
    }
    if env::var_os("VERIFY_PAPER").is_some() {
        assert!(errors.iter().all(|e| *e <= 4.), "rim errors {errors:.2?}");
    }
    Ok(())
}
