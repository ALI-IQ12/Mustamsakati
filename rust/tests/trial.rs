use anyhow::Result;
use image::{Rgb, RgbImage};
use mustamsakati::{
    app::{App, Screen},
    backup, enhance, geometry,
    library::*,
    pdf, views,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Temp(PathBuf);
impl Temp {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "trial-{}-{}-{}",
            label,
            std::process::id(),
            mustamsakati::app::stamp()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn sample(path: &Path, channel: usize) -> Result<()> {
    let mut c = [35; 3];
    c[channel] = 210;
    RgbImage::from_pixel(240, 320, Rgb(c)).save_with_format(path, image::ImageFormat::Png)?;
    Ok(())
}
fn run(a: &mut App, cmd: &str, arg: &str) -> Result<String> {
    let msg = a.event(cmd, arg)?;
    views::tree(a)?;
    Ok(msg)
}
fn review(a: &mut App, index: usize) -> Result<()> {
    assert_eq!(a.screen, Screen::Crop);
    assert_eq!(a.index, index);
    assert_eq!(a.page()?.id, a.current()?.pages[index].id);
    run(a, "acceptcrop", "")?;
    assert_eq!(a.screen, Screen::Edit);
    run(a, "apply", "")?;
    Ok(())
}
#[test]
fn contract_three_photos_one_pdf_in_changed_order() -> Result<()> {
    let t = Temp::new("contract");
    let root = &t.0;
    let mut a = App::load(root)?;
    run(&mut a, "kind:8", "")?;
    let camera = run(&mut a, "camera", "")?;
    let filename = camera.strip_prefix("camera:").unwrap();
    sample(&root.join(filename), 0)?;
    run(&mut a, "capture", filename)?;
    run(&mut a, "gallery", "")?;
    sample(&root.join("inbox1.tmp"), 1)?;
    sample(&root.join("inbox2.tmp"), 2)?;
    run(&mut a, "import", "inbox1.tmp,inbox2.tmp")?;
    review(&mut a, 1)?;
    review(&mut a, 2)?;
    assert_eq!(a.screen, Screen::Book);
    run(&mut a, "up:2", "")?;
    run(&mut a, "up:1", "")?;
    let mut a = App::load(root)?;
    assert_eq!(a.current()?.pages.len(), 3);
    run(&mut a, "preview", "")?;
    assert_eq!(pdf::plan(&a.lib, a.one)?.len(), 3);
    let save = run(&mut a, "save", "")?;
    let path = root.join(save.strip_prefix("save:").unwrap());
    let detail = Command::new("pdfinfo").arg(&path).output()?;
    assert!(detail.status.success());
    assert!(String::from_utf8(detail.stdout)?
        .lines()
        .any(|line| line.starts_with("Pages:") && line.ends_with("3")));
    let status = Command::new("pdftoppm")
        .args(["-png", "-scale-to", "240"])
        .arg(path)
        .arg(root.join("p"))
        .status()?;
    assert!(status.success());
    for (i, channel) in [2, 0, 1].into_iter().enumerate() {
        let im = image::open(root.join(format!("p-{}.png", i + 1)))?.into_rgb8();
        let p = im.get_pixel(im.width() / 2, im.height() / 2);
        assert!(
            p[channel] > 170 && p[(channel + 1) % 3] < 100,
            "unexpected page {} {:?}",
            i + 1,
            p
        );
    }
    Ok(())
}
#[test]
fn cards_and_contract_stay_separate() -> Result<()> {
    let t = Temp::new("mixed");
    let mut lib = Library::load(&t.0)?;
    let file = t.0.join("inbox.tmp");
    sample(&file, 0)?;
    let card = lib.create(0);
    lib.add(&t.0, card, &file)?;
    lib.add(&t.0, card, &file)?;
    let contract = lib.create(8);
    lib.add(&t.0, contract, &file)?;
    lib.add(&t.0, contract, &file)?;
    let sheets = pdf::plan(&lib, None)?;
    assert_eq!(sheets.len(), 3);
    assert_eq!(sheets[0].len(), 2);
    assert_eq!(sheets[0][0].rect[2], 85.60);
    assert!(sheets[0][0].rect[0] > sheets[0][1].rect[0]);
    assert_eq!(pdf::plan(&lib, Some(contract))?.len(), 2);
    Ok(())
}
#[test]
fn shadows_ink_and_stamps() {
    let input = RgbImage::from_fn(480, 360, |x, y| {
        if (40..55).contains(&y) {
            Rgb([25; 3])
        } else if (150..185).contains(&y) && (160..280).contains(&x) {
            Rgb([20, 50, 195])
        } else {
            Rgb([(140 + x / 5) as u8; 3])
        }
    });
    let mut out = input.clone();
    enhance::apply(&mut out, enhance::PRESETS[0].1);
    assert_eq!(out, input);
    enhance::apply(&mut out, enhance::PRESETS[2].1);
    let spread = |im: &RgbImage| im.get_pixel(450, 220)[0].abs_diff(im.get_pixel(20, 220)[0]);
    assert!(spread(&out) < spread(&input) / 3);
    assert!(out.get_pixel(20, 44)[0] < 38);
    let seal = out.get_pixel(200, 165);
    assert!(seal[2].saturating_sub(seal[0]) > 115);
    let mut mono = input.clone();
    enhance::apply(&mut mono, enhance::PRESETS[5].1);
    assert_eq!(mono.get_pixel(20, 44).0, [0; 3]);
    assert_eq!(mono.get_pixel(20, 220).0, [255; 3]);
}
#[test]
fn detect_and_rectify() {
    let im = RgbImage::from_fn(480, 360, |x, y| {
        if (80..400).contains(&x) && (80..280).contains(&y) {
            Rgb([218; 3])
        } else {
            Rgb([32; 3])
        }
    });
    let p = geometry::detect(&im, true);
    assert!(geometry::valid(&p));
    assert_ne!(p, geometry::FULL);
    assert!((p[0][0] - 80. / 479.).abs() < 0.02);
    let out = geometry::rectify(im, p);
    assert!(out.width().abs_diff(320) < 3 && out.height().abs_diff(200) < 3);
    assert!(!geometry::valid(&[[0., 0.], [1., 1.], [1., 0.], [0., 1.]]));
}
#[test]
fn masks_survive_rotation_and_batch_enhancement() -> Result<()> {
    let t = Temp::new("mask");
    let mut a = App::load(&t.0)?;
    run(&mut a, "kind:8", "")?;
    for i in 0..2 {
        sample(&t.0.join(format!("inbox{i}.tmp")), i)?;
    }
    run(&mut a, "import", "inbox0.tmp,inbox1.tmp")?;
    assert_eq!(a.screen, Screen::Crop);
    run(&mut a, "acceptcrop", "")?;
    run(&mut a, "mask", "")?;
    run(&mut a, "maskpoint", "0.05,0.05,0.35,0.35")?;
    run(&mut a, "back", "")?;
    run(&mut a, "rotate", "")?;
    run(&mut a, "preset:2", "")?;
    run(&mut a, "applyall", "")?;
    review(&mut a, 1)?;
    assert_eq!(a.screen, Screen::Book);
    let list = &a.current()?.pages;
    assert_eq!(list[0].adjust, list[1].adjust);
    assert!(list[1].masks.is_empty());
    assert_eq!(list[1].angle, 0);
    let out = list[0].render(&t.0, 400, true)?;
    assert_eq!(out.get_pixel(250, 48).0, [0; 3]);
    run(&mut a, "delete:1", "")?;
    run(&mut a, "remove", "")?;
    assert_eq!(a.current()?.pages.len(), 1);
    Ok(())
}
#[test]
fn backup_merge_and_wrong_password() -> Result<()> {
    let t = Temp::new("backup");
    let mut lib = Library::load(&t.0)?;
    let img = t.0.join("a.png");
    sample(&img, 1)?;
    let id = lib.create(8);
    lib.add(&t.0, id, &img)?;
    let f = t.0.join("test.msr");
    backup::save(&t.0, &lib, &f, "trial-pass")?;
    assert!(backup::restore(&t.0, &mut lib, &f, "other-pass").is_err());
    assert_eq!(lib.docs.len(), 1);
    backup::restore(&t.0, &mut lib, &f, "trial-pass")?;
    assert_eq!(lib.docs.len(), 2);
    assert_ne!(lib.docs[0].pages[0].id, lib.docs[1].pages[0].id);
    Ok(())
}
#[test]
fn native_rows_do_not_collapse_weighted_titles() -> Result<()> {
    fn walk(e: &views::Element) {
        if matches!(e.kind, views::Kind::Row) {
            assert!(e.kids.iter().all(|v| v.weight || v.w != -1));
        }
        for c in &e.kids {
            walk(c);
        }
    }
    let t = Temp::new("native-view");
    let mut app = App::load(&t.0)?;
    walk(&views::tree(&app)?);
    for action in [
        "kind:8", "samples", "edit:0", "preset:2", "apply", "preview", "sheet:2",
    ] {
        app.event(action, "")?;
        walk(&views::tree(&app)?);
    }
    assert_eq!(app.sheet, 2);
    Ok(())
}

#[test]
fn amoled_card_editor_and_moves() -> Result<()> {
    let t = Temp::new("amoled");
    let mut a = App::load(&t.0)?;
    run(&mut a, "night", "")?;
    assert_eq!(views::tree(&a)?.bg, 0xff000000);
    run(&mut a, "democards", "")?;
    let id = a.lib.docs[0].id;
    run(&mut a, &format!("quickedit:{id},1"), "")?;
    run(&mut a, &format!("quality:{id}"), "")?;
    run(&mut a, "back", "")?;
    assert_eq!(a.index, 1);
    run(&mut a, "preset:2", "")?;
    run(&mut a, "undo", "")?;
    assert_eq!(a.page()?.adjust.mode, 6);
    run(&mut a, "redo", "")?;
    assert_eq!(a.page()?.adjust.mode, 2);
    run(&mut a, "crop", "")?;
    run(&mut a, "rotate", "")?;
    run(&mut a, "nudge:0", "")?;
    assert!(geometry::valid(&a.page()?.crop));
    run(&mut a, "back", "")?;
    run(&mut a, "apply", "")?;
    assert_eq!(a.screen, Screen::Home);
    run(&mut a, "preview", "")?;
    assert!(a.event("place:0,0", "15,8").is_err());
    run(&mut a, "place:0,0", "108,186")?;
    assert!(pdf::plan(&a.lib, None)?[0][0].rect[1] > 160.);
    run(&mut a, "paper_options", "")?;
    run(&mut a, "calibrate:1", "")?;
    run(&mut a, "back", "")?;
    assert_eq!(a.screen, Screen::Preview);
    assert!(a
        .frames
        .iter()
        .any(|(name, im)| name == "face-0" && im.width() >= im.height()));
    assert!(pdf::plan(&a.lib, None)?[0][0].rect[2] > 86.);
    let prev = App::load(&t.0)?;
    assert!(prev.lib.night);
    Ok(())
}
#[test]
fn cancelled_camera_and_batch_import() -> Result<()> {
    let t = Temp::new("cancel");
    let mut a = App::load(&t.0)?;
    run(&mut a, "new:camera", "")?;
    let cmd = run(&mut a, "kind:0", "")?;
    assert!(cmd.starts_with("camera:"));
    run(&mut a, "cancel", "")?;
    assert_eq!(a.screen, Screen::Home);
    assert!(a.lib.docs.is_empty());
    run(&mut a, "new:batch", "")?;
    run(&mut a, "kind:1", "")?;
    for i in 0..2 {
        sample(&t.0.join(format!("inbox{i}.tmp")), i)?;
    }
    run(&mut a, "import", "inbox0.tmp,inbox1.tmp")?;
    assert_eq!(a.lib.queue(None).len(), 2);
    let first = a.page()?.id;
    review(&mut a, 0)?;
    assert_ne!(first, a.page()?.id);
    review(&mut a, 0)?;
    assert_eq!(a.screen, Screen::Home);
    Ok(())
}

#[test]
fn color_only_boundary_and_tilt() {
    // Same luma to within 1/255. A brightness threshold alone cannot separate them.
    let im = RgbImage::from_fn(520, 380, |x, y| {
        let (x, y) = (x as i32, y as i32);
        if x > 71 + y / 17 && x < 455 - y / 25 && y > 45 + x / 14 && y < 280 + x / 18 {
            Rgb([191, 111, 102])
        } else {
            Rgb([127; 3])
        }
    });
    let q = geometry::detect(&im, true);
    assert!(geometry::valid(&q));
    for (i, [x, y]) in [[74., 50.], [452., 77.], [443., 305.], [88., 285.]]
        .into_iter()
        .enumerate()
    {
        let error = (q[i][0] * 519. - x).hypot(q[i][1] * 379. - y);
        assert!(error < 8., "corner {i} error {error:.1} px: {q:?}");
    }
    assert_eq!(
        geometry::detect(&RgbImage::from_pixel(400, 300, Rgb([127; 3])), false),
        geometry::FULL
    );
}
#[test]
fn focus_and_ink() {
    let im = RgbImage::from_fn(360, 270, |x, y| {
        if y % 20 < 2 && x % 51 < 40 {
            Rgb([190u8; 3])
        } else {
            Rgb([223; 3])
        }
    });
    let blur = image::imageops::blur(&im, 2.4);
    let quality = |img: &RgbImage| {
        enhance::sharpness(
            &img.pixels().map(enhance::lum).collect::<Vec<_>>(),
            360,
            270,
        )
    };
    assert!(quality(&im) > quality(&blur));
    let mut better = im.clone();
    enhance::apply(&mut better, enhance::PRESETS[11].1);
    assert!(better.get_pixel(60, 50)[0].saturating_sub(better.get_pixel(60, 40)[0]) > 40);
    let mut stamp = RgbImage::from_pixel(240, 180, Rgb([16, 47, 203]));
    enhance::apply(&mut stamp, enhance::PRESETS[10].1);
    for (c, src) in stamp.get_pixel(14, 16).0.into_iter().zip([16, 47, 203]) {
        assert!(c.abs_diff(src) <= 10);
    }
}
#[test]
fn editor_reuses_geometry_and_never_caches_unmasked_results_on_disk() -> Result<()> {
    let t = Temp::new("frames");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    run(&mut a, "quickedit:1,0", "")?;
    assert_eq!(a.frames.len(), enhance::PRESETS.len() + 2);
    run(&mut a, "slider:0", "62")?;
    assert_eq!(a.frames.len(), 1);
    assert_eq!(a.frames[0].0, "preview.jpg");
    let before = a.history.len();
    let _ = a.live(0, 51).unwrap();
    assert_eq!(a.history.len(), before);
    run(&mut a, "mask", "")?;
    run(&mut a, "maskpoint", "0.18,0.18,0.64,0.64")?;
    run(&mut a, "back", "")?;
    assert_eq!(a.frames.len(), enhance::PRESETS.len() + 2);
    for (_, im) in &a.frames {
        assert_eq!(im.get_pixel(im.width() / 3, im.height() / 3).0, [0; 3]);
    }
    let live = a.live(0, 71).unwrap();
    assert_eq!(
        live.get_pixel(live.width() / 3, live.height() / 3).0,
        [0; 3]
    );
    assert!(!t.0.join("preview.jpg").exists());
    run(&mut a, "apply", "")?;
    assert!(a.live(0, 33).is_none());
    Ok(())
}
#[test]
fn organize_and_print_marks() -> Result<()> {
    let t = Temp::new("folders");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    run(&mut a, "book:1", "")?;
    let id = a.current()?.pages[0].id;
    run(&mut a, "flip", "")?;
    assert_eq!(a.current()?.pages[1].id, id);
    run(&mut a, "folder", "")?;
    run(&mut a, "filed", "العائلة")?;
    run(&mut a, "favorite:1", "")?;
    run(&mut a, "category", "")?;
    run(&mut a, "change_kind:1", "")?;
    run(&mut a, "back", "")?;
    run(&mut a, "organizer", "")?;
    run(&mut a, "search", "العائلة")?;
    run(&mut a, "back", "")?;
    run(&mut a, "paper_options", "")?;
    run(&mut a, "marks", "")?;
    run(&mut a, "back", "")?;
    let mut b = App::load(&t.0)?;
    assert_eq!(b.lib.doc(1)?.folder, "العائلة");
    assert!(b.lib.marks && b.lib.doc(1)?.favorite);
    let cmd = run(&mut b, "directsave", "")?;
    let pdf = fs::read(t.0.join(cmd.strip_prefix("save:").unwrap()))?;
    assert!(pdf.windows(13).any(|v| v == b"0.08 G 0.85 w"));
    Ok(())
}

#[test]
fn copies_reuse_image_objects_without_collapsing_pages() -> Result<()> {
    let t = Temp::new("copies");
    let mut a = App::load(&t.0)?;
    run(&mut a, "kind:8", "")?;
    sample(&t.0.join("inbox.tmp"), 0)?;
    run(&mut a, "import", "inbox.tmp")?;
    review(&mut a, 0)?;
    run(&mut a, "copies:1", "")?;
    run(&mut a, "copies:1", "")?;
    let dest = t.0.join("copies.pdf");
    assert_eq!(pdf::write(&t.0, &a.lib, None, &dest)?, 3);
    let bytes = fs::read(&dest)?;
    let needle = b"/Subtype /Image";
    assert_eq!(
        bytes.windows(needle.len()).filter(|x| *x == needle).count(),
        1
    );
    let status = Command::new("pdftoppm")
        .args(["-png", "-scale-to", "90"])
        .arg(&dest)
        .arg(t.0.join("copy"))
        .status()?;
    assert!(status.success());
    for n in 1..=3 {
        let im = image::open(t.0.join(format!("copy-{n}.png")))?.into_rgb8();
        assert!(im.get_pixel(im.width() / 2, im.height() / 2)[0] > 170);
    }
    Ok(())
}

#[test]
fn drag_obeys_projective_constraints() {
    let q = [[0.15, 0.18], [0.89, 0.26], [0.82, 0.86], [0.13, 0.75]];
    for i in 0..8 {
        for dx in [-2., -0.02, 0., 0.04, 3.] {
            for dy in [-1.5, -0.001, 0., 0.05, 2.] {
                let p = geometry::drag(q, i, dx, dy, 1.6);
                assert!(geometry::valid(&p));
                for k in 0..4 {
                    if k != i % 4 && (i < 4 || k != (i + 1) % 4) {
                        assert_eq!(q[k], p[k]);
                    }
                }
                if i >= 4 {
                    let (a, b) = (i % 4, (i + 1) % 4);
                    for k in 0..2 {
                        assert!((p[a][k] - q[a][k] - p[b][k] + q[b][k]).abs() < 1e-8);
                    }
                    let dot = (p[a][0] - q[a][0]) * (q[b][0] - q[a][0]) * 1.6 * 1.6
                        + (p[a][1] - q[a][1]) * (q[b][1] - q[a][1]);
                    assert!(dot.abs() < 1e-8);
                }
            }
        }
    }
}

#[test]
fn crop_edits_reuse_frames_and_cancel_cleanly() -> Result<()> {
    let t = Temp::new("crop");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    for d in &a.lib.docs {
        for page in &d.pages {
            println!("CROP demo {} {:?}", page.id, page.crop);
            let expected = [
                [0.067, 0.103],
                [0.932, 0.103],
                [0.932, 0.899],
                [0.067, 0.899],
            ];
            for i in 0..4 {
                for j in 0..2 {
                    assert!((page.crop[i][j] - expected[i][j]).abs() < 0.04);
                }
            }
        }
    }
    let id = a.lib.docs[0].id;
    run(&mut a, &format!("quickedit:{id},0"), "")?;
    run(&mut a, "preset:2", "")?;
    let initial = a.page()?.clone();
    run(&mut a, "crop", "")?;
    assert_eq!(a.frames.len(), 1);
    run(&mut a, "crop_commit:5", "")?;
    assert!(a.history.is_empty() && a.frames.is_empty());
    run(&mut a, "crop_commit:5", "0.1,0.1,0.8,0.1,0.8,0.9,0.1,0.9")?;
    assert_eq!(a.history.len(), 1);
    assert!(a.frames.is_empty());
    run(&mut a, "undo", "")?;
    assert_eq!(a.page()?, &initial);
    run(&mut a, "redo", "")?;
    run(&mut a, "rotate", "")?;
    assert_eq!(a.frames.len(), 1);
    run(&mut a, "nudge:2", "")?;
    assert!(a.frames.is_empty());
    assert!(a.event("crop_commit:2", "0,0,1,1,1,0,0,1").is_err());
    run(&mut a, "back", "")?;
    assert_eq!(a.page()?, &initial);
    assert_eq!(a.history.len(), 1);
    run(&mut a, "crop", "")?;
    run(&mut a, "full", "")?;
    run(&mut a, "detect", "")?;
    assert_ne!(a.page()?.crop, geometry::FULL);
    run(&mut a, "rotate", "")?;
    run(&mut a, "acceptcrop", "")?;
    assert_eq!(a.page()?.angle, 1);
    run(&mut a, "undo", "")?;
    assert_eq!(a.page()?, &initial);
    Ok(())
}

#[test]
fn no_crop_from_grain_or_printed_stripes() {
    for seed in 1..=4 {
        let mut state = seed as u32;
        let im = RgbImage::from_fn(440, 330, |x, y| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let v = if seed == 4 && y % 14 < 3 && x > 80 && x < 370 {
                35
            } else {
                110
            };
            Rgb([v + (state % 24) as u8; 3])
        });
        assert_eq!(geometry::detect(&im, false), geometry::FULL);
    }
}

#[test]
fn two_cards_remain_separate() {
    let im = RgbImage::from_fn(440, 330, |x, y| {
        if (118..318).contains(&x) && ((17..143).contains(&y) || (178..304).contains(&y)) {
            Rgb([241, 238, 233])
        } else {
            Rgb([41; 3])
        }
    });
    let found = geometry::separate(&im);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0][2][1] < found[1][1][1]);
}

