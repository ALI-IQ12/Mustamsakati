use crate::library::{is_card, Library, Page, PAPERS};
use anyhow::{ensure, Result};
use image::codecs::jpeg::JpegEncoder;
use std::{
    fs::File,
    io::{BufWriter, Seek, Write},
    path::Path,
};
const PT: f32 = 72. / 25.4;
#[derive(Clone, Copy)]
pub struct Placement<'a> {
    pub page: &'a Page,
    pub rect: [f32; 4],
    // Automatic origin before applying manual moves. Used for spacing previews.
    pub slot: [f32; 2],
    pub card: bool,
    pub landscape: bool,
    pub document: bool,
}
pub type Sheet<'a> = Vec<Placement<'a>>;
pub fn plan(lib: &Library, one: Option<u64>) -> Result<Vec<Sheet<'_>>> {
    let (_, pw, ph) = PAPERS[lib.paper];
    let gap = lib.spacing();
    let factor = lib.scale_points() as f32 / 10000.;
    let mut sheets = Vec::new();
    let mut sheet: Sheet = vec![];
    let mut y = 8.;
    let mut start = 0;
    let mut used = 0.;
    let mut row_height: f32 = 0.;
    let mut orientation = false;

    for d in lib.queue(one) {
        let [a, b] = d.size.unwrap_or([85.60, 53.98]);
        let (cw, ch) = (a * factor, b * factor);
        let paired = d.pages.len() >= 2
            && !lib.prefs.portrait
            && 2. * cw + gap + 12. > pw
            && 2. * cw + gap + 12. <= ph
            && ch + 16. <= pw;
        let (w, h) = if paired { (ph, pw) } else { (pw, ph) };
        for _ in 0..d.copies {
            if !is_card(d.kind) || paired != orientation {
                if !sheet.is_empty() {
                    sheets.push(std::mem::take(&mut sheet));
                }
                orientation = paired;
                y = 8.;
                start = 0;
                used = 0.;
                row_height = 0.;
            }
            if !is_card(d.kind) {
                for p in &d.pages {
                    sheets.push(vec![Placement {
                        page: p,
                        rect: if d.kind == 8 {
                            [0., 0., pw, ph]
                        } else {
                            [7., 7., pw - 14., ph - 14.]
                        },
                        slot: [0., 0.],
                        document: d.kind == 8,
                        card: false,
                        landscape: false,
                    }]);
                }
                continue;
            }
            ensure!(
                cw + 6. <= w && ch + 16. <= h,
                "قياس البطاقة لا يتّسع على الورقة"
            );
            let cols = if 2. * cw + gap + 12. <= w { 2 } else { 1 };
            for pair in d.pages.chunks(cols) {
                let width = cw * pair.len() as f32 + gap * (pair.len() - 1) as f32;
                if used > 0.
                    && (lib.prefs.separate || used + gap + width > w - 12. || y + ch > h - 8.)
                {
                    y += row_height + gap;
                    row_height = 0.;
                    used = 0.;
                    start = sheet.len();
                }
                if y + ch > h - 8. || sheet.len() + pair.len() > 32 {
                    if !sheet.is_empty() {
                        sheets.push(std::mem::take(&mut sheet));
                    }
                    y = 8.;
                    start = 0;
                    used = 0.;
                    row_height = 0.;
                }

                if used > 0. {
                    used += gap;
                }
                used += width;
                row_height = row_height.max(ch);
                for p in pair {
                    sheet.push(Placement {
                        page: p,
                        rect: [0., y, cw, ch],
                        slot: [0., y],
                        document: false,
                        card: true,
                        landscape: paired,
                    });
                }
                let mut right = (w + used) * 0.5;
                for item in &mut sheet[start..] {
                    right -= item.rect[2];
                    item.rect[0] = right;
                    item.slot[0] = right;
                    right -= gap;
                }
            }
        }
    }
    if !sheet.is_empty() {
        sheets.push(sheet);
    }
    ensure!(!sheets.is_empty(), "أضف صفحة أولًا");
    let inset = lib.inset();
    if lib.layout_owner == one {
        for &(i, j, x, y) in &lib.layout {
            if let Some(b) = sheets
                .get_mut(i)
                .and_then(|s| s.get_mut(j))
                .filter(|b| b.card)
            {
                let (w, h) = dimensions(lib.paper, b, 0, 0);
                b.rect[0] = x.clamp(inset, w - b.rect[2] - inset);
                b.rect[1] = y.clamp(inset, h - b.rect[3] - inset);
            }
        }
    }
    Ok(sheets)
}
pub fn preflight(lib: &Library, one: Option<u64>) -> Result<Vec<String>> {
    let sheets = plan(lib, one)?;
    let mut out = vec![];
    let mut hashes = std::collections::HashMap::new();
    for d in lib.queue(one) {
        if is_card(d.kind) && d.pages.len() % 2 != 0 {
            out.push(format!("{} · بطاقة دون وجه خلفي", d.name));
        }
        for (j, p) in d.pages.iter().enumerate() {
            let title = format!("{} · {}", d.name, j + 1);
            let mut issues = Vec::new();
            if p.at_frame_edge() {
                issues.push("حافة قريبة من الإطار");
            }
            if p.quality.detail < 10 {
                issues.push("راجع الوضوح");
            }
            if p.quality.light < 80 {
                issues.push("إضاءة ضعيفة");
            }
            if hashes.insert(p.quality.hash, p.id).is_some() {
                issues.push("صورة مكررة محتملة");
            }
            if !issues.is_empty() {
                out.push(format!("{title} · {}", issues.join(" · ")));
            }
        }
    }
    for (i, s) in sheets.iter().enumerate() {
        for (j, b) in s.iter().enumerate().filter(|(_, b)| b.card) {
            let (w, h) = dimensions(lib.paper, b, 0, 0);
            let [x, y, a, c] = b.rect;
            if x < 3. || y < 3. || x + a > w - 3. || y + c > h - 3. {
                out.push(format!("{} · {} · قرب حافة الطباعة", i + 1, j + 1));
            }
            if s[..j].iter().any(|r| {
                let [l, t, u, v] = r.rect;
                x < l + u - 0.0001 && x + a > l + 0.0001 && y < t + v - 0.0001 && y + c > t + 0.0001
            }) {
                out.push(format!("{} · {} · تداخل بطاقات", i + 1, j + 1));
            }
        }
    }
    Ok(out)
}

