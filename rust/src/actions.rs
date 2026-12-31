// Dialog data is transient. Only validated changes go into the library.
use super::*;
use serde_json::json;

impl App {
    pub(super) fn panel(&mut self, action: &str) -> Result<String> {
        let panel = match action {
            "prefs" => json!({"type":"scan","prefs":self.lib.prefs}),
            "strength" => {
                let p = self.page()?;
                json!({"type":"strength","values":p.adjust.values,"haze":p.haze.unwrap_or(p.adjust.values[1]/2)})
            }
            "dimensions" => {
                json!({"type":"size","size":self.current()?.size.unwrap_or([85.6,53.98])})
            }
            "profiles" => {
                json!({"type":"paper","current":self.lib.template(),"templates":self.lib.prefs.templates})
            }
            "gallery_crop" => {
                let page = self.page()?.clone();
                let card = is_card(self.current()?.kind);
                let src = &self.cached.as_ref().context("الصورة غير متاحة")?.1;
                let session = self.crop_session.as_mut().context("انتهت جلسة القص")?;
                let reference = session
                    .reference
                    .get_or_insert_with(|| crate::vision::reference(src, card, false));
                let mut list = vec![session.rust_choice];
                let mut labels = vec!["Rust"];
                let mut add = |q: geometry::Quad, label| {
                    if geometry::valid(&q)
                        && !list.iter().any(|a| {
                            a.iter()
                                .flatten()
                                .zip(q.iter().flatten())
                                .all(|(a, b)| (a - b).abs() < 0.009)
                        })
                    {
                        list.push(q);
                        labels.push(label);
                    }
                };
                if let Some(r) = reference.iter().find(|r| r.confidence > 0.) {
                    add(r.quad, "4.0");
                }
                for q in session.candidates.iter().take(5) {
                    add(*q, "بديل");
                }
                let landscape = page.angle % 2 == 1;
                let ratio = src.width() as f64 / src.height() as f64;
                let wide = crate::precision::margin(
                    display_quad(&page),
                    if landscape { 1. / ratio } else { ratio },
                    true,
                );
                add(turn(wide, (4 - page.angle) % 4), "أوسع");
                let tight = crate::precision::margin(
                    display_quad(&page),
                    if landscape { 1. / ratio } else { ratio },
                    false,
                );
                add(turn(tight, (4 - page.angle) % 4), "أضيق");
                add(geometry::FULL, "صورة كاملة");
                let items: Vec<_> = list
                    .into_iter()
                    .zip(labels)
                    .map(|(q, label)| json!({"label":label,"quad":turn(q,page.angle)}))
                    .collect();
                json!({"type":"crop","items":items})
            }
            _ => bail!("خيار غير متاح"),
        };
        Ok(format!("dialog:{panel}"))
    }
    pub(super) fn print_setting(&mut self, op: &str, n: &str, value: &str) -> Result<()> {
        match op {
            "size" => {
                let dims: [f32; 2] = serde_json::from_str(value)?;
                ensure!(
                    crate::options::size_ok(dims),
                    "العرض 10–132 مم والارتفاع 10–180 مم"
                );
                let id = self.id()?;
                self.lib.edit(id)?.size = Some(dims);
            }
            "profile_save" | "profile_store" => {
                let mut t = self.lib.template();
                let draft: String;
                let name = if op == "profile_store" {
                    let (key, [edge, pack, landscape]): (String, [bool; 3]) =
                        serde_json::from_str(value)?;
                    t.edge = edge;
                    t.pack = pack;
                    t.landscape = landscape;
                    draft = key;
                    draft.trim()
                } else {
                    value.trim()
                };
                ensure!(
                    !name.is_empty() && name.chars().count() <= 48,
                    "أدخل اسم القالب"
                );
                ensure!(
                    self.lib.prefs.templates.len() < 64
                        || self.lib.prefs.templates.contains_key(name),
                    "احذف قالبًا قبل إضافة آخر"
                );
                self.lib.prefs.templates.insert(name.to_string(), t);
                return Ok(());
            }
            "profile_delete" => {
                self.lib.prefs.templates.remove(value);
                return Ok(());
            }
            "profile_use" => {
                let t = self
                    .lib
                    .prefs
                    .templates
                    .get(value)
                    .context("القالب غير متاح")?
                    .clone();
                self.lib.use_template(t);
            }
            "ruler_apply" => {
                let mm = value.parse::<f32>()?;
                ensure!(
                    (95.2..=105.3).contains(&mm),
                    "راجع مقياس الطباعة 100٪ وقياس المسطرة"
                );
                let points = ((1000000. / mm).round() as i32 - 10000).clamp(-500, 500);
                self.lib.calibration = (points as f32 / 100.).round() as i8;
                self.lib.fine = (points - self.lib.calibration as i32 * 100) as i8;
            }
            "paper_flags" => {
                let [edge, pack, auto]: [bool; 3] = serde_json::from_str(value)?;
                self.lib.prefs.edge = edge;
                self.lib.prefs.separate = !pack;
                self.lib.prefs.portrait = !auto;
            }
            "relocate" => {
                let i = n.parse::<usize>()?;
                let j = value.parse::<usize>()?;
                if self.screen == Order {
                    let indexes: Vec<_> = self
                        .lib
                        .docs
                        .iter()
                        .enumerate()
                        .filter(|(_, d)| !d.trash)
                        .map(|(i, _)| i)
                        .collect();
                    ensure!(i < indexes.len() && j < indexes.len(), "تغيّر الترتيب");
                    for k in i.min(j)..i.max(j) {
                        let a = if i < j { k } else { i + j - k };
                        let b = if i < j { k + 1 } else { a - 1 };
                        self.lib.docs.swap(indexes[a], indexes[b]);
                    }
                } else {
                    ensure!(self.screen == Book);
                    let id = self.id()?;
                    let pages = &mut self.lib.edit(id)?.pages;
                    ensure!(i < pages.len() && j < pages.len());
                    let p = pages.remove(i);
                    pages.insert(j, p);
                }
            }
            _ => bail!("خيار غير صالح"),
        }
        self.lib.layout.clear();
        self.output.clear();
        Ok(())
    }
    pub(super) fn replace_image(&mut self, files: &str, index: usize) -> Result<String> {
        let file = files.split(',').next().context("اختر صورة")?;
        ensure!(file_ok(file) && (file.starts_with("inbox") || file.starts_with("capture")));
        let id = self.id()?;
        self.prepare_edit(index)?;
        let layout = self.lib.layout.clone();
        let result = self.lib.add(&self.root, id, &self.root.join(file));
        for f in files
            .split(',')
            .filter(|s| file_ok(s) && (s.starts_with("inbox") || s.starts_with("capture")))
        {
            let _ = fs::remove_file(self.root.join(f));
        }
        result?;
        self.lib.layout = layout;
        self.draft = self.lib.edit(id)?.pages.pop();
        self.begin_crop()?;
        Ok("toast:تُستبدل الصورة عند حفظ التعديلات فقط".into())
    }
}