#[test]
fn mark_an_obscured_edge_and_ignore_a_strong_one() {
    let q = [[0.1, 0.2], [0.9, 0.2], [0.9, 0.8], [0.1, 0.8]];
    let mut card = RgbImage::from_fn(401, 301, |x, y| {
        if (40..=360).contains(&x) && (60..=240).contains(&y) {
            Rgb([223; 3])
        } else {
            Rgb([76; 3])
        }
    });
    assert_eq!(geometry::weak_side(&card, q), None);
    for x in 82..326 {
        for y in 38..91 {
            card.put_pixel(x, y, Rgb([99; 3]));
        }
    }
    assert_eq!(geometry::weak_side(&card, q), Some(0));
}

#[test]
fn region_in_portrait_view_and_margin_undo() -> Result<()> {
    let t = Temp::new("region");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    let id = a.lib.docs[0].id;
    run(&mut a, &format!("quickedit:{id},0"), "")?;
    run(&mut a, "crop", "")?;
    run(&mut a, "rotate", "")?;
    run(&mut a, "full", "")?;
    run(&mut a, "region", "0.025,0.015,0.98,0.99")?;
    let q = a.page()?.crop;
    assert!(
        q[0][0] > 0.04 && q[0][0] < 0.09 && q[0][1] > 0.07 && q[0][1] < 0.14,
        "{q:?}"
    );
    run(&mut a, "widen", "")?;
    assert!(a.page()?.crop[0][0] < q[0][0]);
    run(&mut a, "undo", "")?;
    assert_eq!(a.page()?.crop, q);
    run(&mut a, "narrow", "")?;
    run(&mut a, "align", "")?;
    assert!((a.page()?.crop[0][0] - q[0][0]).abs() < 0.008);
    let keep = a.page()?.clone();
    assert_eq!(run(&mut a, "proof", "")?, "proof");
    assert_eq!(a.page()?, &keep);
    assert!(a.frames[0].1.height() > a.frames[0].1.width());
    run(&mut a, "acceptcrop", "")?;
    run(&mut a, "preset:12", "")?;
    let save = run(&mut a, "jpeg", "")?;
    let file = save.strip_prefix("photo:").unwrap();
    let (w, h) = image::image_dimensions(t.0.join(file))?;
    assert!(w > 1250 && h > 2100 && h <= 3200, "{w} {h}");
    run(&mut a, "saved", file)?;
    assert!(!t.0.join(file).exists());
    Ok(())
}

