// The filename is generated locally. User titles and folders never become paths.
use crate::{app::stamp, library::Library};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Info {
    pub title: String,
    pub folder: String,
    pub created: u64,
    pub locked: bool,
}
pub fn valid(name: &str) -> bool {
    name.strip_prefix("print")
        .or_else(|| name.strip_prefix("locked"))
        .and_then(|s| s.strip_suffix(".pdf"))
        .is_some_and(|s| {
            !s.is_empty()
                && s.len() <= 20
                && s.bytes().all(|b| b.is_ascii_digit())
                && s.parse::<u64>().is_ok()
        })
}
pub fn info(lib: &Library, name: &str) -> Info {
    let locked = name.starts_with("locked");
    lib.pdfs.get(name).cloned().unwrap_or_else(|| Info {
        title: "ملف PDF".into(),
        folder: String::new(),
        locked,
        created: name
            .trim_start_matches("locked")
            .trim_start_matches("print")
            .trim_end_matches(".pdf")
            .parse()
            .unwrap_or_default(),
    })
}
pub fn all(root: &Path, lib: &Library) -> Result<Vec<String>> {
    let mut list = vec![];
    for e in fs::read_dir(root)? {
        let file = e?;
        if !file.file_type()?.is_file() {
            continue;
        }
        let s = file.file_name().to_string_lossy().into_owned();
        if valid(&s) {
            list.push(s);
        }
    }
    list.sort_by_cached_key(|s| std::cmp::Reverse((info(lib, s).created, s.clone())));
    Ok(list)
}
pub fn fresh(root: &Path, locked: bool) -> String {
    let prefix = if locked { "locked" } else { "print" };
    let mut id = stamp();
    loop {
        let name = format!("{prefix}{id}.pdf");
        if !root.join(&name).exists() {
            return name;
        }
        id += 1;
    }
}
pub fn store(
    root: &Path,
    lib: &mut Library,
    one: Option<u64>,
    source: &Path,
    locked: bool,
) -> Result<String> {
    let name = fresh(root, locked);
    let docs = lib.queue(one);
    let title = docs
        .iter()
        .map(|d| d.name.as_str())
        .collect::<Vec<_>>()
        .join(" · ")
        .chars()
        .take(92)
        .collect();
    let folder = docs.first().map(|d| d.folder.clone()).unwrap_or_default();
    let data = Info {
        title,
        folder,
        created: stamp() as u64,
        locked,
    };
    fs::rename(source, root.join(&name))?;
    lib.pdfs.insert(name.clone(), data);
    Ok(name)
}
pub fn validate(info: &Info) -> Result<()> {
    ensure!(
        info.title.chars().count() <= 128 && info.folder.chars().count() <= 128,
        "بيانات PDF غير صالحة"
    );
    Ok(())
}

// Civil date in UTC, derived from the saved Unix milliseconds (no network or locale dependency).
pub fn date(ms: u64) -> String {
    let z = (ms / 86_400_000) as i64 + 719468;
    let era = z / 146097;
    let day = z % 146097;
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let ordinal = day - (year * 365 + year / 4 - year / 100);
    let month = (5 * ordinal + 2) / 153;
    let d = ordinal - (153 * month + 2) / 5 + 1;
    let m = if month < 10 { month + 3 } else { month - 9 };
    let y = era * 400 + year + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
