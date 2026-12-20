use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::{rngs::OsRng, RngCore};
use zeroize::Zeroize;

pub const MAGIC: &[u8; 4] = b"VLT1";
pub const FORMAT_VERSION: u8 = 1;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const KEY_LEN: usize = 32;
pub const HEADER_LEN: usize = 4 + 1 + SALT_LEN + NONCE_LEN;

// Argon2id parameters (64 MiB memory, 3 iterations, 4 lanes).
const ARGON2_M_COST_KIB: u32 = 65_536;
const ARGON2_T_COST: u32 = 3;
const ARGON2_P_COST: u32 = 4;

fn build_argon2() -> Result<Argon2<'static>, String> {
    let params = Params::new(
        ARGON2_M_COST_KIB,
        ARGON2_T_COST,
        ARGON2_P_COST,
        Some(KEY_LEN),
    )
    .map_err(|e| format!("Ошибка параметров Argon2id: {e}"))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Derives a 256-bit encryption key from the master password and random salt.
/// The master password itself is never stored anywhere.
pub fn derive_key(password: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; KEY_LEN], String> {
    let argon2 = build_argon2()?;
    let mut key = [0u8; KEY_LEN];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("Ошибка деривации ключа: {e}"))?;
    Ok(key)
}

/// Generates a new random salt and encrypts plaintext with the derived key.
pub fn encrypt_new(
    plaintext: &[u8],
    password: &str,
) -> Result<([u8; KEY_LEN], [u8; SALT_LEN], Vec<u8>), String> {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    let key = derive_key(password, &salt)?;
    let blob = encrypt_with_key(plaintext, &key, &salt)?;
    Ok((key, salt, blob))
}

/// Encrypts plaintext using an existing session key and salt with a fresh random nonce.
pub fn encrypt_with_key(
    plaintext: &[u8],
    key: &[u8; KEY_LEN],
    salt: &[u8; SALT_LEN],
) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("Ошибка инициализации шифра: {e}"))?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| "Не удалось зашифровать хранилище".to_string())?;

    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.push(FORMAT_VERSION);
    out.extend_from_slice(salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts vault bytes using the master password.
/// Returns (derived_key, salt, plaintext_bytes).
pub fn decrypt_bytes(
    data: &[u8],
    password: &str,
) -> Result<([u8; KEY_LEN], [u8; SALT_LEN], Vec<u8>), String> {
    if data.len() < HEADER_LEN + 16 {
        return Err("Файл хранилища повреждён или имеет неверный формат".to_string());
    }
    if &data[0..4] != MAGIC {
        return Err("Неверная сигнатура файла хранилища".to_string());
    }
    if data[4] != FORMAT_VERSION {
        return Err(format!("Неподдерживаемая версия формата хранилища: {}", data[4]));
    }

    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&data[5..5 + SALT_LEN]);

    let nonce_start = 5 + SALT_LEN;
    let nonce_bytes = &data[nonce_start..nonce_start + NONCE_LEN];
    let ciphertext = &data[nonce_start + NONCE_LEN..];

    let mut key = derive_key(password, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| {
        key.zeroize();
        format!("Ошибка инициализации шифра: {e}")
    })?;

    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher.decrypt(nonce, ciphertext).map_err(|_| {
        key.zeroize();
        "Неверный мастер-пароль или повреждённые данные".to_string()
    })?;

    Ok((key, salt, plaintext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_encrypt_decrypt() {
        let secret = br#"{"entries":[{"title":"GitHub"}]}"#;
        let password = "correct-horse-battery-staple";

        let (mut key, salt, blob) = encrypt_new(secret, password).unwrap();
        let (mut dec_key, dec_salt, plaintext) = decrypt_bytes(&blob, password).unwrap();

        assert_eq!(salt, dec_salt);
        assert_eq!(key, dec_key);
        assert_eq!(plaintext, secret);

        key.zeroize();
        dec_key.zeroize();
    }

    #[test]
    fn wrong_password_fails() {
        let secret = b"top secret vault payload";
        let (_, _, blob) = encrypt_new(secret, "right-password").unwrap();
        let err = decrypt_bytes(&blob, "wrong-password").unwrap_err();
        assert!(err.contains("Неверный мастер-пароль"));
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let secret = b"integrity check data";
        let (_, _, mut blob) = encrypt_new(secret, "strong-pass").unwrap();
        let last = blob.len() - 1;
        blob[last] ^= 0xFF;
        assert!(decrypt_bytes(&blob, "strong-pass").is_err());
    }

    #[test]
    fn reencrypt_uses_fresh_nonce() {
        let secret = b"same payload";
        let (key, salt, blob1) = encrypt_new(secret, "pw123456").unwrap();
        let blob2 = encrypt_with_key(secret, &key, &salt).unwrap();
        assert_ne!(blob1, blob2);
        let (_, _, pt2) = decrypt_bytes(&blob2, "pw123456").unwrap();
        assert_eq!(pt2, secret);
    }
}