#[test]
fn local_snap_relocks_an_edge_without_overriding_other_corners() {
    let im = RgbImage::from_fn(640, 480, |x, y| {
        if (70..=561).contains(&x) && (61..=395).contains(&y) {
            Rgb([219; 3])
        } else {
            Rgb([43; 3])
        }
    });
    let q = [
        [75. / 639., 68. / 479.],
        [561.5 / 639., 60.5 / 479.],
        [561.5 / 639., 395.5 / 479.],
        [69.5 / 639., 395.5 / 479.],
    ];
    let p = mustamsakati::precision::snap(&im, q, 0);
    assert!(
        (p[0][0] * 639. - 69.5).abs() < 1.0 && (p[0][1] * 479. - 60.5).abs() < 1.0,
        "{p:?}"
    );
    assert_eq!(&p[1..], &q[1..]);
    let empty = RgbImage::from_pixel(640, 480, Rgb([185; 3]));
    assert_eq!(mustamsakati::precision::snap(&empty, q, 0), q);
}

#[test]
fn hd_keeps_faint_ink_and_removes_a_blue_cast() {
    let mut im = RgbImage::from_fn(401, 580, |x, y| {
        let s = if x < 170 && y > 240 { 50 } else { 0 };
        let l = if y == 328 && x > 40 && x < 340 {
            137
        } else {
            188
        };
        Rgb([l - s, l + 11 - s, l + 30 - s])
    });
    enhance::apply(&mut im, enhance::PRESETS[12].1);
    for x in [91, 295] {
        let p = im.get_pixel(x, 310);
        assert!(p[0] > 220 && p[0].abs_diff(p[2]) < 9, "{p:?}");
        assert!(enhance::lum(im.get_pixel(x, 328)) + 35 < enhance::lum(p));
    }
}

