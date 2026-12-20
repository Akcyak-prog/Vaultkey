mod audit;
mod autostart;
mod clipboard;
mod crypto;
mod csv_io;
mod generator;
mod totp;
mod vault;

use audit::SecurityAuditReport;
use crypto::{KEY_LEN, SALT_LEN};
use generator::{GeneratedPassword, GeneratorOptions};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use totp::TotpCode;
use vault::{
    collect_all_tags, default_vault_path, delete_entry as vault_delete_entry, filter_entries,
    now_unix, toggle_favorite as vault_toggle_favorite, upsert_entry as vault_upsert_entry,
    write_atomic, EntrySummary, SaveEntryInput, VaultData, VaultEntry, VaultSettings,
};
use zeroize::Zeroize;

struct SessionState {
    vault_path: PathBuf,
    key: Option<[u8; KEY_LEN]>,
    salt: Option<[u8; SALT_LEN]>,
    data: Option<VaultData>,
    last_activity: Instant,
    settings: VaultSettings,
    active_hotkey: String,
    active_generator_hotkey: String,
}

impl SessionState {
    fn new(vault_path: PathBuf) -> Self {
        let defaults = VaultSettings::default();
        let active_hotkey = defaults.hotkey.clone();
        let active_generator_hotkey = defaults.generator_hotkey.clone();
        Self {
            vault_path,
            key: None,
            salt: None,
            data: None,
            last_activity: Instant::now(),
            settings: defaults,
            active_hotkey,
            active_generator_hotkey,
        }
    }

    fn is_unlocked(&self) -> bool {
        self.key.is_some() && self.data.is_some()
    }

    fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    fn lock(&mut self) {
        if let Some(ref mut k) = self.key {
            k.zeroize();
        }
        self.key = None;
        self.salt = None;
        if let Some(ref mut d) = self.data {
            d.zeroize();
        }
        self.data = None;
    }

    fn persist(&self) -> Result<(), String> {
        let key = self
            .key
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let salt = self
            .salt
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let data = self
            .data
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let mut json = serde_json::to_vec(data)
            .map_err(|e| format!("Ошибка сериализации хранилища: {e}"))?;
        let encrypted = crypto::encrypt_with_key(&json, key, salt);
        json.zeroize();
        let blob = encrypted?;
        write_atomic(&self.vault_path, &blob)
    }
}

#[derive(Clone)]
struct AppState {
    session: Arc<Mutex<SessionState>>,
}

#[derive(Debug, Clone, Serialize)]
struct AppStatus {
    exists: bool,
    unlocked: bool,
    auto_lock_minutes: u64,
    clipboard_clear_seconds: u64,
    hotkey: String,
    generator_hotkey: String,
    start_minimized: bool,
    audit_stale_days: u64,
    autostart_enabled: bool,
    theme: String,
    vault_path: String,
}

#[derive(Debug, Clone, Serialize)]
struct ListEntriesResponse {
    entries: Vec<EntrySummary>,
    tags: Vec<String>,
    total_count: usize,
    favorites_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct UpdateSettingsInput {
    auto_lock_minutes: u64,
    clipboard_clear_seconds: u64,
    hotkey: String,
    generator_hotkey: String,
    autostart_enabled: bool,
    start_minimized: bool,
    audit_stale_days: u64,
    theme: String,
}

fn build_status(session: &SessionState) -> AppStatus {
    AppStatus {
        exists: session.vault_path.exists(),
        unlocked: session.is_unlocked(),
        auto_lock_minutes: session.settings.auto_lock_minutes,
        clipboard_clear_seconds: session.settings.clipboard_clear_seconds,
        hotkey: session.settings.hotkey.clone(),
        generator_hotkey: session.settings.generator_hotkey.clone(),
        start_minimized: session.settings.start_minimized,
        audit_stale_days: session.settings.audit_stale_days,
        autostart_enabled: autostart::is_autostart_enabled(),
        theme: session.settings.theme.clone(),
        vault_path: session.vault_path.to_string_lossy().to_string(),
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_popup_window(app: &AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        let is_visible = popup.is_visible().unwrap_or(false);
        if is_visible {
            let _ = popup.hide();
        } else {
            if let Some(gen_win) = app.get_webview_window("generator") {
                let _ = gen_win.hide();
            }
            let _ = popup.center();
            let _ = popup.show();
            let _ = popup.set_focus();
            let _ = app.emit("popup-opened", ());
        }
    }
}

fn toggle_generator_window(app: &AppHandle) {
    if let Some(gen_win) = app.get_webview_window("generator") {
        let is_visible = gen_win.is_visible().unwrap_or(false);
        if is_visible {
            let _ = gen_win.hide();
        } else {
            if let Some(popup) = app.get_webview_window("popup") {
                let _ = popup.hide();
            }
            let _ = gen_win.center();
            let _ = gen_win.show();
            let _ = gen_win.set_focus();
            let _ = app.emit("generator-opened", ());
        }
    }
}

fn lock_and_emit(app: &AppHandle, state: &AppState) {
    if let Ok(mut session) = state.session.lock() {
        session.lock();
    }
    let _ = app.emit("vault-locked", ());
}

fn parse_shortcut(spec: &str) -> Result<Shortcut, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("Комбинация клавиш не может быть пустой".to_string());
    }
    Shortcut::from_str(trimmed)
        .map_err(|_| format!("Неверный формат комбинации клавиш: «{trimmed}». Пример: Alt+A, Ctrl+Shift+Space, Ctrl+Alt+K"))
}

