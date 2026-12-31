// A private, self-contained archive for the Rust trial. Never extract user-provided
// filenames. The authenticated index defines a bounded sequence of image records.
use crate::library::{original, Library};
use aes_gcm::{
    aead::{rand_core::RngCore, Aead, OsRng},
    Aes256Gcm, KeyInit, Nonce,
};
use anyhow::{anyhow, ensure, Result};
use argon2::Argon2;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use zeroize::Zeroizing;
fn cipher(password: &str, salt: &[u8]) -> Result<Aes256Gcm> {
    ensure!(
        password.chars().count() >= 8,
        "اختر كلمة مرور من 8 أحرف أو أكثر"
    );
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|_| anyhow!("تعذر إعداد النسخة"))?;
    Ok(Aes256Gcm::new_from_slice(&*key).unwrap())
}

use crate::archive;
use serde::{Deserialize, Serialize};
const BLOCK: usize = 1024 * 1024;
const MAX_RECORD: u64 = 49 * 1024 * 1024;
const MAX_ARCHIVE: u64 = 1024 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Index {
    library: Library,
    pdf: Vec<(archive::Info, u64)>,
}
fn nonce(n: u64) -> [u8; 12] {
    let mut bytes = [0; 12];
    bytes[4..].copy_from_slice(&n.to_be_bytes());
    bytes
}
pub fn save(root: &Path, lib: &Library, path: &Path, password: &str) -> Result<()> {
    let mut salt = [0; 16];
    OsRng.fill_bytes(&mut salt);
    let aes = cipher(password, &salt)?;
    lib.validate()?;
    let files = archive::all(root, lib)?;
    let mut index = Index {
        library: lib.clone(),
        pdf: vec![],
    };
    index.library.active = None;
    index.library.pending = None;
    index.library.ask_unlock = false;
    index.library.access = None;
    index.library.pdfs.clear();
    for name in &files {
        let len = fs::metadata(root.join(name))?.len();
        ensure!(len > 0 && len < MAX_ARCHIVE, "حجم ملف PDF غير صالح");
        index.pdf.push((archive::info(lib, name), len));
    }
    let mut out = File::create_new(path)?;
    let result = (|| -> Result<()> {
        out.write_all(b"MSR2")?;
        out.write_all(&salt)?;
        let mut n = 0u64;
        let mut total = 20u64;
        // Strictly increasing record numbers for this randomly salted key.
        let mut record = |data: &[u8]| -> Result<()> {
            ensure!(data.len() as u64 + 16 <= MAX_RECORD, "سجل النسخة كبير جدًا");
            total += 24 + data.len() as u64;
            ensure!(
                total <= MAX_ARCHIVE,
                "تجاوزت النسخة حد الاستعادة البالغ ١ غيغابايت"
            );
            let encrypted = aes
                .encrypt(Nonce::from_slice(&nonce(n)), data)
                .map_err(|_| anyhow!("تعذّر التشفير"))?;
            n += 1;
            out.write_all(&(encrypted.len() as u64).to_le_bytes())?;
            out.write_all(&encrypted)?;
            Ok(())
        };
        record(&serde_json::to_vec(&index)?)?;
        for p in index.library.docs.iter().flat_map(|d| &d.pages) {
            record(&fs::read(original(root, p.id))?)?;
        }
        let mut buf = vec![0u8; BLOCK];
        for (name, (_, len)) in files.iter().zip(&index.pdf) {
            let mut f = File::open(root.join(name))?;
            let mut remaining = *len;
            while remaining > 0 {
                let count = remaining.min(BLOCK as u64) as usize;
                f.read_exact(&mut buf[..count])?;
                record(&buf[..count])?;
                remaining -= count as u64;
            }
        }
        out.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}
pub fn restore(root: &Path, lib: &mut Library, path: &Path, password: &str) -> Result<()> {
    let mut file = File::open(path)?;

    let mut magic = [0; 4];
    file.read_exact(&mut magic)?;
    #[cfg(target_os = "android")]
    if &magic == b"MSKT" || &magic[..2] == b"PK" {
        return crate::legacy::restore(root, lib, path, password);
    }
    ensure!(file.metadata()?.len() <= MAX_ARCHIVE, "النسخة كبيرة جدًا");
    let legacy = &magic == b"MSR1";
    ensure!(legacy || &magic == b"MSR2", "النسخة ليست من تجربة Rust");
    let mut salt = [0; 16];
    file.read_exact(&mut salt)?;
    let aes = cipher(password, &salt)?;
    let mut seq = 0;
    let mut record = |old_id: u64, limit: u64| -> Result<Vec<u8>> {
        let mut buf = [0; 8];
        file.read_exact(&mut buf)?;
        let len = u64::from_le_bytes(buf);
        ensure!((16..=limit).contains(&len), "سجل النسخة غير صالح");
        let mut enc = vec![0; len as usize];
        file.read_exact(&mut enc)?;
        let n = if legacy { old_id } else { seq };
        seq += 1;
        aes.decrypt(Nonce::from_slice(&nonce(n)), enc.as_ref())
            .map_err(|_| anyhow!("كلمة المرور غير صحيحة أو النسخة تالفة"))
    };
    let head = record(0, MAX_RECORD)?;
    let mut incoming = if legacy {
        Index {
            library: serde_json::from_slice(&head)?,
            pdf: vec![],
        }
    } else {
        serde_json::from_slice(&head)?
    };
    incoming.library.validate()?;
    let mut merged = lib.clone();
    let mut staged = Vec::new();
    let result = (|| -> Result<()> {
        for (name, t) in &incoming.library.prefs.templates {
            if merged.prefs.templates.len() < 64 {
                merged
                    .prefs
                    .templates
                    .entry(name.clone())
                    .or_insert_with(|| t.clone());
            }
        }
        let demos = &incoming.library.demos;
        for d in &mut incoming.library.docs {
            merged.next = merged
                .next
                .checked_add(1)
                .ok_or_else(|| anyhow!("المكتبة ممتلئة"))?;
            if demos.contains(&d.id) {
                merged.demos.push(merged.next);
            }
            d.id = merged.next;
            d.selected = false;
            for p in &mut d.pages {
                let data = record(p.id, MAX_RECORD)?;
                merged.next = merged
                    .next
                    .checked_add(1)
                    .ok_or_else(|| anyhow!("المكتبة ممتلئة"))?;
                p.id = merged.next;
                let dest = original(root, p.id);
                let thumb = crate::library::thumbnail(root, p.id);
                ensure!(!thumb.exists(), "ملف مصغّر موجود");
                let mut f = File::create_new(&dest)?;
                staged.push(dest);
                f.write_all(&data)?;
                drop(f);
                staged.push(thumb);
                p.refresh(root)?;
            }
            merged.docs.push(d.clone());
        }
        for (item, len) in incoming.pdf {
            archive::validate(&item)?;
            ensure!(len > 0 && len <= MAX_ARCHIVE, "حجم PDF غير صالح");
            let name = archive::fresh(root, item.locked);
            let dest = root.join(&name);
            let mut f = File::create_new(&dest)?;
            staged.push(dest);
            let mut left = len;
            while left > 0 {
                let count = left.min(BLOCK as u64);
                let bytes = record(0, count + 16)?;
                ensure!(
                    bytes.len() as u64 == count && (left != len || bytes.starts_with(b"%PDF-")),
                    "ملف PDF غير صالح"
                );
                f.write_all(&bytes)?;
                left -= count;
            }
            f.sync_all()?;
            merged.pdfs.insert(name, item);
        }
        Ok(())
    })();
    drop(record);
    let result = result.and_then(|()| -> Result<()> {
        ensure!(file.read(&mut [0u8; 1])? == 0, "بيانات زائدة في النسخة");
        merged.save(root)?;
        *lib = merged;
        Ok(())
    });
    if result.is_err() {
        for p in staged {
            let _ = fs::remove_file(p);
        }
    }
    result
}