#[test]
fn received_preserves_pencil_color_and_a_dark_stamp_under_shadow() {
    let mut photo = RgbImage::from_fn(720, 1100, |x, y| {
        let m = if x < 360 && y > 440 { 0.49 } else { 1.0 };
        let c = if y == 610 && x > 48 && x < 682 {
            [149., 168., 197.]
        } else if (826..829).contains(&y) {
            [36., 69., 172.]
        } else if (730..733).contains(&y) {
            [20., 21., 23.]
        } else {
            [174., 193., 218.]
        };
        Rgb(c.map(|z| (z * m) as u8))
    });
    enhance::apply(&mut photo, enhance::PRESETS[enhance::RECEIVED].1);
    for x in [150, 550] {
        let white = photo.get_pixel(x, 600);
        let pencil = photo.get_pixel(x, 610);
        let blue = photo.get_pixel(x, 827);
        let rule = photo.get_pixel(x, 731);
        assert!(
            enhance::lum(white) > 234 && white[0].abs_diff(white[2]) < 8,
            "paper {white:?}"
        );
        assert!(
            enhance::lum(white).saturating_sub(enhance::lum(pencil)) > 29,
            "pencil {pencil:?}"
        );
        assert!(blue[2].saturating_sub(blue[0]) > 76, "blue ink {blue:?}");
        assert!(enhance::lum(rule) < 65, "rule {rule:?}");
    }
}

