use crate::{
    enhance::{self, Adjust, Quality, PRESETS},
    geometry::{self, Quad},
};
use anyhow::{ensure, Context, Result};
use image::{
    codecs::jpeg::JpegEncoder, imageops, DynamicImage, ImageDecoder, ImageReader, RgbImage,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::BufWriter,
    path::{Path, PathBuf},
};
pub const KINDS: [&str; 9] = [
    "البطاقة الوطنية",
    "بطاقة السكن",
    "جواز السفر",
    "البطاقة التموينية",
    "الباج الوظيفي",
    "البطاقة البنكية",
    "سنوية السيارة",
    "إجازة السوق",
    "عقد أو مستند رسمي",
];
pub const PAPERS: [(&str, f32, f32); 3] = [
    ("A4", 210., 297.),
    ("A5", 148., 210.),
    ("Letter", 215.9, 279.4),
];
pub fn is_card(k: usize) -> bool {
    !matches!(k, 2 | 3 | 8)
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Page {
    pub id: u64,
    pub angle: u8,
    pub crop: Quad,
    #[serde(default)]
    pub keep_ratio: bool,
    #[serde(default)]
    pub tidy_edges: bool,
    #[serde(default)]
    pub visual: Option<(u64, [u8; 3])>,
    pub adjust: Adjust,
    #[serde(default)]
    pub haze: Option<u8>,
    pub quality: Quality,
    pub masks: Vec<[f64; 4]>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Doc {
    pub id: u64,
    pub name: String,
    pub kind: usize,
    #[serde(default)]
    pub size: Option<[f32; 2]>,
    pub copies: u8,
    pub selected: bool,
    pub favorite: bool,
    #[serde(default)]
    pub folder: String,
    pub trash: bool,
    pub pages: Vec<Page>,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Library {
    #[serde(default)]
    pub prefs: crate::options::Preferences,
    #[serde(default)]
    pub access: Option<String>,
    #[serde(default)]
    pub grid: bool,
    #[serde(default)]
    pub pdfs: std::collections::BTreeMap<String, crate::archive::Info>,
    #[serde(default)]
    pub demos: Vec<u64>,
    #[serde(default)]
    pub quick: bool,
    #[serde(default)]
    pub layout_owner: Option<u64>,
    #[serde(default)]
    pub layout: Vec<(usize, usize, f32, f32)>,
    #[serde(default)]
    pub radius: u8,
    #[serde(default)]
    pub calibration: i8,
    #[serde(default)]
    pub fine: i8,
    #[serde(default)]
    pub font: u8,
    #[serde(default)]
    pub accent: Option<usize>,
    #[serde(default)]
    pub compact: bool,
    #[serde(default)]
    pub marks: bool,
    pub docs: Vec<Doc>,
    pub next: u64,
    pub active: Option<u64>,
    pub theme: usize,
    pub night: bool,
    pub paper: usize,
    pub gap: u8,
    // Keep the old integer field for libraries and backups from earlier builds.
    #[serde(default)]
    pub gap_half: bool,
    pub protect: bool,
    pub ask_unlock: bool,
    pub pending: Option<u64>,
}
pub fn original(root: &Path, id: u64) -> PathBuf {
    root.join(format!("image-{id}.dat"))
}
pub fn thumbnail(root: &Path, id: u64) -> PathBuf {
    root.join(format!("thumb-{id}.jpg"))
}
pub fn load_photo(path: &Path, max: u32) -> Result<RgbImage> {
    ensure!(
        fs::metadata(path)?.len() <= 48 * 1024 * 1024,
        "الصورة أكبر من 48 ميغابايت"
    );
    let decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder();
    #[cfg(target_os = "android")]
    if decoder
        .as_ref()
        .map(|d| {
            let (w, h) = d.dimensions();
            u64::from(w) * u64::from(h) > 36_000_000 || w.max(h) > 16384
        })
        .unwrap_or(true)
    {
        return crate::android_vision::decode(path, max)
            .context("تعذّر تصغير الصورة أو قراءة تنسيقها");
    }
    let mut dec = decoder?;
    let (w, h) = dec.dimensions();
    ensure!(
        w.min(h) >= 16 && w.max(h) <= 16384 && w as u64 * h as u64 <= 36_000_000,
        "أبعاد الصورة غير مدعومة"
    );
    let orientation = dec
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut im = DynamicImage::from_decoder(dec)?;
    if w.max(h) > max {
        im = im.resize(max, max, imageops::FilterType::Triangle);
    }
    im.apply_orientation(orientation);
    if im.color().has_alpha() {
        let rgba = im.into_rgba8();
        return Ok(RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
            let p = rgba.get_pixel(x, y);
            let alpha = p[3] as u32;
            image::Rgb([0, 1, 2].map(|i| ((p[i] as u32 * alpha + 255 * (255 - alpha)) / 255) as u8))
        }));
    }
    Ok(im.into_rgb8())
}
pub fn jpeg(path: &Path, im: &RgbImage, q: u8) -> Result<()> {
    use std::io::Write;
    let mut out = BufWriter::new(File::create(path)?);
    JpegEncoder::new_with_quality(&mut out, q).encode_image(im)?;
    out.flush()?;
    Ok(())
}
// Only a non-reversible thumbnail descriptor is stored with the page.
// Low-texture images are ambiguous and never trigger warnings.
fn descriptor(im: &RgbImage) -> Option<(u64, [u8; 3])> {
    let tiny = imageops::thumbnail(im, 9, 8);
    let mut bits = 0u64;
    let mut texture = 0;
    let mut mean = [0u32; 3];
    for y in 0..8 {
        for x in 0..8 {
            let p = tiny.get_pixel(x, y);
            let v = enhance::lum(p);
            let u = enhance::lum(tiny.get_pixel(x + 1, y));
            bits = (bits << 1) | u64::from(v > u);
            if v.abs_diff(u) > 8 {
                texture += 1;
            }
            for i in 0..3 {
                mean[i] += p[i] as u32;
            }
        }
    }
    (texture >= 8).then_some((bits, mean.map(|n| (n / 64) as u8)))
}
impl Page {
    pub fn at_frame_edge(&self) -> bool {
        self.crop != geometry::FULL
            && self
                .crop
                .iter()
                .flatten()
                .any(|&z| !(0.004..=0.996).contains(&z))
    }
    pub fn render(&self, root: &Path, max: u32, enhanced: bool) -> Result<RgbImage> {
        let src = load_photo(&original(root, self.id), max)?;
        let limit = (enhanced
            && matches!(
                self.adjust.mode as usize,
                12 | enhance::RECEIVED | enhance::CLEAN | enhance::PEN | enhance::CARD_HD
            )
            && max >= 1800)
            .then_some(max);
        Ok(self.render_at(src, enhanced, limit))
    }
    pub fn render_from(&self, src: RgbImage, enhanced: bool) -> RgbImage {
        self.render_at(src, enhanced, None)
    }
    fn render_at(&self, src: RgbImage, enhanced: bool, limit: Option<u32>) -> RgbImage {
        let mut im = if limit.is_some() && self.adjust.mode as usize >= enhance::CLEAN {
            geometry::warp_hd(src, self.crop, limit, 3.)
        } else {
            geometry::warp(src, self.crop, limit)
        };
        im = match self.angle % 4 {
            1 => imageops::rotate90(&im),
            2 => imageops::rotate180(&im),
            3 => imageops::rotate270(&im),
            _ => im,
        };
        if enhanced {
            self.process(&mut im, self.adjust);
        }
        self.mask(&mut im);
        im
    }
    pub fn process(&self, im: &mut RgbImage, settings: Adjust) {
        if self.tidy_edges {
            crate::margins::clean(im);
        }
        enhance::apply_custom(im, settings, self.haze);
    }
    pub fn mask(&self, im: &mut RgbImage) {
        for &[a, b, c, d] in &self.masks {
            let (w, h) = im.dimensions();
            for y in (b * h as f64) as u32..((d * h as f64).ceil() as u32).min(h) {
                for x in (a * w as f64) as u32..((c * w as f64).ceil() as u32).min(w) {
                    im.put_pixel(x, y, image::Rgb([0; 3]));
                }
            }
        }
    }
    pub fn rotate(&mut self) {
        self.angle = (self.angle + 1) % 4;
        for m in &mut self.masks {
            let [a, b, c, d] = *m;
            *m = [1. - d, a, 1. - b, c];
        }
    }
    pub fn refresh(&self, root: &Path) -> Result<()> {
        let img = self.render(root, 300, true)?;
        jpeg(&thumbnail(root, self.id), &img, 87)
    }
}
pub fn reorder<T>(items: &mut [T], from: usize, to: usize) -> Result<()> {
    ensure!(from < items.len() && to < items.len(), "موضع غير صالح");
    if from < to {
        items[from..=to].rotate_left(1)
    } else {
        items[to..=from].rotate_right(1)
    }
    Ok(())
}
impl Library {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("library.json");
        if !path.exists() {
            return Ok(Self {
                theme: 1,
                radius: 32,
                protect: true,
                gap: 6,
                ..Self::default()
            });
        }
        let bytes = fs::read(path)?;
        let mut data: Self = serde_json::from_slice(&bytes)?;
        if !data.layout.is_empty() && !bytes.windows(7).any(|w| w == b"\"prefs\"") {
            data.prefs.separate = true;
            data.prefs.portrait = true;
        }
        data.validate()?;
        Ok(data)
    }
    pub fn gap_steps(&self) -> u8 {
        self.gap
            .saturating_mul(2)
            .saturating_add(self.gap_half as u8)
    }
    pub fn spacing(&self) -> f32 {
        self.gap_steps() as f32 * 0.5
    }
    pub fn set_gap(&mut self, steps: u8) {
        let steps = steps.min(30);
        self.gap = steps / 2;
        self.gap_half = steps % 2 == 1;
    }
    pub fn validate(&self) -> Result<()> {
        self.prefs.validate()?;
        ensure!(
            self.font <= 3
                && self.accent.unwrap_or(0) < 8
                && self.radius <= 100
                && (-5..=5).contains(&self.calibration)
                && (-50..=50).contains(&self.fine)
                && (9500..=10500).contains(&self.scale_points())
                && self.theme < 3
                && self.paper < 3
                && self.gap_steps() <= 30
                && self.next < u64::MAX,
            "إعدادات غير صالحة"
        );
        for (name, data) in &self.pdfs {
            ensure!(
                crate::archive::valid(name) && name.starts_with("locked") == data.locked,
                "ملف PDF غير صالح"
            );
            crate::archive::validate(data)?;
        }
        let mut ids = std::collections::HashSet::new();
        for d in &self.docs {
            ensure!(
                d.kind < 9
                    && d.size.is_none_or(crate::options::size_ok)
                    && d.id > 0
                    && d.id <= self.next
                    && ids.insert(d.id)
                    && (1..=20).contains(&d.copies),
                "مستند غير صالح"
            );
            for p in &d.pages {
                ensure!(
                    p.id > 0
                        && p.id <= self.next
                        && ids.insert(p.id)
                        && geometry::valid(&p.crop)
                        && p.angle < 4
                        && p.haze.unwrap_or_default() <= 100
                        && (p.adjust.mode as usize) < PRESETS.len()
                        && p.adjust.values.iter().all(|v| *v <= 100)
                        && p.masks
                            .iter()
                            .all(|m| m.iter().all(|v| (0.0..=1.).contains(v))
                                && m[0] < m[2]
                                && m[1] < m[3]),
                    "صفحة غير صالحة"
                );
            }
        }
        Ok(())
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        self.validate()?;
        let part = root.join("library.tmp");
        fs::write(&part, serde_json::to_vec(self)?)?;
        fs::rename(part, root.join("library.json"))?;
        Ok(())
    }
    pub fn create(&mut self, k: usize) -> u64 {
        self.layout.clear();
        self.next += 1;
        self.docs.push(Doc {
            id: self.next,
            kind: k,
            size: None,
            name: KINDS[k].to_owned(),
            copies: 1,
            selected: true,
            favorite: false,
            folder: String::new(),
            trash: false,
            pages: vec![],
        });
        self.active = Some(self.next);
        self.next
    }
    pub fn doc(&self, id: u64) -> Result<&Doc> {
        self.docs
            .iter()
            .find(|d| d.id == id)
            .context("لم يتم العثور على المستند")
    }
    pub fn edit(&mut self, id: u64) -> Result<&mut Doc> {
        self.docs
            .iter_mut()
            .find(|d| d.id == id)
            .context("لم يتم العثور على المستند")
    }
    pub fn add(&mut self, root: &Path, id: u64, path: &Path) -> Result<()> {
        let kind = self.doc(id)?.kind;
        let im = load_photo(path, if kind == 8 { 1280 } else { 840 })
            .context("تعذرت قراءة الصورة. جرّب JPEG أو PNG أو WebP")?;
        let crop = if self.prefs.manual_edges {
            geometry::FULL
        } else {
            let native = geometry::document_candidates(&im, is_card(kind), kind == 8);
            crate::vision::auto(&im, is_card(kind), native)
                .first()
                .copied()
                .unwrap_or(geometry::FULL)
        };
        // A close-up landscape ID may arrive through the document picker.
        // Preserve the portrait and printed colors in that case.
        let close_card = im.width() > im.height()
            && (1.40..1.81).contains(&(im.width() as f64 / im.height() as f64))
            && crate::surface::area(crop) > 0.83;
        let filter = if is_card(kind) || (kind == 8 && close_card) {
            enhance::CARD_HD
        } else if kind == 8 {
            enhance::RECEIVED
        } else {
            1
        };
        self.layout.clear();
        self.next += 1;
        let (adjust, haze) = if self.prefs.original {
            (PRESETS[0].1, None)
        } else {
            self.prefs.defaults.unwrap_or((PRESETS[filter].1, None))
        };
        let page = Page {
            id: self.next,
            angle: 0,
            keep_ratio: false,
            tidy_edges: false,
            visual: descriptor(&im),
            crop,
            adjust,
            haze,
            quality: enhance::quality(&im),
            masks: vec![],
        };
        let dest = original(root, page.id);
        fs::copy(path, &dest)?;
        // Use the already decoded, correctly oriented frame for the list thumbnail.
        let (w, h) = im.dimensions();
        let max = w.max(h);
        let thumb = imageops::thumbnail(&im, (w * 320 / max).max(2), (h * 320 / max).max(2));
        let preview = page.render_from(thumb, true);
        if let Err(e) = jpeg(&thumbnail(root, page.id), &preview, 87) {
            let _ = fs::remove_file(dest);
            return Err(e);
        }
        self.edit(id)?.pages.push(page);
        Ok(())
    }
    pub fn has_similar(&self, page: &Page) -> bool {
        let Some((a, rgb)) = page.visual else {
            return false;
        };
        self.docs
            .iter()
            .rev()
            .filter(|d| !d.trash)
            .flat_map(|d| d.pages.iter().rev())
            .filter(|p| p.id < page.id)
            .take(100)
            .any(|p| {
                p.visual.is_some_and(|(b, other)| {
                    (a ^ b).count_ones() <= 4 && (0..3).all(|i| rgb[i].abs_diff(other[i]) <= 10)
                })
            })
    }
    pub fn queue(&self, one: Option<u64>) -> Vec<&Doc> {
        self.docs
            .iter()
            .filter(|d| !d.trash && !d.pages.is_empty() && one.map_or(d.selected, |i| i == d.id))
            .collect()
    }
}
