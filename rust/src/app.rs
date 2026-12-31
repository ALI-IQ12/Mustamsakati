use crate::{backup, enhance::PRESETS, geometry, library::*, pdf};
use anyhow::{bail, ensure, Context, Result};
use image::{imageops, Rgb, RgbImage};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Organizer,
    Folder,
    Category,
    Design,
    Order,
    Paper,
    Batch,
    About,
    Quality,
    ConfirmClear,
    Home,
    Kind,
    Book,
    Edit,
    Crop,
    Mask,
    Delete,
    Archive,
    DeletePdf,
    Trash,
    Settings,
    Preview,
    Backup,
    Restore,
    Rename,
    Locked,
    UnlockArchive,
    PasswordSetup,
    Filters,
    Discard,
}
use Screen::*;
#[path = "actions.rs"]
mod actions;
struct WorkingImage {
    page: Page,
    large: bool,
    base: RgbImage,
    interactive: RgbImage,
    looks: bool,
}
struct CropSession {
    initial: Page,
    accepted_small: Option<geometry::Quad>,
    editor_history: Vec<Page>,
    editor_redo: Vec<Page>,
    candidates: Vec<geometry::Quad>,
    rust_choice: geometry::Quad,
    reference: Option<Vec<crate::vision::Proposal>>,
    orientation: Option<u8>,
}
pub struct App {
    crop_session: Option<CropSession>,
    pub snap: bool,
    pub inspect: bool,