#[test]
fn incoming_camera_and_gallery_use_the_same_reversible_page_processing() -> Result<()> {
    let t = Temp::new("received");
    let mut a = App::load(&t.0)?;
    run(&mut a, "kind:8", "")?;
    let camera = run(&mut a, "camera", "")?;
    let filename = camera.strip_prefix("camera:").unwrap();
    let photo = RgbImage::from_fn(450, 680, |x, y| {
        if (45..405).contains(&x) && (70..610).contains(&y) {
            if y % 42 < 2 && x > 81 && x < 370 {
                Rgb([43, 52, 74])
            } else {
                Rgb([160, 177, 211])
            }
        } else {
            Rgb([48, 33, 17])
        }
    });
    jpeg(&t.0.join(filename), &photo, 64)?;
    let bytes = fs::read(t.0.join(filename))?;
    run(&mut a, "capture", filename)?;
    run(&mut a, "gallery", "")?;
    fs::write(t.0.join("inbox1.tmp"), &bytes)?;
    run(&mut a, "import", "inbox1.tmp")?;
    review(&mut a, 1)?;
    let pages = &a.current()?.pages;
    assert_eq!(pages[0].crop, pages[1].crop);
    assert_ne!(pages[0].crop, geometry::FULL);
    for p in pages {
        assert_eq!(p.adjust, enhance::PRESETS[enhance::RECEIVED].1);
        assert_eq!(fs::read(original(&t.0, p.id))?, bytes);
        let out = p.render(&t.0, 3200, true)?;
        assert!((710..730).contains(&out.width()) && (1065..1095).contains(&out.height()));
    }
    run(&mut a, "edit:0", "")?;
    assert!(!a.compare);
    run(&mut a, "compare", "")?;
    assert!(a.compare);
    run(&mut a, "preset:0", "")?;
    run(&mut a, "undo", "")?;
    assert_eq!(a.page()?.adjust.mode, enhance::RECEIVED as u8);
    run(&mut a, "mask", "")?;
    run(&mut a, "maskpoint", "0.11,0.11,0.39,0.39")?;
    run(&mut a, "back", "")?;
    run(&mut a, "apply", "")?;
    let restored = App::load(&t.0)?;
    let p = &restored.current()?.pages[0];
    assert_eq!(p.render(&t.0, 3200, true)?.get_pixel(182, 256).0, [0; 3]);
    assert_eq!(fs::read(original(&t.0, p.id))?, bytes);
    Ok(())
}

#[test]
fn gallery_review_skips_bad_files_and_exits_without_losing_pages() -> Result<()> {
    let t = Temp::new("partial");
    let mut a = App::load(&t.0)?;
    a.lib.quick = true;
    run(&mut a, "kind:8", "")?;
    run(&mut a, "gallery", "")?;
    sample(&t.0.join("inbox0.tmp"), 0)?;
    sample(&t.0.join("inbox2.tmp"), 2)?;
    let result = run(&mut a, "import", "inbox0.tmp,inbox1.tmp,inbox2.tmp")?;
    assert!(result.starts_with("toast:"));
    assert_eq!(a.screen, Screen::Crop);
    assert_eq!(a.review.len(), 1);
    run(&mut a, "back", "")?;
    run(&mut a, "back", "")?;
    assert!(a.review.is_empty());
    assert_eq!(a.screen, Screen::Book);
    assert_eq!(a.current()?.pages.len(), 2);
    run(&mut a, "edit:0", "")?;
    run(&mut a, "apply", "")?;
    assert_eq!(a.screen, Screen::Book);
    Ok(())
}

#[test]
fn full_document_preview_and_pdf_reach_all_edges() -> Result<()> {
    let t = Temp::new("full-page");
    let mut a = App::load(&t.0)?;
    run(&mut a, "kind:8", "")?;
    for landscape in [false, true] {
        let (w, h) = if landscape { (500, 400) } else { (400, 500) };
        let im = RgbImage::from_fn(w, h, |x, y| {
            if x < 24 || y < 24 || x >= w - 24 || y >= h - 24 {
                Rgb([174, 36, 27])
            } else {
                Rgb([28, 71, 156])
            }
        });
        im.save_with_format(t.0.join("inbox.tmp"), image::ImageFormat::Png)?;
        run(&mut a, "gallery", "")?;
        run(&mut a, "import", "inbox.tmp")?;
        assert_eq!(a.screen, Screen::Crop);
        a.draft.as_mut().unwrap().crop = geometry::FULL;
        run(&mut a, "acceptcrop", "")?;
        run(&mut a, "preset:0", "")?;
        run(&mut a, "apply", "")?;
    }
    run(&mut a, "preview", "")?;
    for (index, (_, w, h)) in PAPERS.iter().copied().enumerate() {
        run(&mut a, &format!("paper:{index}"), "")?;
        for page in 0..2 {
            let ratio = if page == 0 { w / h } else { h / w };
            run(&mut a, &format!("sheet:{page}"), "")?;
            let check = |im: &RgbImage| {
                let (w, h) = im.dimensions();
                assert!((w as f32 / h as f32 - ratio).abs() < 0.006);
                for x in [2, w - 3] {
                    for y in [2, h - 3] {
                        let [r, g, b] = im.get_pixel(x, y).0;
                        assert!(
                            r > 115 && g < 95 && b < 95,
                            "missing corner {x},{y} {r},{g},{b}"
                        );
                    }
                }
            };
            check(&a.frames[0].1);
            let save = run(&mut a, "save", "")?;
            let output = t.0.join(save.strip_prefix("save:").unwrap());
            let status = Command::new("pdftoppm")
                .args([
                    "-png",
                    "-r",
                    "72",
                    "-singlefile",
                    "-f",
                    &(page + 1).to_string(),
                ])
                .arg(output)
                .arg(t.0.join("sheet"))
                .status()?;
            assert!(status.success());
            check(&image::open(t.0.join("sheet.png"))?.into_rgb8());
            run(&mut a, "pagefit:1", "")?;
            assert!(a.output.is_empty());
            assert_eq!(a.frames[0].1.get_pixel(2, 2).0, [255; 3]);
            assert!(App::load(&t.0)?.current()?.pages[page].keep_ratio);
            run(&mut a, "pagefit:0", "")?;
            check(&a.frames[0].1);
        }
    }
    Ok(())
}