fn register_hotkey(app: &AppHandle, old_spec: Option<&str>, new_spec: &str) -> Result<(), String> {
    let new_sc = parse_shortcut(new_spec)?;
    let gs = app.global_shortcut();

    if let Some(old) = old_spec {
        if let Ok(old_sc) = parse_shortcut(old) {
            if old_sc == new_sc {
                return Ok(());
            }
            let _ = gs.unregister(old_sc);
        }
    }

    if let Err(err) = gs.register(new_sc) {
        // Restore old hotkey on failure
        if let Some(old) = old_spec {
            if let Ok(old_sc) = parse_shortcut(old) {
                let _ = gs.register(old_sc);
            }
        }
        return Err(format!("Не удалось зарегистрировать хоткей «{new_spec}»: {err}"));
    }
    Ok(())
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    let session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    Ok(build_status(&session))
}

#[tauri::command]
fn create_vault(
    master_password: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<AppStatus, String> {
    if master_password.chars().count() < 8 {
        return Err("Мастер-пароль должен содержать минимум 8 символов".to_string());
    }

    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;

    if session.vault_path.exists() {
        return Err("Хранилище уже существует. Введите мастер-пароль для входа.".to_string());
    }

    let data = VaultData::default();
    let mut json =
        serde_json::to_vec(&data).map_err(|e| format!("Ошибка сериализации хранилища: {e}"))?;
    let encrypted = crypto::encrypt_new(&json, &master_password);
    json.zeroize();
    let (key, salt, blob) = encrypted?;

    write_atomic(&session.vault_path, &blob)?;

    session.settings = data.settings.clone();
    session.key = Some(key);
    session.salt = Some(salt);
    session.data = Some(data);
    session.touch();

    let status = build_status(&session);
    drop(session);
    let _ = app.emit("vault-unlocked", ());
    Ok(status)
}

#[tauri::command]
fn unlock_vault(
    master_password: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<AppStatus, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;

    if !session.vault_path.exists() {
        return Err("Файл хранилища не найден. Создайте новое хранилище.".to_string());
    }

    let raw = fs::read(&session.vault_path)
        .map_err(|e| format!("Не удалось прочитать файл хранилища: {e}"))?;

    let (mut key, salt, mut plaintext) = crypto::decrypt_bytes(&raw, &master_password)?;
    let parsed: VaultData = serde_json::from_slice(&plaintext).map_err(|_| {
        key.zeroize();
        plaintext.zeroize();
        "Повреждённая структура данных внутри хранилища".to_string()
    })?;
    plaintext.zeroize();

    let desired_hotkey = parsed.settings.hotkey.clone();
    let old_hotkey = session.active_hotkey.clone();
    let desired_gen_hotkey = parsed.settings.generator_hotkey.clone();
    let old_gen_hotkey = session.active_generator_hotkey.clone();

    session.settings = parsed.settings.clone();
    session.settings.auto_lock_minutes = session.settings.auto_lock_minutes.clamp(1, 120);
    session.settings.clipboard_clear_seconds =
        session.settings.clipboard_clear_seconds.clamp(0, 300);
    session.settings.audit_stale_days = session.settings.audit_stale_days.clamp(0, 3650);
    session.key = Some(key);
    session.salt = Some(salt);
    session.data = Some(parsed);
    session.touch();

    if desired_hotkey != old_hotkey {
        if register_hotkey(&app, Some(&old_hotkey), &desired_hotkey).is_ok() {
            session.active_hotkey = desired_hotkey;
        }
    }
    if desired_gen_hotkey != old_gen_hotkey && desired_gen_hotkey != session.active_hotkey {
        if register_hotkey(&app, Some(&old_gen_hotkey), &desired_gen_hotkey).is_ok() {
            session.active_generator_hotkey = desired_gen_hotkey;
        }
    }

    let status = build_status(&session);
    drop(session);
    let _ = app.emit("vault-unlocked", ());
    Ok(status)
}

#[tauri::command]
fn lock_vault(state: State<'_, AppState>, app: AppHandle) -> Result<AppStatus, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    session.lock();
    let status = build_status(&session);
    drop(session);
    let _ = app.emit("vault-locked", ());
    Ok(status)
}

#[tauri::command]
fn change_master_password(
    current_password: String,
    new_password: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if new_password.chars().count() < 8 {
        return Err("Новый мастер-пароль должен содержать минимум 8 символов".to_string());
    }

    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;

    let salt = session
        .salt
        .ok_or_else(|| "Хранилище заблокировано".to_string())?;
    let current_key = session
        .key
        .ok_or_else(|| "Хранилище заблокировано".to_string())?;

    // Verify current master password against the active derived key.
    let mut check_key = crypto::derive_key(&current_password, &salt)?;
    let matches = check_key == current_key;
    check_key.zeroize();
    if !matches {
        return Err("Текущий мастер-пароль указан неверно".to_string());
    }

    let data = session
        .data
        .as_ref()
        .ok_or_else(|| "Хранилище заблокировано".to_string())?;
    let mut json =
        serde_json::to_vec(data).map_err(|e| format!("Ошибка сериализации хранилища: {e}"))?;
    let encrypted = crypto::encrypt_new(&json, &new_password);
    json.zeroize();
    let (new_key, new_salt, blob) = encrypted?;

    write_atomic(&session.vault_path, &blob)?;

    if let Some(ref mut old_k) = session.key {
        old_k.zeroize();
    }
    session.key = Some(new_key);
    session.salt = Some(new_salt);
    session.touch();
    Ok(())
}

#[tauri::command]
fn touch_activity(state: State<'_, AppState>) -> Result<(), String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    if session.is_unlocked() {
        session.touch();
    }
    Ok(())
}

