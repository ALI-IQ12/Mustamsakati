use crate::{archive, library::*};
use anyhow::{ensure, Result};
use serde::Deserialize;
use std::{fs, io::Read, path::Path};
#[derive(Deserialize)]
struct Record {
    title: String,
    folder: String,
    member: String,
    date: u64,
    #[serde(default)]
    pages: Vec<String>,
    #[serde(default)]
    category: String,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    size: [f32; 2],
}
#[derive(Deserialize)]
struct Index {
    docs: Vec<Record>,
    pdfs: Vec<Record>,
    #[serde(default)]
    gate: Option<String>,
    #[serde(default)]
    device_lock: bool,
    #[serde(default)]
    secure: Option<bool>,
}

// Migrate only the saved (rendered) images and PDFs. V4 sources and their
// revisions must remain untouched even if the process dies or storage fills up.
pub fn upgrade(files: &Path, index: &str) -> Result<()> {
    let root = files.join("studio-v5");
    if root.is_dir() {
        return Ok(());
    }
    let mut data: Index = serde_json::from_str(index)?;
    data.docs.sort_by_key(|doc| doc.date);
    let pending = files.join(".studio-v5-preparing");
    if pending.exists() {
        fs::remove_dir_all(&pending)?;
    }
    fs::create_dir(&pending)?;
    let result = (|| -> Result<()> {
        let mut lib = Library::load(&pending)?;
        lib.ask_unlock = data.device_lock;
        lib.access = data.gate.take();
        lib.protect = data.secure.unwrap_or(true);
        if data.docs.is_empty() && data.pdfs.is_empty() {
            lib.save(&pending)?;
        } else {
            import_data(&pending, &mut lib, files, data, true)?;
        }
        fs::rename(&pending, &root)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(pending);
    }
    result
}
fn acquire(src: &Path, dst: &Path, installed: bool) -> Result<()> {
    if installed {
        ensure!(src.symlink_metadata()?.is_file());
        fs::copy(src, dst)?;
    } else {
        fs::rename(src, dst)?;
    }
    Ok(())
}
pub fn import(root: &Path, lib: &mut Library, stage: &Path, index: &str) -> Result<()> {
    import_data(root, lib, stage, serde_json::from_str(index)?, false)
}
fn import_data(
    root: &Path,
    lib: &mut Library,
    stage: &Path,
    data: Index,
    installed: bool,
) -> Result<()> {
    ensure!(
        !data.docs.is_empty() || !data.pdfs.is_empty(),
        "النسخة فارغة"
    );
    let mut next = lib.clone();
    let mut files = Vec::new();
    let result = (|| -> Result<()> {
        for d in data.docs {
            ensure!(crate::app::file_ok(&d.folder) && !d.pages.is_empty());
            let dir = stage.join("documents").join(d.folder);
            let kind = KINDS.iter().position(|s| *s == d.category).unwrap_or(8);
            let id = next.create(kind);
            let doc = next.edit(id)?;
            doc.name = d.title;
            doc.folder = d.member;
            doc.selected = false;
            if is_card(kind) && crate::options::size_ok(d.size) {
                doc.size = Some(d.size);
            }
            for f in d.pages {
                ensure!(crate::app::file_ok(&f) && f.ends_with(".jpg"));
                let path = dir.join(f);
                let im = load_photo(&path, 900)?;
                next.next += 1;
                let n = next.next;
                let page = Page {
                    id: n,
                    angle: 0,
                    crop: crate::geometry::FULL,
                    keep_ratio: true,
                    tidy_edges: false,
                    visual: None,
                    adjust: crate::enhance::PRESETS[0].1,
                    haze: None,
                    quality: crate::enhance::quality(&im),
                    masks: vec![],
                };
                let dest = original(root, n);
                let thumb = thumbnail(root, n);
                ensure!(!dest.exists() && !thumb.exists());
                acquire(&path, &dest, installed)?;
                files.extend([dest, thumb]);
                page.refresh(root)?;
                next.edit(id)?.pages.push(page);
            }
        }
        for d in data.pdfs {
            ensure!(crate::app::file_ok(&d.folder));
            let path = stage.join("saved-pdfs").join(d.folder).join("document.pdf");
            let mut magic = [0; 5];
            fs::File::open(&path)?.read_exact(&mut magic)?;
            ensure!(&magic == b"%PDF-");
            let name = archive::fresh(root, d.locked);
            let dest = root.join(&name);
            acquire(&path, &dest, installed)?;
            files.push(dest);
            next.pdfs.insert(
                name,
                archive::Info {
                    title: d.title.chars().take(90).collect(),
                    folder: d.member.chars().take(40).collect(),
                    created: d.date,
                    locked: d.locked,
                },
            );
        }
        next.active = None;
        next.layout = lib.layout.clone();
        next.save(root)?;
        *lib = next;
        Ok(())
    })();
    if result.is_err() {
        for f in files {
            let _ = fs::remove_file(f);
        }
    }
    result
}
#[cfg(target_os = "android")]
pub fn restore(root: &Path, lib: &mut Library, from: &Path, password: &str) -> Result<()> {
    let stage = root.join(format!("migration-{}", crate::app::stamp()));
    fs::create_dir(&stage)?;
    let result = crate::android_vision::legacy(from, &stage, password)
        .and_then(|s| import(root, lib, &stage, &s));
    let _ = fs::remove_dir_all(stage);
    result
}