#[test]
fn similar_photos_warn_but_keep_both_originals() -> Result<()> {
    let t = Temp::new("similar");
    let mut lib = Library::load(&t.0)?;
    let file = t.0.join("inbox.tmp");
    RgbImage::from_fn(360, 240, |x, _| {
        Rgb([if x / 40 % 2 == 0 { 50 } else { 212 }; 3])
    })
    .save_with_format(&file, image::ImageFormat::Png)?;
    let id = lib.create(0);
    lib.add(&t.0, id, &file)?;
    lib.add(&t.0, id, &file)?;
    let pages = &lib.doc(id)?.pages;
    assert_eq!(pages.len(), 2);
    assert!(!lib.has_similar(&pages[0]));
    assert!(lib.has_similar(&pages[1]));
    assert_ne!(pages[0].id, pages[1].id);
    Ok(())
}
#[test]
fn merge_pdf_chunks_trash_and_titles_without_overwriting() -> Result<()> {
    use mustamsakati::archive;
    let t = Temp::new("archive-full");
    let mut app = App::load(&t.0)?;
    run(&mut app, "democards", "")?;
    run(&mut app, "preview", "")?;
    let mut bytes = b"%PDF-2.0\n".to_vec();
    bytes.resize(1_080_000, 123);
    fs::write(t.0.join("private987.pdf"), &bytes)?;
    run(&mut app, "keep_pdf:bothlock", "private987.pdf")?;
    run(&mut app, "archive", "")?;
    run(&mut app, "pdf_title:0", "عقد تجريبي")?;
    let file = app.archive[0].clone();
    assert!(file.starts_with("locked"));
    assert!(archive::info(&app.lib, &file).locked);
    assert_eq!(archive::date(1709164800000), "2024-02-29");
    assert!(!archive::valid("print../other.pdf"));
    let save = t.0.join("all.msr");
    let id = app.lib.docs[0].id;
    app.lib.edit(id)?.trash = true;
    app.lib.edit(id)?.pages[0].tidy_edges = true;
    backup::save(&t.0, &app.lib, &save, "trial-pass")?;
    let mut damaged = fs::read(&save)?;
    assert_eq!(&damaged[..4], b"MSR2");
    *damaged.last_mut().unwrap() ^= 1;
    let broken = t.0.join("damaged.msr");
    fs::write(&broken, &damaged)?;
    let old = app.lib.clone();
    let original_count = fs::read_dir(&t.0)?.count();
    assert!(backup::restore(&t.0, &mut app.lib, &broken, "trial-pass").is_err());
    assert_eq!(old, app.lib);
    assert_eq!(fs::read_dir(&t.0)?.count(), original_count);
    backup::restore(&t.0, &mut app.lib, &save, "trial-pass")?;
    let names = archive::all(&t.0, &app.lib)?;
    assert_eq!(names.len(), 2);
    for f in names {
        assert_eq!(archive::info(&app.lib, &f).title, "عقد تجريبي");
        assert_eq!(fs::read(t.0.join(f))?, bytes);
    }
    assert_eq!(
        app.lib
            .docs
            .iter()
            .filter(|d| d.trash && d.pages[0].tidy_edges)
            .count(),
        2
    );
    Ok(())
}
#[test]
fn edge_control_is_reversible_and_hd_is_bounded() -> Result<()> {
    let t = Temp::new("edges");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    run(&mut a, "quickedit:1,0", "")?;
    run(&mut a, "edges", "")?;
    assert!(a.page()?.tidy_edges);
    run(&mut a, "undo", "")?;
    assert!(!a.page()?.tidy_edges);
    run(&mut a, "redo", "")?;
    run(&mut a, "preset:0", "")?;
    assert!(!a.page()?.tidy_edges);
    run(&mut a, "preset:17", "")?;
    let page = a.page()?.clone();
    let mut full = page.clone();
    full.crop = geometry::FULL;
    let src = RgbImage::from_pixel(200, 125, Rgb([120, 178, 211]));
    jpeg(&original(&t.0, page.id), &src, 95)?;
    assert_eq!(full.render(&t.0, 1800, true)?.dimensions(), (600, 375));
    Ok(())
}

#[test]
fn local_gate_separate_from_backup_and_filter_browser() -> Result<()> {
    let t = Temp::new("pass");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    run(&mut a, "quickedit:1,0", "")?;
    run(&mut a, "looks", "")?;
    assert_eq!(a.screen, Screen::Filters);
    run(&mut a, "choose:16", "")?;
    assert_eq!(a.screen, Screen::Edit);
    assert_eq!(a.page()?.adjust.mode, 16);
    run(&mut a, "undo", "")?;
    run(&mut a, "apply", "")?;
    run(&mut a, "organizer", "")?;
    run(&mut a, "grid", "")?;
    assert!(a.lib.grid);
    run(&mut a, "settings", "")?;
    run(&mut a, "archive_lock", "")?;
    let key = "sample-local-only";
    run(&mut a, "pass_set", key)?;
    assert!(a.event("pass_set", "not-matching").is_err());
    run(&mut a, "pass_set", key)?;
    let raw = fs::read_to_string(t.0.join("library.json"))?;
    assert!(!raw.contains(key));
    let mut b = App::load(&t.0)?;
    assert_eq!(b.screen, Screen::UnlockArchive);
    assert!(b.event("archive", "").is_err());
    assert!(b.event("pass_open", "no").is_err());
    run(&mut b, "pass_open", key)?;
    run(&mut b, "settings", "")?;
    run(&mut b, "archive_lock", "")?;
    run(&mut b, "pass_set", key)?;
    assert!(App::load(&t.0)?.lib.access.is_none());
    Ok(())
}

#[test]
fn dragged_face_matches_saved_pdf_and_guides() -> Result<()> {
    let t = Temp::new("card-canvas");
    let mut app = App::load(&t.0)?;
    run(&mut app, "democards", "")?;
    run(&mut app, "preview", "")?;
    assert_eq!(app.frames.len(), 3);
    assert!(app.frames.iter().all(|(name, _)| name.starts_with("face-")));
    run(&mut app, "marks", "")?;
    let old = run(&mut app, "save", "")?;
    for (tag, coords) in [
        ("place:1,0", "10,110"),
        ("place:0,5", "5,100"),
        ("place:0,0", "NaN,8"),
        ("place:0,0", "17,10"),
    ] {
        assert!(app.event(tag, coords).is_err());
    }
    assert!(!app.output.is_empty());
    run(&mut app, "place:0,0", "60,170")?;
    assert!(app.output.is_empty() && app.frames.is_empty());
    run(&mut app, "slider:7", "50")?;
    assert!(app.frames.is_empty());
    run(&mut app, "slider:6", "40")?;
    let loaded = App::load(&t.0)?;
    assert_eq!(
        pdf::plan(&loaded.lib, None)?[0][0].rect,
        [60., 170., 85.60, 53.98]
    );
    let new = run(&mut app, "save", "")?;
    assert_ne!(old, new);
    let file = t.0.join(new.strip_prefix("save:").unwrap());
    let status = Command::new("pdftoppm")
        .args(["-png", "-r", "254", "-singlefile", "-f", "1"])
        .arg(file)
        .arg(t.0.join("marks"))
        .status()?;
    assert!(status.success());
    let bitmap = image::open(t.0.join("marks.png"))?.into_luma8();
    // 10 px/mm. All eight vector guides should be visible on the actual PDF.
    for [x, y, u, v] in pdf::marks([60., 170., 85.60, 53.98]) {
        let hits = (1..35)
            .filter(|i| {
                let f = *i as f32 / 35.;
                let (x, y) = (
                    ((x + (u - x) * f) * 10.).round() as i32,
                    ((y + (v - y) * f) * 10.).round() as i32,
                );
                (-1..=1).any(|d| bitmap.get_pixel((x + d) as u32, (y + d) as u32)[0] < 80)
            })
            .count();
        assert!(hits >= 31, "missing PDF trim line at {x},{y}: {hits}");
    }
    assert_eq!(bitmap.get_pixel(1550, 350)[0], 255);
    assert!((1750..2180)
        .step_by(10)
        .any(|y| bitmap.get_pixel(1020, y)[0] < 185));
    run(&mut app, "layout_reset", "")?;
    assert!(app.lib.layout.is_empty());
    Ok(())
}
#[test]
fn card_moves_stay_on_the_selected_sheet_and_copy() -> Result<()> {
    let t = Temp::new("copies-placement");
    let mut app = App::load(&t.0)?;
    run(&mut app, "democards", "")?;
    app.lib.docs[0].copies = 6;
    app.lib.docs[1].selected = false;
    run(&mut app, "preview", "")?;
    assert_eq!(app.frames.len(), 2);
    let first = pdf::plan(&app.lib, None)?[0][0].rect;
    run(&mut app, "sheet:1", "")?;
    run(&mut app, "place:1,0", "200,999")?;
    let sheets = pdf::plan(&app.lib, None)?;
    assert_eq!(sheets[0][0].rect, first);
    assert!((sheets[1][0].rect[0] - 121.4).abs() < 0.001);
    assert!((sheets[1][0].rect[1] - 240.02).abs() < 0.001);
    run(&mut app, "book:1", "")?;
    assert!(app.event("place:1,0", "10,200").is_err());
    Ok(())
}

