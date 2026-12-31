// A local application gate, independent of device authentication and PDF
// encryption. Only the standard Argon2 PHC verifier is stored on this device.
use aes_gcm::aead::{rand_core::RngCore, OsRng};
use anyhow::{anyhow, ensure, Result};
use argon2::{password_hash::SaltString, Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
pub fn verifier(password: &str) -> Result<String> {
    ensure!(
        (8..=128).contains(&password.chars().count()),
        "استخدم من ٨ إلى ١٢٨ حرفًا"
    );
    let mut random = [0u8; 16];
    OsRng.fill_bytes(&mut random);
    let salt = SaltString::encode_b64(&random).map_err(|_| anyhow!("تعذر إنشاء القفل"))?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|_| anyhow!("تعذر حفظ كلمة المرور"))?
        .to_string())
}
pub fn check(phc: &str, password: &str) -> Result<()> {
    #[cfg(target_os = "android")]
    if phc.starts_with("v4:") {
        ensure!(
            crate::android_vision::check_legacy_gate(phc, password),
            "كلمة المرور غير مطابقة"
        );
        return Ok(());
    }
    let hash = PasswordHash::new(phc).map_err(|_| anyhow!("تعذر قراءة القفل"))?;
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .map_err(|_| anyhow!("كلمة المرور غير مطابقة"))
}
