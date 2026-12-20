use rand::{rngs::OsRng, seq::SliceRandom, Rng};
use serde::{Deserialize, Serialize};

const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const LOWERCASE_CLEAR: &str = "abcdefghijkmnopqrstuvwxyz";
const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const UPPERCASE_CLEAR: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const DIGITS_CLEAR: &str = "23456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{}|;:,.<>?/~";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GeneratedPassword {
    pub password: String,
    pub strength_label: String,
    pub strength_score: u8,
}

pub fn generate_password(opts: &GeneratorOptions) -> Result<GeneratedPassword, String> {
    if opts.length < 4 || opts.length > 128 {
        return Err("Длина пароля должна быть от 4 до 128 символов".to_string());
    }

    let mut groups: Vec<Vec<char>> = Vec::new();
    if opts.lowercase {
        let src = if opts.exclude_ambiguous {
            LOWERCASE_CLEAR
        } else {
            LOWERCASE
        };
        groups.push(src.chars().collect());
    }
    if opts.uppercase {
        let src = if opts.exclude_ambiguous {
            UPPERCASE_CLEAR
        } else {
            UPPERCASE
        };
        groups.push(src.chars().collect());
    }
    if opts.digits {
        let src = if opts.exclude_ambiguous {
            DIGITS_CLEAR
        } else {
            DIGITS
        };
        groups.push(src.chars().collect());
    }
    if opts.symbols {
        groups.push(SYMBOLS.chars().collect());
    }

    if groups.is_empty() {
        return Err("Выберите хотя бы один тип символов".to_string());
    }

    let mut pool: Vec<char> = Vec::new();
    for g in &groups {
        pool.extend_from_slice(g);
    }

    let mut rng = OsRng;
    let mut chars: Vec<char> = Vec::with_capacity(opts.length);

    // Guarantee at least one character from each selected group when possible.
    if opts.length >= groups.len() {
        for g in &groups {
            let idx = rng.gen_range(0..g.len());
            chars.push(g[idx]);
        }
    }

    while chars.len() < opts.length {
        let idx = rng.gen_range(0..pool.len());
        chars.push(pool[idx]);
    }

    chars.shuffle(&mut rng);
    let password: String = chars.into_iter().collect();
    let (label, score) = estimate_strength(&password);

    Ok(GeneratedPassword {
        password,
        strength_label: label.to_string(),
        strength_score: score,
    })
}

pub fn estimate_strength(password: &str) -> (&'static str, u8) {
    let len = password.chars().count();
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password.chars().any(|c| !c.is_ascii_alphanumeric());

    let mut pool_size: f64 = 0.0;
    if has_lower {
        pool_size += 26.0;
    }
    if has_upper {
        pool_size += 26.0;
    }
    if has_digit {
        pool_size += 10.0;
    }
    if has_symbol {
        pool_size += 28.0;
    }

    if len == 0 || pool_size == 0.0 {
        return ("Нет", 0);
    }

    let entropy = (len as f64) * pool_size.log2();
    let score = ((entropy / 128.0) * 100.0).round().clamp(5.0, 100.0) as u8;

    let label = if entropy < 40.0 {
        "Слабый"
    } else if entropy < 64.0 {
        "Средний"
    } else if entropy < 90.0 {
        "Надёжный"
    } else {
        "Очень надёжный"
    };

    (label, score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_only_password() {
        let opts = GeneratorOptions {
            length: 12,
            lowercase: false,
            uppercase: false,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
        };
        let res = generate_password(&opts).unwrap();
        assert_eq!(res.password.len(), 12);
        assert!(res.password.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn symbols_only_password() {
        let opts = GeneratorOptions {
            length: 16,
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: true,
            exclude_ambiguous: false,
        };
        let res = generate_password(&opts).unwrap();
        assert_eq!(res.password.len(), 16);
        assert!(res.password.chars().all(|c| SYMBOLS.contains(c)));
    }

    #[test]
    fn all_classes_guaranteed() {
        let opts = GeneratorOptions {
            length: 8,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
        };
        let res = generate_password(&opts).unwrap();
        assert!(res.password.chars().any(|c| c.is_ascii_lowercase()));
        assert!(res.password.chars().any(|c| c.is_ascii_uppercase()));
        assert!(res.password.chars().any(|c| c.is_ascii_digit()));
        assert!(res.password.chars().any(|c| SYMBOLS.contains(c)));
    }

    #[test]
    fn excludes_ambiguous_chars() {
        let opts = GeneratorOptions {
            length: 100,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: true,
        };
        let res = generate_password(&opts).unwrap();
        for ch in ['O', '0', 'l', '1', 'I'] {
            assert!(!res.password.contains(ch), "Found ambiguous char: {ch}");
        }
    }

    #[test]
    fn empty_charset_errors() {
        let opts = GeneratorOptions {
            length: 12,
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
            exclude_ambiguous: false,
        };
        assert!(generate_password(&opts).is_err());
    }
}