#[test]
fn half_millimetre_spacing_reuses_faces_and_survives_reload() -> Result<()> {
    let t = Temp::new("spacing");
    let mut app = App::load(&t.0)?;
    run(&mut app, "democards", "")?;
    app.lib.docs[0].copies = 2;
    app.lib.docs[1].selected = false;
    run(&mut app, "preview", "")?;
    run(&mut app, "place:0,2", "100,170")?;
    run(&mut app, "slider:6", "40")?;
    assert_eq!(pdf::plan(&app.lib, None)?[0][2].rect[1], 170.);
    run(&mut app, "slider:6", "43")?;
    assert!(app.frames.is_empty());
    assert!(app.lib.layout.is_empty());
    assert_eq!(app.lib.spacing(), 6.5);
    let reopened = App::load(&t.0)?;
    let plan = pdf::plan(&reopened.lib, None)?;
    let sheet = &plan[0];
    assert_eq!(sheet.len(), 4);
    assert!((sheet[0].rect[0] - sheet[1].rect[0] - sheet[1].rect[2] - 6.5).abs() < 0.001);
    assert!((sheet[2].rect[1] - sheet[0].rect[1] - sheet[0].rect[3] - 6.5).abs() < 0.001);
    assert_eq!(
        app.warn.matches("راجع أطراف").count(),
        usize::from(app.warn.contains("راجع أطراف"))
    );
    // Before half-steps, a 6 mm setting had no gap_half field.
    let mut old = serde_json::to_value(&app.lib)?;
    old.as_object_mut().unwrap().remove("gap_half");
    let old: Library = serde_json::from_value(old)?;
    assert_eq!(old.spacing(), 6.);
    Ok(())
}

#[test]
fn spacing_reflows_all_pages_when_a_row_no_longer_fits() -> Result<()> {
    let t = Temp::new("spacing-breaks");
    let mut app = App::load(&t.0)?;
    run(&mut app, "democards", "")?;
    app.lib.docs[0].copies = 5;
    app.lib.docs[1].selected = false;
    app.lib.set_gap(0);
    run(&mut app, "preview", "")?;
    assert_eq!(pdf::plan(&app.lib, None)?[0].len(), 10);
    run(&mut app, "slider:6", "100")?;
    let sheets = pdf::plan(&app.lib, None)?;
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[0].len(), 8);
    assert_eq!(sheets[1].len(), 2);
    assert!(!app.frames.is_empty());
    run(&mut app, "sheet:1", "")?;
    run(&mut app, "slider:6", "0")?;
    assert_eq!(app.sheet, 0);
    assert_eq!(pdf::plan(&app.lib, None)?.len(), 1);
    Ok(())
}

#[test]
fn templates_pack_ruler_and_rotated_a5_match_pdf() -> Result<()> {
    let t = Temp::new("print10");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    run(&mut a, "book:1", "")?;
    run(&mut a, "size", "[88.2,55.0]")?;
    assert!(a.event("size", "[0,55]").is_err());
    run(&mut a, "preview", "")?;
    run(&mut a, "paper_options", "")?;
    run(&mut a, "paper:1", "")?;
    run(&mut a, "paper_flags", "[true,true,true]")?;
    run(&mut a, "ruler_apply", "98")?;
    run(&mut a, "profile_save", "A5")?;
    run(&mut a, "paper:0", "")?;
    run(&mut a, "profile_use", "A5")?;
    run(&mut a, "back", "")?;
    assert_eq!(a.lib.calibration, 2);
    assert_eq!(a.lib.scale_points(), 10204);
    run(&mut a, "place:0,0", "0,85")?;
    let b = App::load(&t.0)?;
    let s = pdf::plan(&b.lib, Some(1))?;
    assert_eq!(s[0].len(), 2);
    assert_eq!(s[0][0].rect[0], 0.);
    assert!((s[0][0].rect[2] - 89.99928).abs() < 0.001);
    assert_eq!(pdf::dimensions(1, &s[0][0], 0, 0), (210., 148.));
    assert!(!pdf::preflight(&b.lib, Some(1))?.is_empty());
    let file = t.0.join("rotated.pdf");
    pdf::write(&t.0, &b.lib, Some(1), &file)?;
    let result = Command::new("pdfinfo").arg(&file).output()?;
    let info = String::from_utf8(result.stdout)?;
    assert!(
        info.lines()
            .any(|s| s.starts_with("Page size:") && s.contains("595.") && s.contains("419.")),
        "{info}"
    );
    Ok(())
}
#[test]
fn settings_visual_options_and_safe_replacement() -> Result<()> {
    let t = Temp::new("prefs10");
    let mut a = App::load(&t.0)?;
    run(&mut a, "scan_flags", "[false,false,true,true,false]")?;
    run(&mut a, "kind:8", "")?;
    sample(&t.0.join("inbox1.jpg"), 0)?;
    run(&mut a, "import", "inbox1.jpg")?;
    assert_eq!(a.page()?.adjust.mode, 0);
    assert_eq!(a.page()?.crop, geometry::FULL);
    assert!(run(&mut a, "gallery_crop", "")?.contains("quad"));
    let small = "[[0.2,0.2],[0.8,0.2],[0.8,0.8],[0.2,0.8]]";
    assert!(run(&mut a, "candidate", small)?.contains("small"));
    assert_eq!(a.page()?.crop, geometry::FULL);
    run(&mut a, "acceptcrop", "")?;
    run(&mut a, "set_strength", "[22,32,93,18,51,14,50]")?;
    run(&mut a, "default_look", "")?;
    run(&mut a, "apply", "")?;
    let old = a.current()?.pages[0].id;
    for save in [false, true] {
        run(&mut a, "replace_image:0", "gallery")?;
        sample(&t.0.join("inbox2.jpg"), 1)?;
        run(&mut a, "import", "inbox2.jpg")?;
        assert_eq!(a.current()?.pages[0].id, old);
        assert_eq!(a.page()?.haze, Some(93));
        assert_eq!(a.page()?.adjust.values[1], 22);
        run(&mut a, "acceptcrop", "")?;
        run(&mut a, if save { "apply" } else { "back" }, "")?;
    }
    let b = App::load(&t.0)?;
    assert!(b.lib.prefs.steady && b.lib.prefs.burst);
    assert_ne!(b.current()?.pages[0].id, old);
    assert!(b.lib.docs.iter().any(|d| d.trash && d.pages[0].id == old));
    Ok(())
}
#[test]
fn shared_rows_reorder_and_legacy_saved_raster() -> Result<()> {
    let t = Temp::new("legacy10");
    let mut a = App::load(&t.0)?;
    let stage = t.0.join("stage");
    let dir = stage.join("documents/doc");
    fs::create_dir_all(&dir)?;
    sample(&dir.join("page.jpg"), 2)?;
    let metadata = r#"{"docs":[{"folder":"doc","pages":["page.jpg"],"member":"A","category":"البطاقة الوطنية","title":"A","date":100}],"pdfs":[]}"#;
    mustamsakati::legacy::import(&t.0, &mut a.lib, &stage, metadata)?;
    a.lib.docs[0].selected = true;
    let other = a.lib.create(1);
    let f = t.0.join("inbox.jpg");
    sample(&f, 1)?;
    a.lib.add(&t.0, other, &f)?;
    let s = pdf::plan(&a.lib, None)?;
    assert_eq!(s[0][0].rect[1], s[0][1].rect[1]);
    assert_eq!(s[0][0].page.adjust.mode, 0);
    a.screen = Screen::Order;
    run(&mut a, "relocate:1", "0")?;
    assert_eq!(a.lib.docs[0].id, other);
    Ok(())
}