#[tauri::command]
fn list_entries(
    query: Option<String>,
    tag: Option<String>,
    favorites_only: Option<bool>,
    state: State<'_, AppState>,
) -> Result<ListEntriesResponse, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    let data = session
        .data
        .as_ref()
        .ok_or_else(|| "Хранилище заблокировано".to_string())?;

    let q = query.unwrap_or_default();
    let fav_only = favorites_only.unwrap_or(false);
    let entries = filter_entries(&data.entries, &q, tag.as_deref(), fav_only);
    let tags = collect_all_tags(&data.entries);
    let total_count = data.entries.len();
    let favorites_count = data.entries.iter().filter(|e| e.favorite).count();
    session.touch();

    Ok(ListEntriesResponse {
        entries,
        tags,
        total_count,
        favorites_count,
    })
}

#[tauri::command]
fn get_entry(id: String, state: State<'_, AppState>) -> Result<VaultEntry, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    let data = session
        .data
        .as_ref()
        .ok_or_else(|| "Хранилище заблокировано".to_string())?;
    let entry = data
        .entries
        .iter()
        .find(|e| e.id == id)
        .cloned()
        .ok_or_else(|| "Запись не найдена".to_string())?;
    session.touch();
    Ok(entry)
}

#[tauri::command]
fn save_entry(
    input: SaveEntryInput,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<EntrySummary, String> {
    if !input.totp_secret.trim().is_empty() {
        // Validate TOTP secret upfront so invalid keys are caught immediately.
        totp::generate_totp_at(&input.totp_secret, now_unix())?;
    }

    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    let saved = {
        let data = session
            .data
            .as_mut()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        vault_upsert_entry(data, input)?
    };
    session.persist()?;
    session.touch();
    let summary = EntrySummary::from(&saved);
    drop(session);
    let _ = app.emit("vault-updated", ());
    Ok(summary)
}

#[tauri::command]
fn toggle_favorite(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<bool, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    let new_val = {
        let data = session
            .data
            .as_mut()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        vault_toggle_favorite(data, &id)?
    };
    session.persist()?;
    session.touch();
    drop(session);
    let _ = app.emit("vault-updated", ());
    Ok(new_val)
}

#[tauri::command]
fn delete_entry(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    {
        let data = session
            .data
            .as_mut()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        vault_delete_entry(data, &id)?;
    }
    session.persist()?;
    session.touch();
    drop(session);
    let _ = app.emit("vault-updated", ());
    Ok(())
}

#[tauri::command]
fn get_entry_totp(id: String, state: State<'_, AppState>) -> Result<TotpCode, String> {
    let secret = {
        let mut session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        let data = session
            .data
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let s = data
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.totp_secret.clone())
            .ok_or_else(|| "Запись не найдена".to_string())?;
        session.touch();
        s
    };
    totp::generate_totp_at(&secret, now_unix())
}

