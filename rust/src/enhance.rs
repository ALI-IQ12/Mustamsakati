// All settings are nondestructive. The same pipeline renders previews and print pages.
use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Adjust {
    pub mode: u8,
    // illumination, text, microcontrast, noise, color strength, exposure
    pub values: [u8; 6],
}
#[path = "illumination.rs"]
mod illumination;

pub const RECEIVED: usize = 13;
pub const V4: usize = 14;
pub const CLEAN: usize = 15;
pub const PEN: usize = 16;
pub const CARD_HD: usize = 17;
pub const PRESETS: [(&str, Adjust); 18] = [
    (
        "الأصلية",
        Adjust {
            mode: 0,
            values: [0, 0, 0, 0, 50, 50],
        },
    ),
    (
        "تلقائي",
        Adjust {
            mode: 1,
            values: [69, 40, 41, 40, 53, 51],
        },
    ),
    (
        "نص واضح",
        Adjust {
            mode: 2,
            values: [94, 69, 55, 50, 51, 52],
        },
    ),
    (
        "أختام وألوان",
        Adjust {
            mode: 3,
            values: [46, 25, 38, 35, 66, 49],
        },
    ),
    (
        "رمادي",
        Adjust {
            mode: 4,
            values: [76, 44, 46, 44, 50, 52],
        },
    ),
    (
        "أبيض وأسود",
        Adjust {
            mode: 5,
            values: [95, 45, 31, 40, 50, 50],
        },
    ),
    (
        "طبيعي",
        Adjust {
            mode: 6,
            values: [22, 13, 12, 15, 50, 50],
        },
    ),
    (
        "سكنر",
        Adjust {
            mode: 7,
            values: [97, 60, 51, 54, 49, 54],
        },
    ),
    (
        "وضوح عالٍ",
        Adjust {
            mode: 8,
            values: [58, 37, 86, 19, 52, 51],
        },
    ),
    (
        "توازن اللون",
        Adjust {
            mode: 9,
            values: [89, 19, 18, 30, 50, 50],
        },
    ),
    (
        "بطاقة ملونة",
        Adjust {
            mode: 10,
            values: [32, 22, 24, 18, 52, 50],
        },
    ),
    (
        "نص باهت",
        Adjust {
            mode: 11,
            values: [87, 64, 48, 33, 54, 50],
        },
    ),
    (
        "مستند HD",
        Adjust {
            mode: 12,
            values: [96, 55, 42, 28, 50, 50],
        },
    ),
    (
        "ورق مصوّر",
        Adjust {
            mode: RECEIVED as u8,
            values: [99, 59, 57, 62, 50, 50],
        },
    ),
    (
        "محسّن 4",
        Adjust {
            mode: V4 as u8,
            values: [32, 22, 20, 18, 56, 50],
        },
    ),
    (
        "مسح نقي",
        Adjust {
            mode: CLEAN as u8,
            values: [100, 76, 46, 80, 50, 50],
        },
    ),
    (
        "قلم وتوقيع",
        Adjust {
            mode: PEN as u8,
            values: [99, 82, 43, 34, 62, 50],
        },
    ),
    (
        "بطاقة HD",
        Adjust {
            mode: CARD_HD as u8,
            values: [48, 32, 56, 37, 52, 50],
        },
    ),
];
pub const LABELS: [&str; 6] = [
    "تخفيف الظلال",
    "تباين النص",
    "وضوح التفاصيل",
    "تخفيف التشويش",
    "قوة الألوان",
    "الإضاءة",
];
pub fn lum(p: &Rgb<u8>) -> u8 {
    ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19 + 128) >> 8) as u8
}
struct Map {
    data: Vec<f32>,
    step: usize,
    w: usize,
    h: usize,
}
impl Map {
    fn paper(src: &[u8], w: usize, h: usize) -> Self {
        let step = (w.min(h) / 20).max(12);
        let (nx, ny) = (w.div_ceil(step), h.div_ceil(step));
        let mut data = vec![0.; nx * ny];
        for y in 0..ny {
            for x in 0..nx {
                let mut hist = [0usize; 256];
                let mut count = 0;
                for j in y * step..((y + 1) * step).min(h) {
                    for &p in &src[j * w + x * step..j * w + ((x + 1) * step).min(w)] {
                        hist[p as usize] += 1;
                        count += 1;
                    }
                }
                let mut n = 0;
                for (i, &v) in hist.iter().enumerate() {
                    n += v;
                    if n * 100 >= count * 88 {
                        data[y * nx + x] = i as f32;
                        break;
                    }
                }
            }
        }
        // Clamp dark cells against neighbours so a photo or solid seal is not treated as shadow.
        let raw = data.clone();
        for y in 0..ny {
            for x in 0..nx {
                let (mut sum, mut weight, mut peak) = (0., 0., 0f32);
                for j in y.saturating_sub(1)..=(y + 1).min(ny - 1) {
                    for i in x.saturating_sub(1)..=(x + 1).min(nx - 1) {
                        let k = if j == y && i == x { 6. } else { 1. };
                        let v = raw[j * nx + i];
                        peak = peak.max(v);
                        sum += k * v;
                        weight += k;
                    }
                }
                data[y * nx + x] = (sum / weight).max(peak - 52.).clamp(95., 250.);
            }
        }
        Self {
            data,
            step,
            w: nx,
            h: ny,
        }
    }
    fn at(&self, x: usize, y: usize) -> f32 {
        let fx = ((x as f32 + 0.5) / self.step as f32 - 0.5).max(0.);
        let fy = ((y as f32 + 0.5) / self.step as f32 - 0.5).max(0.);
        let (i, j) = (fx as usize, fy as usize);
        let u = fx.fract();
        let v = fy.fract();
        let row = |r| {
            self.data[r * self.w + i] * (1. - u)
                + self.data[r * self.w + (i + 1).min(self.w - 1)] * u
        };
        row(j) * (1. - v) + row((j + 1).min(self.h - 1)) * v
    }
}
// Estimate a mild paper tint only from bright, near-neutral areas.
// Color-heavy cards and seals are excluded from the estimate.
fn paper_tint(img: &RgbImage, gray: &[u8]) -> [f32; 3] {
    let mut sum = [0f32; 3];
    let mut n = 0;
    for (p, &l) in img.pixels().zip(gray).step_by(11) {
        if l < 145 || p.0.iter().max().unwrap() - p.0.iter().min().unwrap() > 42 {
            continue;
        }
        for (i, c) in p.0.iter().enumerate() {
            sum[i] += *c as f32 - l as f32;
        }
        n += 1;
    }
    if n < 64 || n * 110 < gray.len() {
        return [0.; 3];
    }
    sum.map(|v| (v / n as f32).clamp(-22., 22.))
}
pub fn apply(img: &mut RgbImage, settings: Adjust) {
    apply_custom(img, settings, None)
}
pub fn apply_custom(img: &mut RgbImage, settings: Adjust, _haze: Option<u8>) {
    if settings == PRESETS[0].1 || img.is_empty() {
        return;
    }
    #[cfg(target_os = "android")]
    if settings.mode as usize == V4
        && crate::android_vision::enhance(img, settings, _haze.unwrap_or(settings.values[1] / 2))
    {
        return;
    }
    if settings.mode == 1 {
        // Prefer the paper model only where a neutral writing surface dominates.
        let mut total = 0;
        let mut likely = 0;
        for p in img.pixels().step_by((img.as_raw().len() / 12000).max(1)) {
            total += 1;
            if lum(p) >= 128 && p.0.iter().max().unwrap() - p.0.iter().min().unwrap() < 53 {
                likely += 1;
            }
        }
        if likely * 100 > total * 64 {
            return illumination::restore(img, settings);
        }
    }
    if matches!(
        settings.mode as usize,
        2 | 3 | 7 | 11 | 12 | RECEIVED | CLEAN | PEN | CARD_HD
    ) {
        return illumination::restore(img, settings);
    }
    let [shadows, ink, sharp, noise, color, ev] = settings.values.map(|x| x.min(100) as f32 / 100.);
    let (w, h) = (img.width() as usize, img.height() as usize);
    let gray: Vec<u8> = img.pixels().map(lum).collect();
    let paper = Map::paper(&gray, w, h);
    let tint = if matches!(settings.mode, 1 | 9) {
        paper_tint(img, &gray)
    } else {
        [0.; 3]
    };
    let radius = (w.min(h) / 540).clamp(1, 5);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (x, y) = (x as usize, y as usize);
        let i = y * w + x;
        let l = gray[i] as f32;
        let chroma = (*p.0.iter().max().unwrap() - *p.0.iter().min().unwrap()) as f32;
        let protect = (chroma / 54.).min(1.);
        let bg = paper.at(x, y);
        let near = (gray[y * w + x.saturating_sub(1)] as f32
            + gray[y * w + (x + 1).min(w - 1)] as f32
            + gray[y.saturating_sub(1) * w + x] as f32
            + gray[(y + 1).min(h - 1) * w + x] as f32)
            * 0.25;
        let wide = (gray[y * w + x.saturating_sub(radius)] as f32
            + gray[y * w + (x + radius).min(w - 1)] as f32
            + gray[y.saturating_sub(radius) * w + x] as f32
            + gray[(y + radius).min(h - 1) * w + x] as f32)
            * 0.25;
        let detail = l - near;
        // A speck has eight similar neighbours. Never treat part of a thin
        // pen stroke as an isolated defect.
        let speck = noise > 0.
            && x > 0
            && y > 0
            && x + 1 < w
            && y + 1 < h
            && near > 148.
            && (7.0..=24.0).contains(&detail.abs())
            && chroma < 19.
            && [
                i - w - 1,
                i - w,
                i - w + 1,
                i - 1,
                i + 1,
                i + w - 1,
                i + w,
                i + w + 1,
            ]
            .iter()
            .all(|&j| (gray[j] as f32 - near).abs() <= 6.);
        let cleaned = if speck {
            l - detail * noise * 0.8
        } else {
            l - detail * noise * (1. - (detail.abs() / 18.).min(1.)) * (1. - 0.65 * protect)
        };
        if settings.mode == 10 {
            // Conservative card treatment. Limit both the local lift and the
            // final channel shift so seals, portraits and watermarks keep hue.
            let lift = ((238. - bg - 6.) * 0.52).clamp(0., 28.)
                * ((l - 67.) / 79.).clamp(0., 1.)
                * (1. - chroma / 83.).max(0.12);
            let delta = (cleaned - l)
                + ink * ((l - 138.) * 0.074).clamp(-9., 9.)
                + shadows * lift
                + sharp * ((l - near) * 0.65).clamp(-18., 18.)
                + (ev - 0.5) * 135.;
            let adjusted =
                p.0.map(|c| (l + (c as f32 - l) * (color * 2.)).clamp(0., 255.));
            let shift = delta.clamp(
                -adjusted.into_iter().fold(255f32, f32::min),
                255. - adjusted.into_iter().fold(0f32, f32::max),
            );
            p.0 = adjusted.map(|v| (v + shift).round() as u8);
            continue;
        }
        let lift = (248. - bg).max(0.) * (cleaned / bg).clamp(0., 1.).powi(2);
        // Limit local whitening inside portraits and solid dark graphics.
        let neutral = ((bg - 93.) / 44.).clamp(0., 1.);
        let paper_weight = neutral * neutral * (3. - 2. * neutral);
        let ink_weight = ((cleaned - 56.) / 75.).clamp(0., 1.);
        let mut out = cleaned + shadows * lift * paper_weight * ink_weight * (1. - 0.89 * protect);
        let contrast = (out - 170.) * (1. - ((out - 125.) / 133.).powi(2)).max(0.);
        out += ink * contrast * 0.85 * (1. - 0.8 * protect);
        if !speck {
            out += sharp
                * ((cleaned - wide) * 0.9 + detail * 0.30).clamp(-32., 23.)
                * (detail.abs() / 9.).min(1.);
        }
        out += (ev - 0.5) * 150.;
        if settings.mode == 5 {
            let threshold = (228.0 + shadows * (bg - 228.0)) * (0.74 + 0.19 * ink);
            out = if cleaned + (ev - 0.5) * 150. + sharp * detail.clamp(-16., 16.) >= threshold {
                255.
            } else {
                0.
            };
        }
        let sat = if matches!(settings.mode, 4 | 5) {
            0.
        } else {
            color * 2.
        };
        let balance = shadows * (1. - protect * protect) * (l / 170.).min(1.);
        for (i, c) in p.0.iter_mut().enumerate() {
            *c = (out + (*c as f32 - l - tint[i] * balance) * sat)
                .round()
                .clamp(0., 255.) as u8;
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Quality {
    pub light: u8,
    pub detail: u8,
    pub hash: u64,
}
pub fn quality(im: &RgbImage) -> Quality {
    let a = image::imageops::thumbnail(im, 256, 256);
    let mut detail = 0u64;
    let mut light = 0u64;
    for (x, y, p) in a.enumerate_pixels() {
        let v = lum(p);
        light += v as u64;
        if x > 0 && y > 0 {
            detail += (v.abs_diff(lum(a.get_pixel(x - 1, y))) as u64).min(70);
            detail += (v.abs_diff(lum(a.get_pixel(x, y - 1))) as u64).min(70);
        }
    }
    let sm = image::imageops::thumbnail(im, 9, 8);
    let mut hash = 0;
    for y in 0..8 {
        for x in 0..8 {
            hash = (hash << 1) | u64::from(lum(sm.get_pixel(x, y)) > lum(sm.get_pixel(x + 1, y)));
        }
    }
    Quality {
        light: (light / 65536) as u8,
        detail: (detail * 7 / 65536).min(100) as u8,
        hash,
    }
}

// Focus score for identically framed burst shots, down-weighting clipping and noise.
pub fn sharpness(gray: &[u8], w: usize, h: usize) -> f64 {
    if w < 4 || h < 4 || gray.len() != w * h {
        return 0.;
    }
    let mut strength = 0u64;
    let mut clipped = 0u64;
    let mut count = 0u64;
    for y in (h / 10).max(1)..(h - h / 10).min(h - 1) {
        for x in (w / 10).max(1)..(w - w / 10).min(w - 1) {
            let i = y * w + x;
            let a = gray[i] as i32;
            let lap = (4 * a
                - gray[i - 1] as i32
                - gray[i + 1] as i32
                - gray[i - w] as i32
                - gray[i + w] as i32)
                .unsigned_abs();
            strength += lap.saturating_sub(16).min(128) as u64;
            clipped += u64::from(!(6..=249).contains(&a));
            count += 1;
        }
    }
    strength as f64 / count as f64 * (1. - 0.4 * clipped as f64 / count as f64)
}