#[test]
fn recrop_with_masks_must_redraw_before_export() -> Result<()> {
    let t = Temp::new("secure10");
    let mut a = App::load(&t.0)?;
    run(&mut a, "kind:8", "")?;
    sample(&t.0.join("inbox1.tmp"), 1)?;
    run(&mut a, "import", "inbox1.tmp")?;
    run(&mut a, "full", "")?;
    run(&mut a, "acceptcrop", "")?;
    run(&mut a, "mask", "")?;
    run(&mut a, "maskpoint", "0.12,0.12,0.55,0.55")?;
    run(&mut a, "back", "")?;
    run(&mut a, "apply", "")?;
    run(&mut a, "edit:0", "")?;
    assert!(run(&mut a, "crop", "")?.contains("redraw"));
    run(&mut a, "redraw_crop", "")?;
    run(
        &mut a,
        "candidate",
        "[[0.04,0.04],[0.96,0.04],[0.96,0.96],[0.04,0.96]]",
    )?;
    run(&mut a, "undo", "")?;
    run(&mut a, "redo", "")?;
    run(&mut a, "acceptcrop", "")?;
    assert_eq!(a.screen, Screen::Mask);
    run(&mut a, "back", "")?;
    assert!(a.event("apply", "").is_err() && a.event("jpeg", "").is_err());
    run(&mut a, "mask", "")?;
    run(&mut a, "maskpoint", "0.04,0.04,0.64,0.64")?;
    run(&mut a, "back", "")?;
    let live = a.live_v4([30, 40, 90, 40, 60, 25, 50]).unwrap();
    assert_eq!(
        live.get_pixel(live.width() / 3, live.height() / 3).0,
        [0; 3]
    );
    run(&mut a, "apply", "")?;
    Ok(())
}

#[test]
fn sheet_templates_save_draft_and_leave_active_paper_unchanged() -> Result<()> {
    let t = Temp::new("draft_template");
    let mut a = App::load(&t.0)?;
    run(&mut a, "democards", "")?;
    run(&mut a, "book:1", "")?;
    run(&mut a, "preview", "")?;
    run(&mut a, "paper_options", "")?;
    run(&mut a, "paper_flags", "[false,true,true]")?;
    let current = a.lib.template();
    run(&mut a, "profile_store", r#"["بطاقتي",[true,false,false]]"#)?;
    assert_eq!(a.lib.template(), current);
    assert!(a
        .event("profile_store", r#"["  ",[true,true,true]]"#)
        .is_err());
    let b = App::load(&t.0)?;
    let saved = &b.lib.prefs.templates["بطاقتي"];
    assert!(saved.edge && !saved.pack && !saved.landscape);
    run(&mut a, "profile_use", "بطاقتي")?;
    assert_eq!(a.lib.template(), *saved);
    Ok(())
}

#[test]
fn small_crop_confirmation_only_covers_the_same_quad() -> Result<()> {
    let t = Temp::new("crop_confirmation");
    let mut a = App::load(&t.0)?;
    run(&mut a, "scan_flags", "[false,false,false,false,false]")?;
    run(&mut a, "kind:8", "")?;
    sample(&t.0.join("inbox1.jpg"), 0)?;
    run(&mut a, "import", "inbox1.jpg")?;
    let small = "[[0.2,0.2],[0.8,0.2],[0.8,0.8],[0.2,0.8]]";
    assert!(run(&mut a, "candidate", small)?.contains("small"));
    run(&mut a, "candidate:yes", small)?;
    run(
        &mut a,
        "candidate",
        "[[0.2,0.18],[0.8,0.2],[0.8,0.8],[0.2,0.8]]",
    )?;
    assert!(run(&mut a, "acceptcrop", "")?.contains("small"));
    run(&mut a, "candidate", small)?;
    run(&mut a, "acceptcrop", "")?;
    assert_eq!(a.screen, Screen::Edit);
    Ok(())
}

#[test]
fn v4_upgrade_preserves_archive_privacy_and_is_restart_safe() -> Result<()> {
    let t = Temp::new("official-v4");
    let old = t.0.join("documents/doc-1");
    let pdf = t.0.join("saved-pdfs/pdf-1");
    fs::create_dir_all(&old)?;
    fs::create_dir_all(&pdf)?;
    let saved = old.join("scan-001-abc.jpg");
    sample(&saved, 1)?;
    fs::write(old.join("original-001-abc.img"), b"private")?;
    let metadata = r#"{"docs":[{"folder":"doc-1","pages":["scan-001-abc.jpg"],"member":"A","category":"البطاقة الوطنية","title":"بطاقة","date":100,"size":[86.5,54]}],"pdfs":[{"folder":"pdf-1","member":"A","date":222,"title":"contract","locked":true}],"device_lock":true,"gate":"v4:test","secure":true}"#;
    let root = t.0.join("studio-v5");
    assert!(mustamsakati::legacy::upgrade(&t.0, metadata).is_err());
    assert!(saved.exists() && !root.exists());
    fs::write(pdf.join("document.pdf"), b"%PDF-1.7\nfixture")?;
    mustamsakati::legacy::upgrade(&t.0, metadata)?;
    mustamsakati::legacy::upgrade(&t.0, metadata)?;
    let app = App::load(&root)?;
    assert_eq!(app.screen, Screen::Locked);
    assert_eq!(app.lib.access.as_deref(), Some("v4:test"));
    assert_eq!(app.lib.docs.len(), 1);
    let d = &app.lib.docs[0];
    assert_eq!(d.kind, 0);
    assert_eq!(d.size, Some([86.5, 54.]));
    assert_eq!(
        fs::read(&saved)?,
        fs::read(mustamsakati::library::original(&root, d.pages[0].id))?
    );
    assert_eq!(fs::read(old.join("original-001-abc.img"))?, b"private");
    let (key, info) = app.lib.pdfs.iter().next().unwrap();
    assert!(info.locked && key.starts_with("locked"));
    assert_eq!(
        fs::read(root.join(key))?,
        fs::read(pdf.join("document.pdf"))?
    );
    Ok(())
}
#[test]
fn clean_v5_install_does_not_create_sample_data() -> Result<()> {
    let t = Temp::new("official-clean");
    mustamsakati::legacy::upgrade(&t.0, r#"{"docs":[],"pdfs":[]}"#)?;
    let a = App::load(&t.0.join("studio-v5"))?;
    assert!(a.lib.docs.is_empty() && a.lib.pdfs.is_empty() && a.lib.protect);
    assert_eq!(a.screen, Screen::Home);
    Ok(())
}