#[tauri::command]
fn copy_entry_totp(id: String, state: State<'_, AppState>) -> Result<TotpCode, String> {
    let (secret, clear_after) = {
        let mut session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        let clear_after = session.settings.clipboard_clear_seconds.min(30);
        let data = session
            .data
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let s = data
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.totp_secret.clone())
            .ok_or_else(|| "Запись не найдена".to_string())?;
        session.touch();
        (s, clear_after)
    };
    let generated = totp::generate_totp_at(&secret, now_unix())?;
    clipboard::copy_text(generated.code.clone(), clear_after)?;
    Ok(generated)
}

#[tauri::command]
fn copy_entry_password(id: String, state: State<'_, AppState>) -> Result<u64, String> {
    let (password, clear_after) = {
        let mut session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        let clear_after = session.settings.clipboard_clear_seconds;
        let data = session
            .data
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let pw = data
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.password.clone())
            .ok_or_else(|| "Запись не найдена".to_string())?;
        session.touch();
        (pw, clear_after)
    };
    clipboard::copy_text(password, clear_after)?;
    Ok(clear_after)
}

#[tauri::command]
fn copy_entry_username(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let username = {
        let mut session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        let data = session
            .data
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let u = data
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.username.clone())
            .ok_or_else(|| "Запись не найдена".to_string())?;
        session.touch();
        u
    };
    clipboard::copy_text(username, 0)
}

#[tauri::command]
fn generate_password(options: GeneratorOptions) -> Result<GeneratedPassword, String> {
    generator::generate_password(&options)
}

#[tauri::command]
fn run_security_audit(state: State<'_, AppState>) -> Result<SecurityAuditReport, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    let stale_days = session.settings.audit_stale_days;
    let data = session
        .data
        .as_ref()
        .ok_or_else(|| "Хранилище заблокировано".to_string())?;
    let report = audit::run_audit(&data.entries, now_unix(), stale_days);
    session.touch();
    Ok(report)
}

