use crate::{enhance::Adjust, geometry, vision::Proposal};
use anyhow::{ensure, Result};
use image::{imageops, RgbImage};
use jni::{
    objects::{
        JByteArray, JFloatArray,
        JValueGen::{Bool, Int, Object},
    },
    JNIEnv, JavaVM,
};
use std::{path::Path, sync::OnceLock};

static VM: OnceLock<JavaVM> = OnceLock::new();
const BRIDGE: &str = "iq/mustamsakati/rebuild/VisionBridge";
pub fn init(env: &JNIEnv) {
    if VM.get().is_none() {
        if let Ok(vm) = env.get_java_vm() {
            let _ = VM.set(vm);
        }
    }
}
// Calls originate on the Android worker and never on a view
// draw. Leave the JNI environment usable if a device lacks a native library.
fn bridge<T>(f: impl FnOnce(&mut JNIEnv) -> Result<T>) -> Option<T> {
    let mut env = VM.get()?.get_env().ok()?;
    let result = env.with_local_frame(12, |e| f(e));
    if env.exception_check().unwrap_or(true) {
        let _ = env.exception_clear();
        return None;
    }
    result.ok()
}
pub fn reference(im: &RgbImage, card: bool, batch: bool) -> Vec<Proposal> {
    bridge(|e| {
        let (w, h) = im.dimensions();
        let scale = (700. / w.max(h) as f64).min(1.);
        let resized;
        let im = if scale < 1. {
            resized = imageops::resize(
                im,
                (w as f64 * scale).round().max(1.) as u32,
                (h as f64 * scale).round().max(1.) as u32,
                imageops::FilterType::Triangle,
            );
            &resized
        } else {
            im
        };
        let (w, h) = im.dimensions();
        ensure!(w >= 20 && h >= 20);
        let pixels = e.byte_array_from_slice(im.as_raw())?;
        let data = JFloatArray::from(
            e.call_static_method(
                BRIDGE,
                "detect",
                "([BIIZZ)[F",
                &[
                    Object(&pixels),
                    Int(w as i32),
                    Int(h as i32),
                    Bool(card as u8),
                    Bool(batch as u8),
                ],
            )?
            .l()?,
        );
        let size = e.get_array_length(&data)? as usize;
        ensure!(size <= 90 && size % 9 == 0);
        let mut raw = vec![0f32; size];
        e.get_float_array_region(&data, 0, &mut raw)?;
        Ok(raw
            .chunks_exact(9)
            .filter_map(|row| {
                let q = [0, 1, 2, 3].map(|i| [row[1 + 2 * i] as f64, row[2 + 2 * i] as f64]);
                geometry::valid(&q).then_some(Proposal {
                    confidence: row[0] as f64,
                    quad: q,
                })
            })
            .collect())
    })
    .unwrap_or_default()
}
pub fn suggest(im: &RgbImage) -> Option<usize> {
    bridge(|e| {
        let m = im.width().max(im.height());
        let mini = imageops::thumbnail(
            im,
            (360 * im.width() / m).max(2),
            (360 * im.height() / m).max(2),
        );
        let pixels = e.byte_array_from_slice(mini.as_raw())?;
        let k = e
            .call_static_method(
                BRIDGE,
                "suggest",
                "([BII)I",
                &[
                    Object(&pixels),
                    Int(mini.width() as i32),
                    Int(mini.height() as i32),
                ],
            )?
            .i()?;
        ensure!((0..=8).contains(&k));
        Ok(k as usize)
    })
}
pub fn decode(path: &Path, limit: u32) -> Option<RgbImage> {
    bridge(|e| {
        let file = e.new_string(path.to_string_lossy())?;
        let data = JByteArray::from(
            e.call_static_method(
                BRIDGE,
                "decode",
                "(Ljava/lang/String;I)[B",
                &[Object(&file), Int(limit as i32)],
            )?
            .l()?,
        );
        let mut bytes = e.convert_byte_array(&data)?;
        ensure!(bytes.len() >= 8);
        let w = u32::from_be_bytes(bytes[0..4].try_into()?);
        let h = u32::from_be_bytes(bytes[4..8].try_into()?);
        ensure!(w.min(h) >= 2 && w.max(h) <= limit);
        bytes.drain(..8);
        RgbImage::from_raw(w, h, bytes).ok_or_else(|| anyhow::anyhow!("تعذّرت قراءة الصورة"))
    })
}
pub fn enhance(im: &mut RgbImage, settings: Adjust, haze: u8) -> bool {
    bridge(|e| {
        let data = e.byte_array_from_slice(im.as_raw())?;
        let [a, b, c, d, f, g] = settings.values.map(|v| Int(v as i32));
        e.call_static_method(
            BRIDGE,
            "enhance",
            "([BIIIIIIIII)V",
            &[
                Object(&data),
                Int(im.width() as i32),
                Int(im.height() as i32),
                a,
                b,
                c,
                d,
                f,
                g,
                Int(haze as i32),
            ],
        )?;
        im.as_mut().copy_from_slice(&e.convert_byte_array(&data)?);
        Ok(())
    })
    .is_some()
}
pub fn legacy(from: &Path, stage: &Path, password: &str) -> Result<String> {
    bridge(|env| {
        let f = env.new_string(from.to_string_lossy())?;
        let s = env.new_string(stage.to_string_lossy())?;
        let p = env.new_string(password)?;
        let out = jni::objects::JString::from(
            env.call_static_method(
                "iq/mustamsakati/rebuild/Legacy",
                "read",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[Object(&f), Object(&s), Object(&p)],
            )?
            .l()?,
        );
        let index: String = env.get_string(&out)?.into();
        Ok(index)
    })
    .ok_or_else(|| anyhow::anyhow!("تعذر فتح نسخة الإصدار الرابع. راجع كلمة المرور وسلامة الملف"))
}

pub fn check_legacy_gate(verifier: &str, password: &str) -> bool {
    bridge(|env| {
        let gate = env.new_string(verifier)?;
        let supplied = env.new_string(password)?;
        Ok(env
            .call_static_method(
                "iq/mustamsakati/rebuild/Legacy",
                "verify",
                "(Ljava/lang/String;Ljava/lang/String;)Z",
                &[Object(&gate), Object(&supplied)],
            )?
            .z()?)
    })
    .unwrap_or(false)
}
