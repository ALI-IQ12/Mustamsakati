// Call the original app's PDF 2.0 exporter primitives on the current worker.
// Neither the password nor a plaintext temporary PDF crosses this boundary.
use crate::{
    app::{stamp, App, Screen},
    pdf,
};
use anyhow::{ensure, Result};
use image::RgbImage;
use jni::{
    objects::{
        JByteArray, JObject, JString,
        JValueGen::{Int, Object},
    },
    JNIEnv,
};
use std::fs;
struct Copy<'local, 'a> {
    env: &'a mut JNIEnv<'local>,
    options: JObject<'local>,
    encrypted: bool,
    marked: bool,
}
impl pdf::Options for Copy<'_, '_> {
    fn security(&mut self, id: usize) -> Result<(String, String)> {
        let dict = JString::from(
            self.env
                .call_method(&self.options, "dictionary", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let trailer = JString::from(
            self.env
                .call_method(
                    &self.options,
                    "trailer",
                    "(I)Ljava/lang/String;",
                    &[Int(id as i32)],
                )?
                .l()?,
        );
        let dict: String = self.env.get_string(&dict)?.into();
        let trailer: String = self.env.get_string(&trailer)?.into();
        ensure!(dict.is_empty() == trailer.is_empty());
        self.encrypted = !dict.is_empty();
        self.marked = self
            .env
            .call_method(&self.options, "marked", "()Z", &[])?
            .z()?;
        ensure!(self.encrypted || self.marked);
        Ok((dict, trailer))
    }
    fn stream(&mut self, data: Vec<u8>) -> Result<Vec<u8>> {
        if !self.encrypted {
            return Ok(data);
        }
        self.env.with_local_frame(8, |e| -> Result<_> {
            let raw = e.byte_array_from_slice(&data)?;
            let cipher = JByteArray::from(
                e.call_method(&self.options, "stream", "([B)[B", &[Object(&raw)])?
                    .l()?,
            );
            Ok(e.convert_byte_array(&cipher)?)
        })
    }
    fn overlay(&mut self, im: &mut RgbImage) -> Result<()> {
        if !self.marked {
            return Ok(());
        }
        self.env.with_local_frame(8, |e| -> Result<_> {
            let (w, h) = im.dimensions();
            let pixels = JByteArray::from(
                e.call_method(
                    &self.options,
                    "overlay",
                    "(II)[B",
                    &[Int(w as i32), Int(h as i32)],
                )?
                .l()?,
            );
            let mask = e.convert_byte_array(&pixels)?;
            ensure!(mask.len() == w as usize * h as usize && mask.iter().any(|&a| a > 0));
            // Only darken, so black text and previously applied redactions stay black.
            for (p, a) in im.pixels_mut().zip(mask) {
                if a != 0 {
                    for c in &mut p.0 {
                        *c = ((*c as u32 * (1020 - a as u32)) / 1020) as u8;
                    }
                }
            }
            Ok(())
        })
    }
}
pub fn export<'local>(
    env: &mut JNIEnv<'local>,
    options: JObject<'local>,
    app: &App,
) -> Result<String> {
    ensure!(app.screen == Screen::Preview);
    let name = format!("private{}.pdf", stamp());
    let dst = app.root.join(&name);
    let mut copy = Copy {
        env,
        options,
        encrypted: false,
        marked: false,
    };
    if let Err(err) = pdf::write_to(&app.root, &app.lib, app.one, &dst, Some(&mut copy)) {
        let _ = fs::remove_file(&dst);
        return Err(err);
    }
    Ok(name)
}