#[tauri::command]
fn update_settings(
    input: UpdateSettingsInput,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<AppStatus, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;

    if !session.is_unlocked() {
        return Err("Хранилище заблокировано".to_string());
    }

    let new_hotkey = input.hotkey.trim().to_string();
    let new_gen_hotkey = input.generator_hotkey.trim().to_string();
    if new_hotkey.eq_ignore_ascii_case(&new_gen_hotkey) {
        return Err("Комбинации для быстрого поиска и генератора паролей должны различаться".to_string());
    }

    let old_hotkey = session.active_hotkey.clone();
    let old_gen_hotkey = session.active_generator_hotkey.clone();
    register_hotkey(&app, Some(&old_hotkey), &new_hotkey)?;
    if let Err(err) = register_hotkey(&app, Some(&old_gen_hotkey), &new_gen_hotkey) {
        let _ = register_hotkey(&app, Some(&new_hotkey), &old_hotkey);
        return Err(err);
    }

    autostart::set_autostart(input.autostart_enabled, input.start_minimized)?;

    let updated = VaultSettings {
        auto_lock_minutes: input.auto_lock_minutes.clamp(1, 120),
        clipboard_clear_seconds: input.clipboard_clear_seconds.clamp(0, 300),
        hotkey: new_hotkey.clone(),
        generator_hotkey: new_gen_hotkey.clone(),
        start_minimized: input.start_minimized,
        audit_stale_days: input.audit_stale_days.clamp(0, 3650),
        theme: if input.theme.trim().is_empty() {
            "teal-dark".to_string()
        } else {
            input.theme.trim().to_string()
        },
    };

    if let Some(ref mut data) = session.data {
        data.settings = updated.clone();
    }
    session.settings = updated;
    session.active_hotkey = new_hotkey;
    session.active_generator_hotkey = new_gen_hotkey;
    session.persist()?;
    session.touch();

    let status = build_status(&session);
    drop(session);
    let _ = app.emit("settings-updated", status.clone());
    Ok(status)
}

#[tauri::command]
fn open_vault_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = {
        let session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        session
            .vault_path
            .parent()
            .map(|p| p.to_path_buf())
            .ok_or_else(|| "Не удалось определить папку хранилища".to_string())?
    };
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    open_dir_in_os(&dir)
}