    pub root: PathBuf,
    pub source: String,
    pub selector: usize,
    pub history: Vec<Page>,
    pub redo: Vec<Page>,
    pub modal_back: Screen,
    pub edit_home: bool,
    pub review: std::collections::VecDeque<(u64, usize)>,
    pub corner: usize,
    pub quality_id: u64,
    pub query: String,
    pub favorites: bool,
    pub lib: Library,
    pub screen: Screen,
    pub index: usize,
    pub preserve: bool,
    pub compare: bool,
    pub draft: Option<Page>,
    pub previous: Option<Page>,
    pub one: Option<u64>,
    pub sheet: usize,
    pub output: String,
    pub incoming: String,
    pub unlock_setup: bool,
    pub pending_password: Option<String>,
    pub archive: Vec<String>,
    pub warn: String,
    pub zoom: bool,
    cached: Option<(u64, RgbImage)>,
    working: Option<WorkingImage>,
    pub frames: Vec<(String, RgbImage)>,
    print_cache: Vec<(u64, RgbImage)>,
}
pub fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
pub fn file_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !s.starts_with('.')
}
impl App {
    pub fn load(root: &Path) -> Result<Self> {
        let lib = Library::load(root)?;
        let screen = if lib.ask_unlock {
            Locked
        } else if lib.access.is_some() {
            UnlockArchive
        } else if lib.active.is_some() {
            Book
        } else {
            Home
        };
        Ok(Self {
            root: root.to_owned(),
            source: String::new(),
            selector: 0,
            history: vec![],
            redo: vec![],
            modal_back: Home,
            edit_home: false,
            review: Default::default(),
            corner: 0,
            crop_session: None,
            snap: false,
            inspect: false,
            quality_id: 0,
            query: String::new(),
            favorites: false,
            lib,
            screen,
            index: 0,
            preserve: false,
            compare: false,
            draft: None,
            previous: None,
            one: None,
            sheet: 0,
            output: String::new(),
            incoming: String::new(),
            unlock_setup: false,
            pending_password: None,
            archive: vec![],
            warn: String::new(),
            zoom: false,
            cached: None,
            working: None,
            frames: vec![],
            print_cache: vec![],
        })
    }
    pub fn id(&self) -> Result<u64> {
        self.lib.active.context("اختر المستند")
    }
    pub fn current(&self) -> Result<&Doc> {
        self.lib.doc(self.id()?)
    }
    pub fn page(&self) -> Result<&Page> {
        self.draft.as_ref().context("اختر صفحة")
    }
    fn page_mut(&mut self) -> Result<&mut Page> {
        self.draft.as_mut().context("اختر صفحة")
    }
    fn open_edit(&mut self, index: usize) -> Result<()> {
        self.review.clear();
        self.prepare_edit(index)?;
        self.refresh()
    }
    fn prepare_edit(&mut self, index: usize) -> Result<()> {
        self.draft = Some(
            self.current()?
                .pages
                .get(index)
                .context("الصفحة غير متاحة")?
                .clone(),
        );
        self.index = index;
        self.history.clear();
        self.redo.clear();
        self.selector = 0;
        self.corner = 0;
        self.compare = self.current()?.kind != 8;
        self.edit_home = false;
        self.previous = None;
        self.zoom = false;
        self.screen = Edit;
        Ok(())
    }
    // Keep only references to imported pages. Decode just the next original,
    // without building an entire enhancement strip before the crop screen.
    fn review_next(&mut self, home: bool) -> Result<()> {
        let &(id, index) = self.review.front().context("لا توجد صورة للمراجعة")?;
        self.lib.active = Some(id);
        self.prepare_edit(index)?;
        self.edit_home = home;
        self.begin_crop()?;
        self.review.pop_front();
        Ok(())
    }
    pub fn weak_side(&self) -> Option<usize> {
        let p = self.page().ok()?;
        geometry::weak_side(&self.cached.as_ref()?.1, p.crop).map(|i| (i + p.angle as usize) % 4)
    }
    fn begin_crop(&mut self) -> Result<()> {
        let initial = self.page()?.clone();

        self.cache_original(initial.id)?;
        let original = &self.cached.as_ref().context("الصورة غير متاحة")?.1;
        let kind = self.current()?.kind;
        let native = geometry::document_candidates(original, is_card(kind), kind == 8);
        let rust_choice = native.first().copied().unwrap_or(geometry::FULL);
        let mut reference = None;
        let candidates = crate::vision::assist(original, is_card(kind), native, || {
            let v4 = crate::vision::reference(original, is_card(kind), false);
            reference = Some(v4.clone());
            v4
        });
        self.crop_session = Some(CropSession {
            initial,
            accepted_small: None,
            candidates,
            rust_choice,
            reference,
            orientation: None,
            editor_history: std::mem::take(&mut self.history),
            editor_redo: std::mem::take(&mut self.redo),
        });
        self.screen = Crop;
        self.corner = 0;
        self.zoom = false;
        self.compare = false;
        self.refresh()
    }
    fn finish_crop(&mut self, accept: bool) -> Result<String> {
        let session = self.crop_session.take().context("انتهت جلسة القص")?;
        let redraw =
            accept && !session.initial.masks.is_empty() && *self.page()? != session.initial;
        self.history = session.editor_history;
        self.redo = session.editor_redo;
        if !accept {
            self.draft = Some(session.initial);
        } else if *self.page()? != session.initial {
            self.history.push(session.initial);
            self.redo.clear();
        }
        if redraw {
            self.page_mut()?.masks.clear();
            self.screen = Mask;
            self.zoom = false;
            self.refresh()?;
            return Ok("toast:أعد رسم الحجب قبل الحفظ".into());
        }
        self.back()
    }
    fn crop_change(&mut self, op: &str, index: usize, value: &str) -> Result<String> {
        let page = self.page()?.clone();
        let mut q = display_quad(&page);
        let mut angle = page.angle;
        let im = &self.cached.as_ref().context("الصورة غير متاحة")?.1;
        let (mut w, mut h) = im.dimensions();
        if angle % 2 != 0 {
            std::mem::swap(&mut w, &mut h);
        }
        let aspect = w as f64 / h as f64;
        if op == "v4crop" {
            let card = is_card(self.current()?.kind);
            let session = self.crop_session.as_mut().context("انتهت جلسة القص")?;
            session
                .reference
                .get_or_insert_with(|| crate::vision::reference(im, card, false));
        }
        let choices = &self
            .crop_session
            .as_ref()
            .context("انتهت جلسة القص")?
            .candidates;
        let mut answer = String::new();
        match op {
            "crop_commit" => {
                ensure!(index < 8, "المقبض غير متاح");
                self.corner = index;
                if value.is_empty() {
                    return Ok(answer);
                }
                let coords = value
                    .split(',')
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>()?;
                ensure!(coords.len() == 8, "بيانات القص غير مكتملة");
                let moved = [0, 1, 2, 3].map(|i| [coords[2 * i], coords[2 * i + 1]]);
                ensure!(geometry::valid(&moved), "لا يمكن أن تتقاطع الحواف");
                q = moved;
                if self.snap {
                    let j = (index / 4) * 4 + (index % 4 + 4 - angle as usize) % 4;
                    let native = turn(q, (4 - angle) % 4);
                    q = turn(crate::precision::snap(im, native, j), angle);
                }
            }
            "region" => {
                let pts = value
                    .split(',')
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>()?;
                ensure!(
                    pts.len() == 4 && pts.iter().all(|v| v.is_finite()),
                    "ارسم مستطيلًا حول المستمسك"
                );
                let (x, y, u, v) = (pts[0], pts[1], pts[2], pts[3]);
                let rect = turn([[x, y], [u, y], [u, v], [x, v]], (4 - angle) % 4);
                ensure!(
                    x < u && y < v && geometry::valid(&rect),
                    "وسّع المنطقة قليلًا لتشمل المستمسك"
                );
                let found = geometry::in_region(im, rect, is_card(self.current()?.kind));
                q = turn(found.unwrap_or(rect), angle);
                if found.is_none() {
                    answer = "toast:احتفظنا بالمستطيل الذي رسمته. اضبط الزوايا يدويًا".into();
                }
                self.corner = 0;
            }
            "align" => {
                let fit = crate::precision::align(im, page.crop, 0.038);
                ensure!(
                    fit.support.iter().any(|&s| s >= 0.4),
                    "قرّب التحديد من الحواف ثم أعد المحاولة"
                );
                q = turn(fit.quad, angle);
            }
            "widen" | "narrow" => {
                q = crate::precision::margin(q, aspect, op == "widen");
                ensure!(q != display_quad(&page), "وصل التحديد إلى حدود الصورة");
            }
            "nudge" => {
                let (dx, dy) = match index {
                    0 => (1., 0.),
                    1 => (0., -1.),
                    2 => (0., 1.),
                    _ => (-1., 0.),
                };
                q = geometry::drag(q, self.corner, dx / w as f64, dy / h as f64, aspect);
                self.inspect = true;
            }
            "detect" | "alternative" => {
                ensure!(
                    !choices.is_empty(),
                    "لم تظهر الحواف بوضوح. بقي التحديد كما هو، ويمكنك تحريكه يدويًا"
                );
                let current = choices.iter().position(|c| {
                    c.iter()
                        .flatten()
                        .zip(page.crop.iter().flatten())
                        .all(|(a, b)| (a - b).abs() < 0.00001)
                });
                let chosen = if op == "detect" {
                    0
                } else {
                    ensure!(
                        choices.len() > 1 || current.is_none(),
                        "وجدنا حدًا واحدًا موثوقًا. يمكنك تعديله يدويًا"
                    );
                    current.map_or(0, |i| (i + 1) % choices.len())
                };
                q = turn(choices[chosen], angle);
                if choices[chosen] == geometry::FULL {
                    answer = "toast:أبقينا الصورة كاملة حتى لا يُقص جزء من المستمسك".into();
                } else if choices.len() > 1 {
                    answer = format!("toast:تحديد {} من {}", chosen + 1, choices.len());
                }
            }
            "rustcrop" => {
                let original = self.crop_session.as_ref().unwrap().rust_choice;
                q = turn(original, angle);
                self.corner = 0;
            }
            "v4crop" => {
                let candidates = self
                    .crop_session
                    .as_ref()
                    .and_then(|s| s.reference.as_ref())
                    .context("لم يتوفر محرك الإصدار الرابع")?;
                let best = candidates
                    .iter()
                    .find(|p| p.confidence > 0.)
                    .context("لم يجد الإصدار الرابع حواف مؤكدة. بقي التحديد كما هو")?;
                q = turn(best.quad, angle);
                self.corner = 0;
                if crate::outer::cuts_content(im, best.quad) {
                    answer="toast:قد يستبعد هذا الاقتراح جزءًا من المستمسك. راجع المعاينة أو ارجع إلى Rust".into();
                }
            }
            "full" => q = geometry::FULL,
            "rotate" => {
                angle = (angle + 1) % 4;
                self.corner = (self.corner / 4) * 4 + (self.corner + 1) % 4;
                q = turn(page.crop, angle);
            }
            _ => bail!("أمر غير صالح"),
        }
        let crop = if op == "rotate" {
            page.crop
        } else {
            turn(q, (4 - angle) % 4)
        };
        ensure!(geometry::valid(&crop), "تحقق من حدود التحديد");
        if page.angle != angle
            || page
                .crop
                .iter()
                .flatten()
                .zip(crop.iter().flatten())
                .any(|(a, b)| (a - b).abs() > 1e-7)
        {
            self.history.push(page);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
            self.redo.clear();
            let p = self.page_mut()?;
            p.crop = crop;
            p.angle = angle;
            self.refresh()?;
        }
        Ok(answer)
    }
    // UI frames are transient, never JPEG round-tripped. Only the export path
    // decodes full resolution photos. Invalidate by geometry, not by filter.
    fn cache_original(&mut self, id: u64) -> Result<()> {
        if self.cached.as_ref().map(|c| c.0) != Some(id) {
            self.working = None;
            self.cached = None;
            let raw = load_photo(&original(&self.root, id), 2048)?;
            self.cached = Some((id, raw));
        }
        Ok(())
    }
    fn refresh(&mut self) -> Result<()> {
        let p = self.page()?.clone();
        self.cache_original(p.id)?;
        let src = &self.cached.as_ref().unwrap().1;
        let new_base = self.working.as_ref().is_none_or(|w| {
            w.page.id != p.id
                || w.large != self.zoom
                || w.page.angle != p.angle
                || w.page.crop != p.crop
                || w.page.masks != p.masks
                || w.page.tidy_edges != p.tidy_edges
        });
        if self.screen == Crop {
            let session = self.crop_session.as_mut().context("انتهت جلسة القص")?;
            if session.orientation != Some(p.angle) {
                let im = match p.angle {
                    1 => imageops::rotate90(src),
                    2 => imageops::rotate180(src),
                    3 => imageops::rotate270(src),
                    _ => src.clone(),
                };
                self.frames.push(("preview.jpg".into(), im));
                session.orientation = Some(p.angle);
            }
            return Ok(());
        }
        if new_base {
            let (w, h) = src.dimensions();
            let m = w.max(h);
            let im = if self.zoom || m <= 950 {
                src.clone()
            } else {
                imageops::thumbnail(src, (950 * w / m).max(2), (950 * h / m).max(2))
            };
            let base = p.render_from(im, false);
            let (w, h) = base.dimensions();
            let m = w.max(h);
            let interactive = if m > 448 {
                imageops::thumbnail(&base, (448 * w / m).max(2), (448 * h / m).max(2))
            } else {
                base.clone()
            };
            self.working = Some(WorkingImage {
                page: p.clone(),
                large: self.zoom,
                base,
                interactive,
                looks: false,
            });
        }
        let w = self.working.as_mut().unwrap();
        if self.screen == Edit && !w.looks {
            self.frames.push(("before.jpg".into(), w.base.clone()));
            let (width, height) = w.interactive.dimensions();
            let mini =
                imageops::thumbnail(&w.interactive, 144, (144 * height / width).clamp(28, 216));
            for (i, (_, settings)) in PRESETS.iter().enumerate() {
                let mut thumb = mini.clone();
                p.process(&mut thumb, *settings);
                p.mask(&mut thumb);
                self.frames.push((format!("look{i}.jpg"), thumb));
            }
            w.looks = true;
        }
        let mut im = w.base.clone();
        p.process(&mut im, p.adjust);
        p.mask(&mut im);
        self.frames.push(("preview.jpg".into(), im));
        Ok(())
    }
    pub fn live_v4(
        &self,
        [scanner, shadow, haze, spots, color, clarity, exposure]: [u8; 7],
    ) -> Option<RgbImage> {
        if self.screen != Edit {
            return None;
        }
        let mut page = self.draft.as_ref()?.clone();
        page.haze = Some(haze);
        let mut im = self.working.as_ref()?.interactive.clone();
        let adjust = crate::enhance::Adjust {
            mode: crate::enhance::V4 as u8,
            values: [shadow, scanner, clarity, spots, color, exposure],
        };
        page.process(&mut im, adjust);
        page.mask(&mut im);
        Some(im)
    }
    pub fn live(&self, index: usize, amount: u8) -> Option<RgbImage> {
        if self.screen != Edit || index >= 6 {
            return None;
        }
        let page = self.draft.as_ref()?;
        let mut im = self.working.as_ref()?.interactive.clone();
        let mut adjust = page.adjust;
        adjust.values[index] = amount.min(100);
        if adjust.mode == 0 {
            adjust.mode = 1;
        }
        page.process(&mut im, adjust);
        page.mask(&mut im);
        Some(im)
    }
    fn update_pages(&mut self, all: bool) -> Result<()> {
        let page = self.page()?.clone();
        let root = &self.root;
        let id = self.id()?;
        let old = self
            .current()?
            .pages
            .get(self.index)
            .context("الصفحة غير متاحة")?
            .clone();
        if old.id != page.id {
            let mut backup = self.current()?.clone();
            self.lib.next += 1;
            backup.id = self.lib.next;
            backup.pages = vec![old];
            backup.trash = true;
            backup.selected = false;
            backup.copies = 1;
            self.lib.docs.push(backup);
        }
        let d = self.lib.edit(id)?;
        *d.pages.get_mut(self.index).context("الصفحة غير متاحة")? = page.clone();
        for p in &mut d.pages {
            if all {
                p.adjust = page.adjust;
                p.haze = page.haze;
                p.tidy_edges = page.tidy_edges;
            }
            if all || p.id == page.id {
                p.refresh(root)?;
            }
        }
        if !self.review.is_empty() {
            return self.review_next(self.edit_home);
        }
        self.draft = None;
        self.screen = if self.edit_home {
            self.lib.active = None;
            Home
        } else {
            Book
        };
        Ok(())
    }
    fn preview(&mut self) -> Result<()> {
        let sheets = pdf::plan(&self.lib, self.one)?;
        self.sheet = self.sheet.min(sheets.len() - 1);
        let mut paper = None;
        let mut notes = vec![];
        let items = &sheets[self.sheet];
        for (index, rect) in items.iter().enumerate() {
            // One bitmap per distinct face, shared by copies. Card corners
            // and trim marks are drawn at screen resolution by the canvas.
            if items[..index]
                .iter()
                .any(|other| other.page.id == rect.page.id)
            {
                continue;
            }
            let mut im = if let Some((_, im)) =
                self.print_cache.iter().find(|(id, _)| *id == rect.page.id)
            {
                im.clone()
            } else {
                let im = rect
                    .page
                    .render(&self.root, if rect.card { 840 } else { 1280 }, true)?;
                let size = im.as_raw().len();
                while !self.print_cache.is_empty()
                    && self
                        .print_cache
                        .iter()
                        .map(|(_, p)| p.as_raw().len())
                        .sum::<usize>()
                        + size
                        > 16 * 1024 * 1024
                {
                    self.print_cache.remove(0);
                }
                if size <= 16 * 1024 * 1024 {
                    self.print_cache.push((rect.page.id, im.clone()));
                }
                im
            };
            if rect.card && (im.height() > im.width()) != (rect.rect[3] > rect.rect[2]) {
                im = imageops::rotate90(&im);
            }
            if rect.card {
                self.frames.push((format!("face-{index}"), im));
            } else {
                let (w, h) = pdf::dimensions(self.lib.paper, rect, im.width(), im.height());
                let scale = 900. / w;
                let mut sheet =
                    RgbImage::from_pixel(900, (h * scale).round() as u32, Rgb([255; 3]));
                let [x, y, u, v] = pdf::fit(rect, im.width(), im.height());
                let thumb = imageops::resize(
                    &im,
                    (u * scale).round() as u32,
                    (v * scale).round() as u32,
                    imageops::FilterType::Triangle,
                );
                imageops::overlay(
                    &mut sheet,
                    &thumb,
                    (x * scale).round() as i64,
                    (y * scale).round() as i64,
                );
                paper = Some(sheet);
            }
            if rect.page.at_frame_edge() {
                notes.push("راجع أطراف الصفحة القريبة من حدود الصورة");
            } else if rect.page.quality.detail < 10 {
                notes.push("راجع وضوح الكتابة");
            }
        }
        if self
            .lib
            .queue(self.one)
            .iter()
            .any(|d| is_card(d.kind) && d.pages.len() % 2 != 0)
        {
            notes.push("بطاقة دون وجه خلفي");
        }
        // Multiple faces can have the same warning. Display it only once.
        let mut seen = std::collections::HashSet::new();
        notes.retain(|note| seen.insert(*note));
        self.warn = notes.join(" · ");
        if let Some(paper) = paper {
            self.frames.push(("paper.jpg".into(), paper));
        }
        self.screen = Preview;
        Ok(())
    }
    fn pdf(&mut self) -> Result<String> {
        let tmp = self.root.join("writing.tmp");
        pdf::write(&self.root, &self.lib, self.one, &tmp)?;
        let file = crate::archive::store(&self.root, &mut self.lib, self.one, &tmp, false)?;
        self.output = file.clone();
        Ok(file)
    }
    fn archive(&mut self) -> Result<()> {
        self.archive = crate::archive::all(&self.root, &self.lib)?;
        self.query.clear();
        self.screen = Archive;
        Ok(())
    }
    fn delete_files(&self, id: u64) {
        for file in [original(&self.root, id), thumbnail(&self.root, id)] {
            let _ = fs::remove_file(file);
        }
    }
    fn ingest(&mut self, files: &str, gallery: bool) -> Result<String> {
        self.review.clear();
        let id = self
            .lib
            .pending
            .or(self.lib.active)
            .context("افتح المستند مجددًا")?;
        self.lib.active = Some(id);
        self.lib.pending = None;
        self.screen = Book;
        let source = std::mem::take(&mut self.source);
        if let Some(i) = source.strip_prefix("replace-") {
            return self.replace_image(files, i.parse()?);
        }
        let mut split_missed = false;
        let (mut added, mut errors) = (0, 0);
        for name in files.split(',') {
            ensure!(
                file_ok(name) && (name.starts_with("inbox") || name.starts_with("capture")),
                "اسم ملف غير صالح"
            );
            let path = self.root.join(name);
            let mut targets = vec![None];
            if matches!(source.as_str(), "guess" | "split") {
                if let Ok(im) = load_photo(&path, 900) {
                    if source == "split" {
                        let found = crate::vision::batch(&im, geometry::separate(&im));
                        if found.len() >= 2 {
                            targets = found.into_iter().map(Some).collect();
                        } else {
                            split_missed = true;
                            targets = vec![Some(geometry::FULL)];
                        }
                    } else if added == 0 {
                        let (w, h) = im.dimensions();
                        let ratio = w.max(h) as f32 / w.min(h) as f32;
                        #[cfg(target_os = "android")]
                        let suggested = crate::android_vision::suggest(&im);
                        #[cfg(not(target_os = "android"))]
                        let suggested: Option<usize> = None;
                        if let Some(kind) = suggested
                            .or_else(|| ((1.49..1.75).contains(&ratio) && w > h).then_some(0))
                        {
                            let d = self.lib.edit(id)?;
                            d.kind = kind;
                            d.name = KINDS[kind].into();
                        }
                    }
                }
            }
            for crop in targets {
                let k = self.lib.doc(id)?.kind;
                let fresh = added > 0 && (source == "split" || (source == "batch" && is_card(k)));
                let dest = if fresh { self.lib.create(k) } else { id };
                match self.lib.add(&self.root, dest, &path) {
                    Ok(()) => {
                        if let Some(crop) = crop {
                            let page = self.lib.edit(dest)?.pages.last_mut().unwrap();
                            page.crop = crop;
                            page.refresh(&self.root)?;
                        }
                        if gallery {
                            self.review
                                .push_back((dest, self.lib.doc(dest)?.pages.len() - 1));
                        }
                        added += 1;
                    }
                    Err(_) => {
                        errors += 1;
                        if fresh {
                            self.lib.docs.retain(|d| d.id != dest);
                            self.lib.active = Some(id);
                        }
                    }
                }
            }
            let _ = fs::remove_file(path);
        }
        if !self.review.is_empty() {
            let home = source == "split" || (!source.is_empty() && is_card(self.lib.doc(id)?.kind));
            self.review_next(home)?;
        } else if added == 0 && !source.is_empty() && self.current()?.pages.is_empty() {
            self.lib.docs.retain(|d| d.id != id);
            self.lib.active = None;
            self.screen = Home;
        } else if source == "split" || source == "batch" && is_card(self.lib.doc(id)?.kind) {
            self.lib.active = None;
            self.screen = Home;
        } else if added > 0 && !source.is_empty() && is_card(self.current()?.kind) {
            if self.lib.quick || added > 1 {
                self.lib.active = None;
                self.screen = Home;
            } else {
                self.open_edit(0)?;
                self.edit_home = true;
                self.begin_crop()?;
            }
        }
        if errors > 0 {
            return Ok(format!(
                "toast:أضيفت {added} وتعذرت قراءة {errors}. تحقق من صيغة الصورة وحجمها"
            ));
        }
        if split_missed {
            return Ok("toast:لم تُكتشف بطاقتان منفصلتان. احتفظنا بالصورة كاملة لمراجعتها.".into());
        }
        Ok(String::new())
    }
    fn back(&mut self) -> Result<String> {
        self.screen = match self.screen {
            Locked | UnlockArchive | Home => return Ok("exit".into()),
            Filters => Edit,
            PasswordSetup => {
                self.pending_password = None;
                Settings
            }
            Book => {
                let id = self.id()?;
                self.lib.docs.retain(|d| d.id != id || !d.pages.is_empty());
                self.lib.active = None;
                Home
            }
            Paper if self.modal_back == Preview => {
                self.preview()?;
                Preview
            }
            Quality | Paper | About => self.modal_back,
            Kind => {
                self.source.clear();
                Home
            }
            Edit if self.edit_home => {
                self.draft = None;
                self.lib.active = None;
                Home
            }
            Folder | Category | Rename | Delete | Edit => {
                self.draft = None;
                Book
            }
            Crop | Mask => {
                self.screen = Edit;
                self.zoom = false;
                self.compare = self.current()?.kind != 8;
                self.refresh()?;
                Edit
            }
            Preview => {
                if self.one.is_some() {
                    Book
                } else {
                    Home
                }
            }
            Restore | Backup => {
                if !self.incoming.is_empty() {
                    let _ = fs::remove_file(self.root.join(&self.incoming));
                    self.incoming.clear();
                }
                Settings
            }
            Discard => Trash,
            DeletePdf => Archive,
            _ => Home,
        };
        Ok(String::new())
    }
    // Absolute mm coordinates, including the exact sheet and copy selected.
    // No image work, full library clone, or rebuilding the screen on release.
    fn place(&mut self, which: &str, data: &str) -> Result<String> {
        ensure!(self.screen == Preview, "انتهت معاينة الورقة");
        let (sheet, index) = which.split_once(',').context("موضع غير صالح")?;
        let index = index.parse::<usize>()?;
        ensure!(sheet.parse::<usize>()? == self.sheet, "تغيرت الورقة");
        let (x, y) = data.split_once(',').context("موضع غير صالح")?;
        let (x, y) = (x.parse::<f32>()?, y.parse::<f32>()?);
        ensure!(x.is_finite() && y.is_finite(), "موضع غير صالح");
        let planned = pdf::plan(&self.lib, self.one)?;
        let items = planned.get(self.sheet).context("تغيرت الورقة")?;
        let item = items.get(index).filter(|b| b.card).context("اختر بطاقة")?;
        let (w, h) = pdf::dimensions(self.lib.paper, item, 0, 0);
        let inset = self.lib.inset();
        let [old_x, old_y, a, b] = item.rect;
        let x = x.clamp(inset, w - a - inset);
        let y = y.clamp(inset, h - b - inset);
        if x == old_x && y == old_y {
            return Ok(String::new());
        }
        // Same sub-micron rounding tolerance as PaperMotion for touching cards.
        ensure!(
            !items.iter().enumerate().any(|(i, m)| {
                let [l, t, c, d] = m.rect;
                i != index
                    && x < l + c - 0.0001
                    && x + a > l + 0.0001
                    && y < t + d - 0.0001
                    && y + b > t + 0.0001
            }),
            "حرّك البطاقة إلى مساحة خالية."
        );
        let previous = self.lib.layout.clone();
        let owner = self.lib.layout_owner;
        if owner != self.one {
            self.lib.layout.clear();
            self.lib.layout_owner = self.one;
        }
        self.lib
            .layout
            .retain(|&(i, k, _, _)| i != self.sheet || k != index);
        self.lib.layout.push((self.sheet, index, x, y));
        if let Err(error) = self.lib.save(&self.root) {
            self.lib.layout = previous;
            self.lib.layout_owner = owner;
            return Err(error);
        }
        self.output.clear();
        Ok(String::new())
    }
    pub fn event(&mut self, tag: &str, value: &str) -> Result<String> {
        self.frames.clear();
        if let Some(which) = tag.strip_prefix("place:") {
            return self.place(which, value);
        }
        self.inspect = false;
        let old_screen = self.screen;
        // These operations change only the transient draft or display. Avoid
        // copying the entire archive on every nudge, preset or slider step.
        let op = tag.split(':').next().unwrap_or("");
        let draft_only = matches!(self.screen, Crop | Edit | Mask | Filters)
            && matches!(
                op,
                "nudge"
                    | "snap"
                    | "crop_commit"
                    | "proof"
                    | "candidate"
                    | "gallery_crop"
                    | "undo"
                    | "redo"
                    | "set_strength"
                    | "preset"
                    | "choose"
                    | "tool"
                    | "slider"
                    | "compare"
                    | "zoom"
                    | "strength"
                    | "rotate"
                    | "edges"
                    | "widen"
                    | "narrow"
                    | "align"
                    | "region"
                    | "full"
                    | "v4crop"
                    | "rustcrop"
                    | "alternative"
                    | "detect"
                    | "maskpoint"
                    | "unmask"
            );
        let before = (!draft_only).then(|| self.lib.clone());
        let old_draft = self.draft.clone();
        let out = self.process(tag, value).and_then(|cmd| {
            if before.as_ref().is_some_and(|saved| *saved != self.lib) {
                self.lib.save(&self.root)?;
            }
            Ok(cmd)
        });
        self.preserve = old_screen == self.screen && !matches!(tag, "start" | "back");
        if out.is_err() {
            if let Some(old) = before {
                self.lib = old;
            }
            self.screen = old_screen;
            self.draft = old_draft;
        } else {
            if !matches!(self.screen, Edit | Filters | Mask | Crop | Quality) {
                self.review.clear();
                self.cached = None;
                self.working = None;
            }
            if !matches!(self.screen, Preview | Paper) {
                self.print_cache.clear();
            }
        }
        out
    }
    fn process(&mut self, tag: &str, value: &str) -> Result<String> {
        let (op, n) = tag.split_once(':').unwrap_or((tag, "0"));
        let num = || n.parse::<usize>().context("اختيار غير صالح");
        let mut cmd = String::new();
        if self.screen == UnlockArchive && !matches!(op, "pass_open" | "back" | "start") {
            bail!("أدخل كلمة مرور الأرشيف");
        }
        if self.screen == Locked && !matches!(op, "auth" | "authenticated" | "back" | "start") {
            return Ok("auth".into());
        }
        if matches!(
            op,
            "paper"
                | "calibrate"
                | "gap"
                | "select"
                | "selectall"
                | "docup"
                | "docdown"
                | "copies"
                | "trash"
                | "recover"
                | "removedemos"
                | "clearconfirmed"
                | "up"
                | "down"
                | "remove"
                | "destroy"
                | "restore"
        ) {
            self.lib.layout.clear();
            self.output.clear();
        }
        if matches!(op, "apply" | "applyall" | "jpeg") {
            let saved = self
                .current()?
                .pages
                .get(self.index)
                .context("الصفحة غير متاحة")?;
            let page = self.page()?;
            if saved.id != page.id || saved.angle != page.angle || saved.crop != page.crop {
                ensure!(
                    page.masks.len() >= saved.masks.len(),
                    "أعد رسم مناطق الحجب قبل الحفظ"
                );
            }
        }
        match op {
            "prefs" | "strength" | "dimensions" | "profiles" | "gallery_crop" => {
                return self.panel(op)
            }
            "precheck" => {
                let list = pdf::preflight(
                    &self.lib,
                    if n.starts_with("direct") {
                        None
                    } else {
                        self.one
                    },
                )?;
                cmd = format!(
                    "dialog:{}",
                    serde_json::json!({"type":"check","action":n,"issues":list})
                );
            }
            "size" | "profile_store" | "profile_save" | "profile_use" | "profile_delete"
            | "ruler_apply" | "paper_flags" | "relocate" => {
                self.print_setting(op, n, value)?;
            }
            "scan_flags" => {
                let [edges, enhance, steady, burst, reset]: [bool; 5] =
                    serde_json::from_str(value)?;
                let p = &mut self.lib.prefs;
                p.manual_edges = !edges;
                p.original = !enhance;
                p.steady = steady;
                p.burst = burst;
                if reset {
                    p.defaults = None;
                }
            }
            "set_strength" if self.screen == Edit => {
                let [scanner, shadow, haze, spots, color, clarity, exposure]: [u8; 7] =
                    serde_json::from_str(value)?;
                ensure!([scanner, shadow, haze, spots, color, clarity, exposure]
                    .into_iter()
                    .all(|x| x <= 100));
                self.history.push(self.page()?.clone());
                self.redo.clear();
                let p = self.page_mut()?;
                p.adjust = crate::enhance::Adjust {
                    mode: crate::enhance::V4 as u8,
                    values: [shadow, scanner, clarity, spots, color, exposure],
                };
                p.haze = Some(haze);
                self.refresh()?;
            }
            "default_look" if self.screen == Edit => {
                let p = self.page()?;
                self.lib.prefs.defaults = Some((p.adjust, p.haze));
                self.lib.prefs.original = false;
                cmd = "toast:حُفظ التحسين للصور الجديدة".into();
            }
            "replace_image" if self.screen == Book => {
                let i = num()?;
                ensure!(i < self.current()?.pages.len());
                self.lib.pending = Some(self.id()?);
                self.source = format!("replace-{i}");
                cmd = if value == "camera" {
                    format!("camera:capture{}.jpg", stamp())
                } else {
                    "single".into()
                };
            }
            "crop" if !self.page()?.masks.is_empty() => {
                return Ok("dialog:{\"type\":\"redraw\"}".into())
            }
            "redraw_crop" if self.screen == Edit => {
                self.begin_crop()?;
            }
            "acceptcrop"
                if self.screen == Crop
                    && self.crop_session.as_ref().and_then(|s| s.accepted_small)
                        != Some(self.page()?.crop)
                    && crate::surface::area(self.page()?.crop)
                        < 0.62
                            * crate::surface::area(
                                self.crop_session
                                    .as_ref()
                                    .context("انتهت جلسة القص")?
                                    .initial
                                    .crop,
                            ) =>
            {
                return Ok("dialog:{\"type\":\"small\"}".into());
            }
            "confirmed_crop" if self.screen == Crop => return self.finish_crop(true),
            "candidate" if self.screen == Crop => {
                let pts: geometry::Quad = serde_json::from_str(value)?;
                ensure!(geometry::valid(&pts));
                if n != "yes"
                    && crate::surface::area(pts) < 0.62 * crate::surface::area(self.page()?.crop)
                {
                    return Ok(format!(
                        "dialog:{}",
                        serde_json::json!({"type":"small","quad":pts})
                    ));
                }
                let p = self.page()?.clone();
                self.history.push(p.clone());
                self.redo.clear();
                let crop = turn(pts, (4 - p.angle) % 4);
                self.page_mut()?.crop = crop;
                if n == "yes" {
                    self.crop_session
                        .as_mut()
                        .context("انتهت جلسة القص")?
                        .accepted_small = Some(crop);
                }
                self.refresh()?;
            }
            "overview" if self.screen == Preview => {
                let name = format!("private{}.pdf", stamp());
                let path = self.root.join(&name);
                if let Err(e) = pdf::write(&self.root, &self.lib, self.one, &path) {
                    let _ = fs::remove_file(path);
                    return Err(e);
                }
                cmd = format!("overview:{name}");
            }

            "start" => {
                self.pending_password = None;
                if !self.lib.ask_unlock && self.lib.access.is_some() {
                    self.screen = UnlockArchive;
                    return Ok(String::new());
                }
                if !self.lib.ask_unlock {
                    if self.screen == Filters {
                        self.screen = Edit;
                    }
                    if matches!(self.screen, Edit | Crop | Mask) {
                        self.working = None;
                        if let Some(session) = self.crop_session.as_mut() {
                            session.orientation = None;
                        }
                        self.refresh()?;
                    }
                    if self.screen == Preview {
                        self.preview()?;
                    }
                }
                if self.lib.ask_unlock {
                    self.screen = Locked;
                    return Ok("auth".into());
                }
            }
            "auth" => cmd = "auth".into(),
            "authenticated" => {
                if self.unlock_setup {
                    self.lib.ask_unlock = true;
                    self.unlock_setup = false;
                }
                if self.screen == Locked {
                    self.screen = if self.lib.access.is_some() {
                        UnlockArchive
                    } else if self.lib.active.is_some() {
                        Book
                    } else {
                        Home
                    };
                }
            }
            "pass_open" if self.screen == UnlockArchive => {
                crate::access::check(self.lib.access.as_deref().context("القفل غير متاح")?, value)?;
                self.screen = if self.lib.active.is_some() {
                    Book
                } else {
                    Home
                };
            }
            "archive_lock" if self.screen == Settings => {
                self.pending_password = None;
                self.screen = PasswordSetup;
            }
            "pass_set" if self.screen == PasswordSetup => {
                if let Some(hash) = self.lib.access.as_deref() {
                    crate::access::check(hash, value)?;
                    self.lib.access = None;
                    self.screen = Settings;
                } else if let Some(hash) = self.pending_password.as_deref() {
                    crate::access::check(hash, value)?;
                    self.lib.access = self.pending_password.take();
                    self.screen = Settings;
                } else {
                    self.pending_password = Some(crate::access::verifier(value)?);
                }
            }
            "grid" if self.screen == Organizer => self.lib.grid = !self.lib.grid,
            "looks" if self.screen == Edit => self.screen = Filters,
            "choose" if self.screen == Filters => {
                self.screen = Edit;
                return self.process(&format!("preset:{}", num()?), value);
            }
            "back"
                if self.screen == Edit
                    && self.page()?.id != self.current()?.pages[self.index].id =>
            {
                let id = self.page()?.id;
                self.delete_files(id);
                return self.back();
            }
            "back" if self.screen == Crop => return self.finish_crop(false),
            "acceptcrop" if self.screen == Crop => return self.finish_crop(true),
            "back" => return self.back(),
            "new" => {
                self.source = n.to_string();
                self.screen = Kind;
            }
            "studio" => self.screen = Design,
            "batch" => self.screen = Batch,
            "about" => {
                self.modal_back = self.screen;
                self.screen = About;
            }
            "paper_options" => {
                self.modal_back = self.screen;
                self.screen = Paper;
            }
            "order" => self.screen = Order,
            "quick" => {
                self.lib.quick = !self.lib.quick;
                cmd = if self.lib.quick {
                    "toast:مسح سريع مفعّل. يمكنك مراجعة الصور من قائمة الطباعة."
                } else {
                    "toast:ستظهر شاشة ضبط الحواف بعد المسح"
                }
                .into();
            }
            "selectall" => {
                let all = self
                    .lib
                    .docs
                    .iter()
                    .filter(|d| !d.trash)
                    .all(|d| d.selected);
                for d in &mut self.lib.docs {
                    if !d.trash {
                        d.selected = !all;
                    }
                }
            }
            "clearall" => self.screen = ConfirmClear,
            "clearconfirmed" => {
                for d in &mut self.lib.docs {
                    d.trash = true;
                }
                self.screen = Home;
            }
            "democards" => {
                let temp = self.root.join("demo.jpg");
                for (kind, files) in [
                    (
                        0,
                        vec![
                            include_bytes!("../assets/00.jpg").as_slice(),
                            include_bytes!("../assets/01.jpg").as_slice(),
                        ],
                    ),
                    (1, vec![include_bytes!("../assets/10.jpg").as_slice()]),
                ] {
                    let id = self.lib.create(kind);
                    self.lib.demos.push(id);
                    for file in files {
                        fs::write(&temp, file)?;
                        self.lib.add(&self.root, id, &temp)?;
                        let page = self.lib.edit(id)?.pages.last_mut().unwrap();
                        page.adjust = PRESETS[6].1;
                        page.refresh(&self.root)?;
                    }
                }
                let _ = fs::remove_file(temp);
                self.lib.active = None;
                self.screen = Home;
            }
            "removedemos" => {
                for d in &mut self.lib.docs {
                    if self.lib.demos.contains(&d.id) {
                        d.trash = true;
                    }
                }
                self.screen = Home;
            }
            "quality" => {
                self.modal_back = self.screen;
                self.quality_id = num()? as u64;
                self.screen = Quality;
            }
            "quickedit" => {
                let (a, b) = n.split_once(',').context("وجه غير صالح")?;
                self.lib.active = Some(a.parse()?);
                self.open_edit(b.parse()?)?;
                self.edit_home = true;
            }
            "tool" => {
                self.selector = num()?.min(5);
            }
            "font" => self.lib.font = num()?.min(3) as u8,
            "accent" => self.lib.accent = Some(num()?.min(7)),
            "layout_reset" => {
                self.lib.layout.clear();
                self.output.clear();
                self.preview()?;
            }
            "settings" => self.screen = Settings,
            "backhome" => {
                self.lib.active = None;
                self.screen = Home;
            }
            "picker" => {
                self.source = if n == "split" { "split" } else { "batch" }.into();
                self.screen = Kind;
            }
            "auto" => {
                self.lib.create(8);
                self.screen = Book;
                cmd = self.process(
                    if self.source == "camera" {
                        "camera"
                    } else {
                        "gallery"
                    },
                    "",
                )?;
                self.source = "guess".into();
            }
            "split" => {
                self.lib.create(0);
                self.screen = Book;
                cmd = self.process(
                    if self.source == "camera" {
                        "camera"
                    } else {
                        "gallery"
                    },
                    "",
                )?;
                self.source = "split".into();
            }
            "kind" if self.screen == Kind => {
                let k = num()?;
                ensure!(k < 9, "نوع غير صالح");
                self.lib.create(k);
                self.screen = Book;
                let source = std::mem::take(&mut self.source);
                if source == "gallery" || source == "camera" || source == "batch" {
                    cmd = self.process(
                        if source == "camera" {
                            "camera"
                        } else {
                            "gallery"
                        },
                        "",
                    )?;
                    self.source = source;
                }
            }
            "kind" => {
                self.source.clear();
                let k = num()?;
                ensure!(k < 9, "نوع غير صالح");
                self.lib.create(k);
                self.screen = Book;
            }
            "book" => {
                self.source.clear();
                let id = num()? as u64;
                self.lib.doc(id)?;
                self.lib.active = Some(id);
                self.screen = Book;
            }
            "organizer" => {
                self.query.clear();
                self.favorites = false;
                self.screen = Organizer;
            }
            "search" => self.query = value.trim().chars().take(72).collect(),
            "favorites" => {
                self.query = value.trim().chars().take(72).collect();
                self.favorites = !self.favorites;
            }
            "folder" => self.screen = Folder,
            "filed" => {
                let id = self.id()?;
                self.lib.edit(id)?.folder = value.trim().chars().take(40).collect();
                self.screen = Book;
            }
            "category" => self.screen = Category,
            "change_kind" => {
                let k = num()?;
                ensure!(k < KINDS.len(), "نوع غير صالح");
                let id = self.id()?;
                let d = self.lib.edit(id)?;
                if d.name == KINDS[d.kind] {
                    d.name = KINDS[k].to_owned();
                }
                d.kind = k;
                self.lib.layout.clear();
                self.screen = Book;
            }
            "flip" => {
                let id = self.id()?;
                let d = self.lib.edit(id)?;
                ensure!(d.pages.len() >= 2, "أضف الوجهين أولًا");
                d.pages.swap(0, 1);
                self.lib.layout.clear();
            }
            "marks" => {
                self.lib.marks = !self.lib.marks;
                self.output.clear();
            }
            "favorite" => {
                let d = self.lib.edit(num()? as u64)?;
                d.favorite = !d.favorite;
            }
            "select" => {
                let d = self.lib.edit(num()? as u64)?;
                d.selected = !d.selected;
            }
            "docup" | "docdown" => {
                let list: Vec<_> = self
                    .lib
                    .docs
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| !d.trash)
                    .map(|(i, _)| i)
                    .collect();
                let i = num()?;
                let j = if op == "docup" {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(list.len() - 1)
                };
                self.lib.docs.swap(list[i], list[j]);
            }
            "rename" => self.screen = Rename,
            "named" => {
                let name = value.trim();
                ensure!(!name.is_empty(), "أدخل اسمًا");
                let id = self.id()?;
                self.lib.edit(id)?.name = name.chars().take(64).collect();
                self.screen = Book;
            }
            "copies" => {
                let id = self.id()?;
                let d = self.lib.edit(id)?;
                d.copies = if n == "1" {
                    (d.copies + 1).min(20)
                } else {
                    d.copies.saturating_sub(1).max(1)
                };
            }
            "samples" => {
                let id = self.id()?;
                ensure!(
                    self.current()?.pages.is_empty() && self.current()?.kind == 8,
                    "أنشئ عقدًا فارغًا أولًا"
                );
                let sample = self.root.join("sample.jpg");
                for i in 0..3 {
                    jpeg(&sample, &crate::sample::sheet(i), 95)?;
                    self.lib.add(&self.root, id, &sample)?;
                    let page = self.lib.edit(id)?.pages.last_mut().unwrap();
                    page.crop = geometry::FULL;
                    page.refresh(&self.root)?;
                }
                self.lib.edit(id)?.name = "نموذج تجريبي".into();
                let _ = fs::remove_file(sample);
            }
            "camera" | "gallery" => {
                self.lib.pending = Some(self.id()?);
                cmd = if op == "camera" {
                    format!("camera:capture{}.jpg", stamp())
                } else {
                    "images".into()
                };
            }
            "capture" | "import" => return self.ingest(value, op == "import"),
            "cancel" | "io_error" | "saved" => {
                if self.lib.pending.is_some()
                    && !self.source.is_empty()
                    && self.current()?.pages.is_empty()
                {
                    let id = self.id()?;
                    self.lib.docs.retain(|d| d.id != id);
                    self.lib.active = None;
                    self.screen = Home;
                }
                self.source.clear();
                self.lib.pending = None;
                if file_ok(value)
                    && (value.starts_with("capture")
                        || value.starts_with("export")
                        || value.starts_with("private")
                        || value.starts_with("backup"))
                {
                    let _ = fs::remove_file(self.root.join(value));
                }
                if op == "io_error" {
                    cmd = "toast:تعذرت قراءة الملف أو حفظه".into();
                }
                if op == "saved" {
                    cmd = if value.starts_with("export") {
                        "toast:حُفظت الصورة في الاستوديو · Mustamsakati"
                    } else {
                        "toast:تم حفظ الملف"
                    }
                    .into();
                }
            }
            "up" | "down" => {
                let i = num()?;
                let id = self.id()?;
                let list = &mut self.lib.edit(id)?.pages;
                let to = if op == "up" {
                    i.saturating_sub(1)
                } else {
                    i + 1
                };
                reorder(list, i, to)?;
            }
            "delete" => {
                self.index = num()?;
                self.screen = Delete;
            }
            "remove" => {
                let id = self.id()?;
                let p = self.lib.edit(id)?.pages.remove(self.index);
                self.lib.save(&self.root)?;
                self.delete_files(p.id);
                self.screen = Book;
            }
            "trash" => {
                let id = self.id()?;
                self.lib.edit(id)?.trash = true;
                self.lib.active = None;
                self.screen = Home;
            }
            "bin" => self.screen = Trash,
            "recover" => {
                self.lib.edit(num()? as u64)?.trash = false;
            }
            "discard" => {
                self.index = num()?;
                self.screen = Discard;
            }
            "destroy" => {
                let id = self.index as u64;
                let d = self.lib.doc(id)?.clone();
                ensure!(d.trash, "ليس في السلة");
                self.lib.docs.retain(|x| x.id != id);
                self.lib.save(&self.root)?;
                for p in d.pages {
                    self.delete_files(p.id);
                }
                self.screen = Trash;
            }
            "edit" => self.open_edit(num()?)?,
            "apply" | "applyall" => self.update_pages(op == "applyall")?,
            "jpeg" => {
                let path = format!("export{}.jpg", stamp());
                jpeg(
                    &self.root.join(&path),
                    &self.page()?.render(&self.root, 3200, true)?,
                    95,
                )?;
                cmd = format!("photo:{path}");
            }
            "crop" => self.begin_crop()?,
            "snap" if self.screen == Crop => {
                self.snap = !self.snap;
                cmd = if self.snap {
                    "toast:ستلتصق النقطة بأقرب حافة واضحة عند رفع إصبعك"
                } else {
                    "toast:ضبط يدوي حر"
                }
                .into();
            }
            "proof" if self.screen == Crop => {
                let im = &self.cached.as_ref().context("الصورة غير متاحة")?.1;
                let proof = self.page()?.render_from(im.clone(), false);
                self.frames.push(("proof".into(), proof));
                return Ok("proof".into());
            }
            "widen" | "narrow" | "align" | "region" | "rotate" | "crop_commit" | "nudge"
            | "detect" | "alternative" | "full" | "rustcrop" | "v4crop"
                if self.screen == Crop =>
            {
                return self.crop_change(op, num()?, value)
            }
            "mask" => {
                self.screen = Mask;
                self.previous = None;
                self.zoom = false;
                self.compare = false;
                self.refresh()?;
            }
            "compare" | "zoom" => {
                if op == "zoom" {
                    self.zoom = !self.zoom;
                } else {
                    self.compare = !self.compare;
                    return Ok(cmd);
                }
                self.refresh()?;
            }
            "undo" | "redo" => {
                let previous = if op == "undo" {
                    self.history.pop()
                } else {
                    self.redo.pop()
                };
                if let Some(p) = previous {
                    let current = self.draft.replace(p).unwrap();
                    if op == "undo" {
                        self.redo.push(current)
                    } else {
                        self.history.push(current)
                    }
                    self.refresh()?;
                }
            }
            "nextcorner" => {
                self.corner = (self.corner + 1) % 8;
                self.inspect = true;
                self.refresh()?;
            }
            "slider" if self.screen == Preview => {
                let k = value.parse::<u8>()?.min(100);
                if num()? == 6 {
                    let steps = ((k as u16 * 30 + 50) / 100) as u8;
                    if steps != self.lib.gap_steps() {
                        // Spacing usually changes only positions. Reuse all existing
                        // face bitmaps unless a page break changes this sheet.
                        let faces = |lib: &Library| -> Result<Vec<u64>> {
                            Ok(pdf::plan(lib, self.one)?
                                .get(self.sheet)
                                .map(|sheet| sheet.iter().map(|b| b.page.id).collect())
                                .unwrap_or_default())
                        };
                        let before = faces(&self.lib)?;
                        self.lib.set_gap(steps);
                        self.lib.layout.clear();
                        self.output.clear();
                        if before != faces(&self.lib)? {
                            self.preview()?;
                        }
                    }
                } else {
                    self.lib.radius = k;
                    self.output.clear();
                }
            }
            "edges" | "rotate" | "preset" | "slider" | "maskpoint" | "unmask" => {
                self.history.push(self.page()?.clone());
                self.redo.clear();
                if self.history.len() > 40 {
                    self.history.remove(0);
                }
                match op {
                    "rotate" => self.page_mut()?.rotate(),
                    "edges" => {
                        let p = self.page_mut()?;
                        p.tidy_edges = !p.tidy_edges;
                    }
                    "preset" => {
                        let adj = PRESETS.get(num()?).context("فلتر غير متاح")?.1;
                        let p = self.page_mut()?;
                        p.adjust = adj;
                        p.haze = None;
                        if adj.mode == 0 {
                            p.tidy_edges = false;
                        }
                    }
                    "slider" => {
                        let a = &mut self.page_mut()?.adjust;
                        a.values[num()?] = value.parse::<u8>()?.min(100);
                        if a.mode == 0 {
                            a.mode = 1;
                        }
                    }
                    "unmask" => {
                        self.page_mut()?.masks.pop();
                    }
                    _ => {
                        let v: Vec<f64> = value
                            .split(',')
                            .filter_map(|x| x.parse::<f64>().ok())
                            .map(|x| x.clamp(0., 1.))
                            .collect();
                        ensure!(v.len() == 4, "حركة غير صالحة");
                        let (x, y, a, b) = (v[0], v[1], v[2], v[3]);
                        ensure!(
                            (a - x).abs() > 0.004 && (b - y).abs() > 0.004,
                            "ارسم مستطيل الحجب"
                        );
                        self.page_mut()?
                            .masks
                            .push([x.min(a), y.min(b), x.max(a), y.max(b)]);
                    }
                }
                self.refresh()?;
            }
            "directsave" | "directprint" => {
                self.one = None;
                let name = self.pdf()?;
                cmd = format!(
                    "{}:{name}",
                    if op == "directsave" { "save" } else { "print" }
                );
            }
            "calibrate" => {
                self.lib.fine = 0;
                self.lib.calibration =
                    (self.lib.calibration + if n == "1" { 1 } else { -1 }).clamp(-5, 5)
            }
            "preview" => {
                self.one = self.lib.active;
                self.sheet = 0;
                self.output.clear();
                self.preview()?;
            }
            "pagefit" if self.screen == Preview => {
                let id = pdf::plan(&self.lib, self.one)?
                    .get(self.sheet)
                    .and_then(|s| s.first())
                    .filter(|s| s.document)
                    .context("اختر صفحة مستند")?
                    .page
                    .id;
                let p = self
                    .lib
                    .docs
                    .iter_mut()
                    .flat_map(|d| &mut d.pages)
                    .find(|p| p.id == id)
                    .context("الصفحة غير متاحة")?;
                p.keep_ratio = n == "1";
                self.output.clear();
                self.preview()?;
            }
            "sheet" => {
                self.sheet = num()?;
                self.preview()?;
            }
            "paper" => {
                self.lib.paper = num()?;
                self.output.clear();
                if self.screen == Preview {
                    self.preview()?;
                }
            }
            "gap" => {
                let steps = self.lib.gap_steps();
                self.lib.set_gap(if n == "1" {
                    steps + 1
                } else {
                    steps.saturating_sub(1)
                });
                self.output.clear();
                if self.screen == Preview {
                    self.preview()?;
                }
            }
            "save" | "print" | "share" | "view" => {
                let name = if self.screen == Archive {
                    self.archive.get(num()?).context("الملف غير متاح")?.clone()
                } else if !self.output.is_empty() {
                    self.output.clone()
                } else {
                    self.pdf()?
                };
                cmd = format!("{op}:{name}");
            }
            "keep_pdf" => {
                ensure!(
                    self.screen == Preview
                        && file_ok(value)
                        && value.starts_with("private")
                        && value.ends_with(".pdf"),
                    "ملف غير متاح"
                );
                let protected = n == "lock" || n == "bothlock";
                let name = crate::archive::store(
                    &self.root,
                    &mut self.lib,
                    self.one,
                    &self.root.join(value),
                    protected,
                )?;
                cmd = if matches!(n, "save" | "print" | "view" | "share") {
                    format!("{n}:{name}")
                } else if n.starts_with("both") {
                    format!("save:{name}")
                } else {
                    "toast:حُفظت النسخة في أرشيف PDF".into()
                };
            }
            "pdf_title" => {
                ensure!(self.screen == Archive, "الأرشيف مغلق");
                let file = self.archive.get(num()?).context("الملف غير متاح")?.clone();
                let mut info = crate::archive::info(&self.lib, &file);
                info.title = value.trim().chars().take(90).collect();
                ensure!(!info.title.is_empty(), "أدخل عنوان الملف");
                self.lib.pdfs.insert(file, info);
                self.query.clear();
            }
            "archive" => self.archive()?,
            "deletepdf" => {
                self.index = num()?;
                self.screen = DeletePdf;
            }
            "removepdf" => {
                let name = self.archive.get(self.index).context("الملف غير متاح")?;
                ensure!(crate::archive::valid(name), "ملف غير صالح");
                fs::remove_file(self.root.join(name))?;
                self.lib.pdfs.remove(name);
                if self.output == *name {
                    self.output.clear();
                }
                self.archive()?;
            }

            "theme" => {
                self.lib.theme = num()?;
                self.lib.accent = None;
                self.screen = Home;
            }
            "night" => self.lib.night = !self.lib.night,
            "protect" => self.lib.protect = !self.lib.protect,
            "lock" => {
                if self.lib.ask_unlock {
                    self.lib.ask_unlock = false;
                } else {
                    self.unlock_setup = true;
                    cmd = "auth".into();
                }
            }
            "backup" => self.screen = Backup,
            "export" => {
                let name = format!("backup{}.msr", stamp());
                backup::save(&self.root, &self.lib, &self.root.join(&name), value)?;
                self.screen = Settings;
                cmd = format!("save:{name}");
            }
            "open" => cmd = "open".into(),
            "restore_file" => {
                ensure!(file_ok(value) && value.starts_with("inbox"), "ملف غير صالح");
                self.incoming = value.into();
                self.screen = Restore;
            }
            "restore" => {
                let path = self.root.join(&self.incoming);
                backup::restore(&self.root, &mut self.lib, &path, value)?;
                let _ = fs::remove_file(path);
                self.incoming.clear();
                self.screen = Home;
                cmd = "toast:استُعيدت المستندات وملفات PDF".into();
            }
            _ => bail!("تعذر تنفيذ الطلب"),
        }
        Ok(cmd)
    }
}
fn turn(mut quad: geometry::Quad, angle: u8) -> geometry::Quad {
    for _ in 0..angle {
        quad = quad.map(|[x, y]| [1. - y, x]);
        quad.rotate_right(1);
    }
    quad
}
pub fn display_quad(p: &Page) -> geometry::Quad {
    turn(p.crop, p.angle)
}