// Millimetres in both the phone canvas and the exported print stream.
pub const GUIDE_START: f32 = 0.40;
pub const GUIDE_END: f32 = 4.0;
pub const INSET: f32 = 3.;
pub fn marks([x, y, w, h]: [f32; 4]) -> Vec<[f32; 4]> {
    let mut lines = Vec::with_capacity(8);
    for (a, s) in [(x, -1.), (x + w, 1.)] {
        for (b, t) in [(y, -1.), (y + h, 1.)] {
            lines.push([a + GUIDE_START * s, b, a + GUIDE_END * s, b]);
            lines.push([a, b + GUIDE_START * t, a, b + GUIDE_END * t]);
        }
    }
    lines
}
pub fn round_card(im: &mut image::RgbImage, mm: u8, rect: [f32; 4]) {
    let (w, h) = im.dimensions();
    let r = (mm.min(100) as f32 / 10.).min(rect[2].min(rect[3]) * 0.5);
    if r == 0. {
        return;
    }
    let (sx, sy) = (rect[2] / w as f32, rect[3] / h as f32);
    for y in 0..(r / sy).ceil() as u32 {
        for x in 0..(r / sx).ceil() as u32 {
            let d = (r - (x as f32 + 0.5) * sx).hypot(r - (y as f32 + 0.5) * sy);
            let alpha = ((d - r) / sx + 0.5).clamp(0., 1.);
            if alpha > 0. {
                for xx in [x, w - 1 - x] {
                    for yy in [y, h - 1 - y] {
                        for c in &mut im.get_pixel_mut(xx, yy).0 {
                            *c = (*c as f32 * (1. - alpha) + 255. * alpha).round() as u8;
                        }
                    }
                }
            }
        }
    }
}
pub fn dimensions(paper: usize, b: &Placement<'_>, iw: u32, ih: u32) -> (f32, f32) {
    let (_, w, h) = PAPERS[paper];
    if b.landscape || b.document && iw > ih {
        (h, w)
    } else {
        (w, h)
    }
}
pub fn fit(b: &Placement<'_>, iw: u32, ih: u32) -> [f32; 4] {
    let [x, y, mut w, mut h] = b.rect;
    if b.document && iw > ih {
        std::mem::swap(&mut w, &mut h);
    }
    if b.card || b.document && !b.page.keep_ratio {
        return [x, y, w, h];
    }
    let f = (w / iw as f32).min(h / ih as f32);
    let (u, v) = (iw as f32 * f, ih as f32 * f);
    [x + (w - u) / 2., y + (h - v) / 2., u, v]
}
fn start(out: &mut BufWriter<File>, ids: &mut Vec<u64>) -> Result<usize> {
    let id = ids.len();
    ids.push(out.stream_position()?);
    writeln!(out, "{id} 0 obj")?;
    Ok(id)
}
struct Encoded {
    w: u32,
    h: u32,
    jpeg: Vec<u8>,
}
// Plain output stays the default. A private copy is a separate export,
// never a cached unprotected PDF followed by a conversion.
pub trait Options {
    fn overlay(&mut self, _im: &mut image::RgbImage) -> Result<()> {
        Ok(())
    }
    fn stream(&mut self, data: Vec<u8>) -> Result<Vec<u8>> {
        Ok(data)
    }
    fn security(&mut self, _id: usize) -> Result<(String, String)> {
        Ok(Default::default())
    }
}
struct Plain;
impl Options for Plain {}
fn prepare(
    root: &Path,
    b: &Placement<'_>,
    radius: u8,
    options: &mut dyn Options,
) -> Result<Encoded> {
    let mut im = b
        .page
        .render(root, if b.card { 1800 } else { 3200 }, true)?;
    if b.card && (im.height() > im.width()) != (b.rect[3] > b.rect[2]) {
        im = image::imageops::rotate90(&im);
    }
    if b.card {
        round_card(&mut im, radius, b.rect);
    }
    let (w, h) = im.dimensions();
    options.overlay(&mut im)?;
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 94).encode_image(&im)?;
    Ok(Encoded { w, h, jpeg })
}
fn modest(root: &Path, id: u64) -> bool {
    let path = crate::library::original(root, id);
    let Ok(reader) = image::ImageReader::open(path).and_then(|r| r.with_guessed_format()) else {
        return false;
    };
    reader
        .into_dimensions()
        .is_ok_and(|(w, h)| u64::from(w) * u64::from(h) <= 3_200_000)
}
// Encode two small faces concurrently. Large photos stay sequential. Keep only
// xref ids for later copies, so every distinct photograph is encoded once.
pub fn write(root: &Path, lib: &Library, one: Option<u64>, path: &Path) -> Result<usize> {
    write_to(root, lib, one, path, None)
}
pub fn write_to(
    root: &Path,
    lib: &Library,
    one: Option<u64>,
    path: &Path,
    options: Option<&mut dyn Options>,
) -> Result<usize> {
    let standard = options.is_none();
    let mut plain = Plain;
    let options: &mut dyn Options = match options {
        Some(o) => o,
        None => &mut plain,
    };
    let (dictionary, trailer) = options.security(2)?;
    let sheets = plan(lib, one)?;
    let mut out = BufWriter::new(File::create(path)?);
    if !dictionary.is_empty() {
        out.write_all(b"%PDF-2.0\n%\xe2\xe3\xcf\xd3\n")?;
    } else {
        out.write_all(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")?;
    }
    let mut ids = vec![0];
    let mut kids = String::new();
    // Object 1 is the parent, written after all its children.
    ids.push(0);
    if !dictionary.is_empty() {
        let number = start(&mut out, &mut ids)?;
        ensure!(number == 2);
        writeln!(out, "{dictionary}\nendobj")?;
    }
    let mut emitted = std::collections::HashMap::<u64, (usize, u32, u32)>::new();
    for sheet in &sheets {
        let (mut w, mut h) = dimensions(lib.paper, &sheet[0], 0, 0);
        let mut refs = String::new();
        let mut cmds = String::new();
        // Draw guides first. Even when cards touch, a guide can never
        // overprint the next face. The sheet clips strokes at the page edge.
        if lib.marks && sheet.iter().any(|b| b.card) {
            cmds += "q 0.08 G 0.85 w\n";
            for item in sheet.iter().filter(|b| b.card) {
                for [x1, y1, x2, y2] in marks(item.rect) {
                    cmds += &format!(
                        "{:.3} {:.3} m {:.3} {:.3} l S\n",
                        x1 * PT,
                        (h - y1) * PT,
                        x2 * PT,
                        (h - y2) * PT
                    );
                }
            }
            cmds += "Q\n";
        }
        let mut names = std::collections::HashSet::new();
        let mut next = None;
        for (index, b) in sheet.iter().enumerate() {
            let (id, iw, ih) = if let Some(cached) = emitted.get(&b.page.id) {
                *cached
            } else {
                let encoded = if let Some(ready) = next.take() {
                    ready
                } else if let Some(adjacent) = sheet.get(index + 1).filter(|n| {
                    standard && b.card
                        && n.card
                        // JNI-backed presets and Android-only decoders run on
                        // the calling worker, never on an unattached thread.
                        && b.page.adjust.mode as usize != crate::enhance::V4
                        && n.page.adjust.mode as usize != crate::enhance::V4
                        && !emitted.contains_key(&n.page.id)
                        && n.page.id != b.page.id
                        && modest(root, b.page.id)
                        && modest(root, n.page.id)
                }) {
                    let (first, second) = std::thread::scope(|scope| -> Result<_> {
                        let worker = std::thread::Builder::new().spawn_scoped(scope, || {
                            prepare(root, adjacent, lib.radius, &mut Plain)
                        });
                        let first = prepare(root, b, lib.radius, &mut Plain)?;
                        let second = match worker {
                            Ok(handle) => handle
                                .join()
                                .map_err(|_| anyhow::anyhow!("تعذّر تجهيز الصفحة"))??,
                            Err(_) => prepare(root, adjacent, lib.radius, &mut Plain)?,
                        };
                        Ok((first, second))
                    })?;
                    next = Some(second);
                    first
                } else {
                    prepare(root, b, lib.radius, options)?
                };
                let Encoded {
                    w: iw,
                    h: ih,
                    jpeg: data,
                } = encoded;
                let data = options.stream(data)?;
                let id = start(&mut out, &mut ids)?;
                writeln!(out,"<< /Type /XObject /Subtype /Image /Width {iw} /Height {ih} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream",data.len())?;
                out.write_all(&data)?;
                writeln!(out, "\nendstream\nendobj")?;
                emitted.insert(b.page.id, (id, iw, ih));
                (id, iw, ih)
            };
            (w, h) = dimensions(lib.paper, b, iw, ih);
            let [x, y, u, v] = fit(b, iw, ih);
            if names.insert(id) {
                refs += &format!("/Im{id} {id} 0 R ");
            }
            cmds += &format!(
                "q {:.4} 0 0 {:.4} {:.4} {:.4} cm /Im{id} Do Q\n",
                u * PT,
                v * PT,
                x * PT,
                (h - y - v) * PT
            );
        }
        let content = start(&mut out, &mut ids)?;
        let commands = options.stream(cmds.into_bytes())?;
        writeln!(out, "<< /Length {} >>\nstream", commands.len())?;
        out.write_all(&commands)?;
        writeln!(out, "\nendstream\nendobj")?;
        let id = start(&mut out, &mut ids)?;
        writeln!(out,"<< /Type /Page /Parent 1 0 R /MediaBox [0 0 {:.4} {:.4}] /Resources << /XObject << {refs} >> >> /Contents {content} 0 R >>\nendobj",w*PT,h*PT)?;
        kids += &format!("{id} 0 R ");
    }
    ids[1] = out.stream_position()?;
    writeln!(
        out,
        "1 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {} >>\nendobj",
        sheets.len()
    )?;
    let catalog = start(&mut out, &mut ids)?;
    writeln!(out, "<< /Type /Catalog /Pages 1 0 R >>\nendobj")?;
    let offset = out.stream_position()?;
    writeln!(out, "xref\n0 {}\n0000000000 65535 f ", ids.len())?;
    for x in &ids[1..] {
        writeln!(out, "{x:010} 00000 n ")?;
    }
    writeln!(
        out,
        "trailer\n<< /Size {} /Root {catalog} 0 R{trailer} >>\nstartxref\n{offset}\n%%EOF",
        ids.len()
    )?;
    out.flush()?;
    Ok(sheets.len())
}
