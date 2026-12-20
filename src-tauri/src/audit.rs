use crate::generator::estimate_strength;
use crate::vault::VaultEntry;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct AuditIssue {
    pub id: String,
    pub title: String,
    pub username: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SecurityAuditReport {
    pub total_entries: usize,
    pub score: u8,
    pub weak: Vec<AuditIssue>,
    pub reused: Vec<AuditIssue>,
    pub old: Vec<AuditIssue>,
    pub without_2fa_count: usize,
}

/// Runs a purely local security audit across vault entries:
/// - Weak passwords (entropy score < 50)
/// - Reused / duplicate passwords across multiple entries
/// - Old passwords not changed for >= `stale_days`
/// - Count of entries without a configured 2FA/TOTP secret
pub fn run_audit(entries: &[VaultEntry], now_unix: u64, stale_days: u64) -> SecurityAuditReport {
    let mut weak = Vec::new();
    let mut reused = Vec::new();
    let mut old = Vec::new();
    let mut without_2fa_count = 0usize;

    let mut pw_counts: HashMap<&str, usize> = HashMap::new();
    for entry in entries {
        *pw_counts.entry(entry.password.as_str()).or_insert(0) += 1;
    }

    let stale_secs = stale_days.saturating_mul(86_400);

    for entry in entries {
        let (label, score) = estimate_strength(&entry.password);
        if score < 50 {
            weak.push(AuditIssue {
                id: entry.id.clone(),
                title: entry.title.clone(),
                username: entry.username.clone(),
                reason: format!("Стойкость: {label} ({score}%)"),
            });
        }

        if let Some(&count) = pw_counts.get(entry.password.as_str()) {
            if count > 1 {
                reused.push(AuditIssue {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    username: entry.username.clone(),
                    reason: format!("Используется в {count} записях"),
                });
            }
        }

        if stale_days > 0 && entry.password_updated_at > 0 {
            let age_secs = now_unix.saturating_sub(entry.password_updated_at);
            if age_secs >= stale_secs {
                let age_days = age_secs / 86_400;
                old.push(AuditIssue {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    username: entry.username.clone(),
                    reason: format!("Не менялся {age_days} дн."),
                });
            }
        }

        if entry.totp_secret.trim().is_empty() {
            without_2fa_count += 1;
        }
    }

    let total = entries.len();
    let score = if total == 0 {
        100
    } else {
        let penalty = (weak.len() * 25 + reused.len() * 20 + old.len() * 10) as f64 / total as f64;
        (100.0 - penalty).round().clamp(0.0, 100.0) as u8
    };

    SecurityAuditReport {
        total_entries: total,
        score,
        weak,
        reused,
        old,
        without_2fa_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: &str, title: &str, pw: &str, pw_updated: u64, totp: &str) -> VaultEntry {
        VaultEntry {
            id: id.into(),
            title: title.into(),
            username: "u".into(),
            password: pw.into(),
            url: "".into(),
            notes: "".into(),
            tags: vec![],
            totp_secret: totp.into(),
            favorite: false,
            created_at: pw_updated,
            updated_at: pw_updated,
            password_updated_at: pw_updated,
        }
    }

    #[test]
    fn detects_weak_reused_and_old() {
        let now = 200 * 86_400;
        let entries = vec![
            mk("1", "Site A", "123456", 0 + 100, ""),
            mk("2", "Site B", "123456", now, "GEZDGNBVGY3TQOJQ"),
            mk("3", "Site C", "A9!kL2#mP8$qR4%vX7&z", now, "GEZDGNBVGY3TQOJQ"),
        ];

        let report = run_audit(&entries, now, 180);
        assert_eq!(report.weak.len(), 2);
        assert_eq!(report.reused.len(), 2);
        assert_eq!(report.old.len(), 1);
        assert_eq!(report.without_2fa_count, 1);
        assert!(report.score < 100);
    }
}