fn open_dir_in_os(dir: &PathBuf) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Не удалось открыть проводник: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Не удалось открыть Finder: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn export_vault_backup(state: State<'_, AppState>) -> Result<String, String> {
    let (src, dest) = {
        let session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        if !session.vault_path.exists() {
            return Err("Файл хранилища ещё не создан".to_string());
        }
        let parent = session
            .vault_path
            .parent()
            .ok_or_else(|| "Не удалось определить папку хранилища".to_string())?;
        let name = format!("vaultkey-backup-{}.vlt", now_unix());
        (session.vault_path.clone(), parent.join(name))
    };
    fs::copy(&src, &dest).map_err(|e| format!("Не удалось создать резервную копию: {e}"))?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
fn export_csv(state: State<'_, AppState>) -> Result<String, String> {
    let (csv_text, out_path) = {
        let mut session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        let parent = session
            .vault_path
            .parent()
            .ok_or_else(|| "Не удалось определить папку хранилища".to_string())?
            .to_path_buf();
        let data = session
            .data
            .as_ref()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        let csv = csv_io::export_entries_to_csv(&data.entries);
        session.touch();
        (csv, parent.join(format!("vaultkey-export-{}.csv", now_unix())))
    };

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Ошибка создания папки: {e}"))?;
    }
    fs::write(&out_path, csv_text.as_bytes())
        .map_err(|e| format!("Не удалось сохранить CSV: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
}

#[tauri::command]
fn import_csv(
    csv_text: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<usize, String> {
    let imported = csv_io::import_entries_from_csv(&csv_text)?;
    let count = imported.len();

    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    {
        let data = session
            .data
            .as_mut()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        data.entries.extend(imported);
    }
    session.persist()?;
    session.touch();
    drop(session);
    let _ = app.emit("vault-updated", ());
    Ok(count)
}

#[tauri::command]
fn import_vault_backup(
    bytes: Vec<u8>,
    backup_password: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<usize, String> {
    let (mut b_key, _b_salt, mut plaintext) = crypto::decrypt_bytes(&bytes, &backup_password)?;
    b_key.zeroize();
    let parsed: VaultData = serde_json::from_slice(&plaintext).map_err(|_| {
        plaintext.zeroize();
        "Повреждённая структура данных внутри резервной копии".to_string()
    })?;
    plaintext.zeroize();

    let added = parsed.entries.len();
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    {
        let data = session
            .data
            .as_mut()
            .ok_or_else(|| "Хранилище заблокировано".to_string())?;
        for mut entry in parsed.entries {
            if data.entries.iter().any(|e| e.id == entry.id) {
                entry.id = uuid::Uuid::new_v4().to_string();
            }
            data.entries.push(entry);
        }
    }
    session.persist()?;
    session.touch();
    drop(session);
    let _ = app.emit("vault-updated", ());
    Ok(added)
}

#[tauri::command]
fn copy_raw_text(text: String, clear_after_seconds: Option<u64>) -> Result<(), String> {
    clipboard::copy_text(text, clear_after_seconds.unwrap_or(30))
}

#[tauri::command]
fn hide_popup(app: AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.hide();
    }
}

#[tauri::command]
fn hide_generator(app: AppHandle) {
    if let Some(gen_win) = app.get_webview_window("generator") {
        let _ = gen_win.hide();
    }
}

#[tauri::command]
fn show_main_and_focus(app: AppHandle) {
    show_main_window(&app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let start_minimized_arg = std::env::args().any(|a| a == "--minimized");
    let vault_path = default_vault_path().expect("failed to resolve app data directory");
    let app_state = AppState {
        session: Arc::new(Mutex::new(SessionState::new(vault_path))),
    };
    let state_for_timer = app_state.clone();
    let state_for_tray = app_state.clone();
    let state_for_hotkey = app_state.clone();

    tauri::Builder::default()
        .manage(app_state)
        .on_window_event(|window, event| {
            // Keep app running in system tray when closing main or popup window.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(move |app| {
            if start_minimized_arg {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.hide();
                }
            }

            // System tray menu
            let open_item =
                MenuItem::with_id(app, "open", "Открыть хранилище", true, None::<&str>)?;
            let popup_item =
                MenuItem::with_id(app, "popup", "Быстрый поиск", true, None::<&str>)?;
            let gen_item =
                MenuItem::with_id(app, "generator", "Генератор паролей", true, None::<&str>)?;
            let lock_item = MenuItem::with_id(app, "lock", "Заблокировать", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&open_item, &popup_item, &gen_item, &lock_item, &quit_item],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("VaultKey")
                .on_menu_event({
                    let tray_state = state_for_tray.clone();
                    move |app, event| match event.id.as_ref() {
                        "open" => show_main_window(app),
                        "popup" => toggle_popup_window(app),
                        "generator" => toggle_generator_window(app),
                        "lock" => lock_and_emit(app, &tray_state),
                        "quit" => {
                            if let Ok(mut s) = tray_state.session.lock() {
                                s.lock();
                            }
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            // Global hotkey plugin supporting dynamic re-registration
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(move |app, shortcut, event| {
                        if event.state() != ShortcutState::Pressed {
                            return;
                        }
                        let action = state_for_hotkey.session.lock().ok().and_then(|s| {
                            if parse_shortcut(&s.active_hotkey)
                                .ok()
                                .map(|sc| sc == *shortcut)
                                .unwrap_or(false)
                            {
                                Some("popup")
                            } else if parse_shortcut(&s.active_generator_hotkey)
                                .ok()
                                .map(|sc| sc == *shortcut)
                                .unwrap_or(false)
                            {
                                Some("generator")
                            } else {
                                None
                            }
                        });
                        match action {
                            Some("popup") => toggle_popup_window(app),
                            Some("generator") => toggle_generator_window(app),
                            _ => {}
                        }
                    })
                    .build(),
            )?;

            if let Err(err) = register_hotkey(app.handle(), None, "Alt+A") {
                eprintln!("{err}");
            }
            if let Err(err) = register_hotkey(app.handle(), None, "Alt+G") {
                eprintln!("{err}");
            }

            // Background auto-lock watcher
            let app_handle = app.handle().clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(15));
                let should_lock = {
                    if let Ok(mut session) = state_for_timer.session.lock() {
                        if session.is_unlocked() {
                            let timeout = Duration::from_secs(session.settings.auto_lock_minutes * 60);
                            if session.last_activity.elapsed() >= timeout {
                                session.lock();
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                };
                if should_lock {
                    let _ = app_handle.emit("vault-locked", ());
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            create_vault,
            unlock_vault,
            lock_vault,
            change_master_password,
            touch_activity,
            list_entries,
            get_entry,
            save_entry,
            toggle_favorite,
            delete_entry,
            get_entry_totp,
            copy_entry_totp,
            copy_entry_password,
            copy_entry_username,
            generate_password,
            run_security_audit,
            update_settings,
            open_vault_folder,
            export_vault_backup,
            export_csv,
            import_csv,
            import_vault_backup,
            copy_raw_text,
            hide_popup,
            hide_generator,
            show_main_and_focus,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VaultKey");
}
