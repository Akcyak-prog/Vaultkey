use hmac::{Hmac, Mac};
use serde::Serialize;
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

#[derive(Debug, Clone, Serialize)]
pub struct TotpCode {
    pub code: String,
    pub seconds_remaining: u64,
    pub period: u64,
}

/// Extracts a clean Base32 secret from either a raw secret string
/// (spaces/hyphens allowed) or an `otpauth://totp/...` URI.
pub fn extract_secret(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("TOTP-секрет пуст".to_string());
    }

    if trimmed.to_lowercase().starts_with("otpauth://") {
        let query = trimmed
            .split_once('?')
            .map(|(_, q)| q)
            .ok_or_else(|| "В ссылке otpauth:// отсутствует параметр secret".to_string())?;
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k.eq_ignore_ascii_case("secret") {
                    let clean = v.trim();
                    if clean.is_empty() {
                        break;
                    }
                    return Ok(clean.to_string());
                }
            }
        }
        return Err("В ссылке otpauth:// не найден параметр secret".to_string());
    }

    Ok(trimmed.to_string())
}

/// Decodes RFC 4648 Base32 (case-insensitive, ignores spaces, hyphens and `=` padding).
pub fn base32_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;
    let mut out = Vec::new();

    for ch in input.chars() {
        if ch.is_ascii_whitespace() || ch == '-' || ch == '=' {
            continue;
        }
        let val: u32 = match ch.to_ascii_uppercase() {
            'A'..='Z' => (ch.to_ascii_uppercase() as u8 - b'A') as u32,
            '2'..='7' => (ch as u8 - b'2' + 26) as u32,
            _ => {
                return Err(format!(
                    "Недопустимый символ Base32 в TOTP-секрете: '{ch}'"
                ))
            }
        };

        buffer = (buffer << 5) | val;
        bits_left += 5;

        if bits_left >= 8 {
            bits_left -= 8;
            out.push(((buffer >> bits_left) & 0xFF) as u8);
        }
    }

    if out.is_empty() {
        return Err("TOTP-секрет слишком короткий или пуст".to_string());
    }
    Ok(out)
}

/// Generates a standard 6-digit RFC 6238 TOTP code (SHA-1, 30s period).
pub fn generate_totp_at(secret_or_uri: &str, unix_seconds: u64) -> Result<TotpCode, String> {
    let period = 30u64;
    let raw_secret = extract_secret(secret_or_uri)?;
    let key = base32_decode(&raw_secret)?;
    let counter = unix_seconds / period;
    let seconds_remaining = period - (unix_seconds % period);

    let mut mac =
        HmacSha1::new_from_slice(&key).map_err(|e| format!("Ошибка инициализации HMAC: {e}"))?;
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = (digest[digest.len() - 1] & 0x0F) as usize;
    let binary = (((digest[offset] & 0x7F) as u32) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);
    let otp = binary % 1_000_000;

    Ok(TotpCode {
        code: format!("{otp:06}"),
        seconds_remaining,
        period,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_test_vector_sha1() {
        // RFC 6238 secret: "12345678901234567890" -> Base32: GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        let res = generate_totp_at(secret, 59).unwrap();
        // Standard 8-digit RFC 6238 vector at t=59 is 94287082 -> last 6 digits: 287082
        assert_eq!(res.code, "287082");
        assert_eq!(res.seconds_remaining, 1);
    }

    #[test]
    fn parses_otpauth_uri() {
        let uri = "otpauth://totp/GitHub:dev@example.com?secret=JBSW-Y3DP%20EHPK3PXP&issuer=GitHub";
        let extracted = extract_secret(uri).unwrap();
        assert_eq!(extracted, "JBSW-Y3DP%20EHPK3PXP");
        let clean = extract_secret("otpauth://totp/Test?secret=GEZDGNBVGY3TQOJQ&issuer=Test").unwrap();
        assert_eq!(clean, "GEZDGNBVGY3TQOJQ");
    }

    #[test]
    fn invalid_base32_fails() {
        assert!(generate_totp_at("INVALID!19", 1000).is_err());
    }
}
