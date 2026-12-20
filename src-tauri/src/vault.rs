use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use zeroize::Zeroize;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn default_hotkey() -> String {
    "Alt+A".to_string()
}

fn default_generator_hotkey() -> String {
    "Alt+G".to_string()
}

fn default_auto_lock() -> u64 {
    25
}

fn default_clipboard_clear() -> u64 {
    30
}

fn default_audit_stale_days() -> u64 {
    180
}

fn default_theme() -> String {
    "teal-dark".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSettings {
    #[serde(default = "default_auto_lock")]
    pub auto_lock_minutes: u64,
    #[serde(default = "default_clipboard_clear")]
    pub clipboard_clear_seconds: u64,
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    #[serde(default = "default_generator_hotkey")]
    pub generator_hotkey: String,
    #[serde(default)]
    pub start_minimized: bool,
    #[serde(default = "default_audit_stale_days")]
    pub audit_stale_days: u64,
    #[serde(default = "default_theme")]
    pub theme: String,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: default_auto_lock(),
            clipboard_clear_seconds: default_clipboard_clear(),
            hotkey: default_hotkey(),
            generator_hotkey: default_generator_hotkey(),
            start_minimized: false,
            audit_stale_days: default_audit_stale_days(),
            theme: default_theme(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntry {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub totp_secret: String,
    #[serde(default)]
    pub favorite: bool,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub password_updated_at: u64,
}

impl Zeroize for VaultEntry {
    fn zeroize(&mut self) {
        self.password.zeroize();
        self.notes.zeroize();
        self.totp_secret.zeroize();
    }
}

/// Safe entry view sent to list screens without exposing plaintext passwords or TOTP secrets.
#[derive(Debug, Clone, Serialize)]
pub struct EntrySummary {
    pub id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub tags: Vec<String>,
    pub has_totp: bool,
    pub favorite: bool,
    pub updated_at: u64,
}

impl From<&VaultEntry> for EntrySummary {
    fn from(e: &VaultEntry) -> Self {
        Self {
            id: e.id.clone(),
            title: e.title.clone(),
            username: e.username.clone(),
            url: e.url.clone(),
            tags: e.tags.clone(),
            has_totp: !e.totp_secret.trim().is_empty(),
            favorite: e.favorite,
            updated_at: e.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultData {
    #[serde(default)]
    pub entries: Vec<VaultEntry>,
    #[serde(default)]
    pub settings: VaultSettings,
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            settings: VaultSettings::default(),
        }
    }
}

impl Zeroize for VaultData {
    fn zeroize(&mut self) {
        for entry in &mut self.entries {
            entry.zeroize();
        }
        self.entries.clear();
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveEntryInput {
    pub id: Option<String>,
    pub title: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub totp_secret: String,
    #[serde(default)]
    pub favorite: bool,
}

/// Trims tags and removes empty or duplicate entries (case-insensitive).
pub fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let trimmed = raw.trim().trim_start_matches('#').trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn collect_all_tags(entries: &[VaultEntry]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut tags = Vec::new();
    for entry in entries {
        for tag in &entry.tags {
            let key = tag.to_lowercase();
            if seen.insert(key) {
                tags.push(tag.clone());
            }
        }
    }
    tags.sort_by_key(|t| t.to_lowercase());
    tags
}

/// Filters entries by optional active tag, favorites toggle, and free-text query.
/// Favorites are always sorted to the top. Supports `#tag` tokens inside the search query.
pub fn filter_entries(
    entries: &[VaultEntry],
    query: &str,
    tag_filter: Option<&str>,
    favorites_only: bool,
) -> Vec<EntrySummary> {
    let q = query.trim().to_lowercase();
    let active_tag = tag_filter
        .map(|t| t.trim().trim_start_matches('#').to_lowercase())
        .filter(|t| !t.is_empty());

    let tokens: Vec<&str> = q.split_whitespace().collect();

    let mut matched: Vec<&VaultEntry> = entries
        .iter()
        .filter(|entry| {
            if favorites_only && !entry.favorite {
                return false;
            }
            if let Some(ref tag) = active_tag {
                if !entry.tags.iter().any(|t| t.to_lowercase() == *tag) {
                    return false;
                }
            }

            if tokens.is_empty() {
                return true;
            }

            tokens.iter().all(|tok| {
                if let Some(tag_tok) = tok.strip_prefix('#') {
                    if tag_tok.is_empty() {
                        return true;
                    }
                    entry
                        .tags
                        .iter()
                        .any(|t| t.to_lowercase().contains(tag_tok))
                } else {
                    entry.title.to_lowercase().contains(tok)
                        || entry.username.to_lowercase().contains(tok)
                        || entry.url.to_lowercase().contains(tok)
                        || entry.notes.to_lowercase().contains(tok)
                        || entry.tags.iter().any(|t| t.to_lowercase().contains(tok))
                }
            })
        })
        .collect();

    matched.sort_by(|a, b| {
        b.favorite
            .cmp(&a.favorite)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    matched.into_iter().map(EntrySummary::from).collect()
}

pub fn upsert_entry(data: &mut VaultData, input: SaveEntryInput) -> Result<VaultEntry, String> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err("Укажите название записи".to_string());
    }
    if input.password.is_empty() {
        return Err("Пароль не может быть пустым".to_string());
    }

    let now = now_unix();
    let tags = normalize_tags(input.tags);
    let totp_secret = input.totp_secret.trim().to_string();

    if let Some(id) = input.id.filter(|s| !s.trim().is_empty()) {
        let entry = data
            .entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| "Запись не найдена".to_string())?;
        let pw_changed = entry.password != input.password;
        entry.title = title;
        entry.username = input.username.trim().to_string();
        entry.password = input.password;
        entry.url = input.url.trim().to_string();
        entry.notes = input.notes.trim().to_string();
        entry.tags = tags;
        entry.totp_secret = totp_secret;
        entry.favorite = input.favorite;
        entry.updated_at = now;
        if pw_changed || entry.password_updated_at == 0 {
            entry.password_updated_at = now;
        }
        Ok(entry.clone())
    } else {
        let entry = VaultEntry {
            id: Uuid::new_v4().to_string(),
            title,
            username: input.username.trim().to_string(),
            password: input.password,
            url: input.url.trim().to_string(),
            notes: input.notes.trim().to_string(),
            tags,
            totp_secret,
            favorite: input.favorite,
            created_at: now,
            updated_at: now,
            password_updated_at: now,
        };
        data.entries.push(entry.clone());
        Ok(entry)
    }
}

pub fn toggle_favorite(data: &mut VaultData, id: &str) -> Result<bool, String> {
    let entry = data
        .entries
        .iter_mut()
        .find(|e| e.id == id)
        .ok_or_else(|| "Запись не найдена".to_string())?;
    entry.favorite = !entry.favorite;
    entry.updated_at = now_unix();
    Ok(entry.favorite)
}

pub fn delete_entry(data: &mut VaultData, id: &str) -> Result<(), String> {
    let pos = data
        .entries
        .iter()
        .position(|e| e.id == id)
        .ok_or_else(|| "Запись не найдена".to_string())?;
    let mut removed = data.entries.remove(pos);
    removed.zeroize();
    Ok(())
}

/// Returns platform-standard application data directory path:
/// - Windows: %APPDATA%\VaultKey\vault.vlt
/// - Linux:   ~/.local/share/VaultKey/vault.vlt
pub fn default_vault_path() -> Result<PathBuf, String> {
    let base = dirs::data_dir()
        .ok_or_else(|| "Не удалось определить системную папку данных пользователя".to_string())?;
    Ok(base.join("VaultKey").join("vault.vlt"))
}

/// Atomically writes bytes to the vault file via a temporary sibling file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку хранилища: {e}"))?;
    }
    let tmp_path = path.with_extension("vlt.tmp");
    {
        let mut f = File::create(&tmp_path)
            .map_err(|e| format!("Не удалось создать временный файл: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("Ошибка записи временного файла: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("Ошибка синхронизации файла: {e}"))?;
    }
    fs::rename(&tmp_path, path)
        .map_err(|e| format!("Не удалось сохранить файл хранилища: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_tags_deduplicates_case_insensitive() {
        let tags = normalize_tags(vec![
            " Work ".into(),
            "#work".into(),
            "".into(),
            "Finance".into(),
        ]);
        assert_eq!(tags, vec!["Work", "Finance"]);
    }

    #[test]
    fn favorites_sorted_first() {
        let mut data = VaultData::default();
        upsert_entry(
            &mut data,
            SaveEntryInput {
                id: None,
                title: "Regular".into(),
                username: "u1".into(),
                password: "secret".into(),
                url: "".into(),
                notes: "".into(),
                tags: vec![],
                totp_secret: "".into(),
                favorite: false,
            },
        )
        .unwrap();
        upsert_entry(
            &mut data,
            SaveEntryInput {
                id: None,
                title: "Pinned".into(),
                username: "u2".into(),
                password: "secret".into(),
                url: "".into(),
                notes: "".into(),
                tags: vec![],
                totp_secret: "GEZDGNBVGY3TQOJQ".into(),
                favorite: true,
            },
        )
        .unwrap();

        let all = filter_entries(&data.entries, "", None, false);
        assert_eq!(all[0].title, "Pinned");
        assert!(all[0].has_totp);

        let favs = filter_entries(&data.entries, "", None, true);
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].title, "Pinned");
    }

    #[test]
    fn search_by_tag_and_query() {
        let mut data = VaultData::default();
        upsert_entry(
            &mut data,
            SaveEntryInput {
                id: None,
                title: "GitHub".into(),
                username: "dev@example.com".into(),
                password: "secret".into(),
                url: "https://github.com".into(),
                notes: "".into(),
                tags: vec!["dev".into(), "work".into()],
                totp_secret: "".into(),
                favorite: false,
            },
        )
        .unwrap();
        upsert_entry(
            &mut data,
            SaveEntryInput {
                id: None,
                title: "Банк".into(),
                username: "user".into(),
                password: "secret".into(),
                url: "".into(),
                notes: "".into(),
                tags: vec!["finance".into()],
                totp_secret: "".into(),
                favorite: false,
            },
        )
        .unwrap();

        let by_hash = filter_entries(&data.entries, "#dev", None, false);
        assert_eq!(by_hash.len(), 1);
        assert_eq!(by_hash[0].title, "GitHub");

        let by_filter = filter_entries(&data.entries, "", Some("finance"), false);
        assert_eq!(by_filter.len(), 1);
        assert_eq!(by_filter[0].title, "Банк");

        let by_text = filter_entries(&data.entries, "example.com", None, false);
        assert_eq!(by_text.len(), 1);
    }

    #[test]
    fn upsert_and_delete_entry() {
        let mut data = VaultData::default();
        let created = upsert_entry(
            &mut data,
            SaveEntryInput {
                id: None,
                title: "Mail".into(),
                username: "a@b.c".into(),
                password: "old".into(),
                url: "".into(),
                notes: "".into(),
                tags: vec!["personal".into()],
                totp_secret: "".into(),
                favorite: false,
            },
        )
        .unwrap();
        assert_eq!(data.entries.len(), 1);

        let updated = upsert_entry(
            &mut data,
            SaveEntryInput {
                id: Some(created.id.clone()),
                title: "Mail Pro".into(),
                username: "a@b.c".into(),
                password: "new".into(),
                url: "".into(),
                notes: "".into(),
                tags: vec!["work".into()],
                totp_secret: "".into(),
                favorite: true,
            },
        )
        .unwrap();
        assert_eq!(updated.id, created.id);
        assert_eq!(data.entries[0].title, "Mail Pro");
        assert!(data.entries[0].favorite);

        delete_entry(&mut data, &created.id).unwrap();
        assert!(data.entries.is_empty());
    }
}
