mod clipboard;
mod crypto;
mod generator;
mod vault;

use crypto::{KEY_LEN, SALT_LEN};
use generator::{GeneratedPassword, GeneratorOptions};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use vault::{
    collect_all_tags, default_vault_path, delete_entry as vault_delete_entry, filter_entries,
    now_unix, upsert_entry as vault_upsert_entry, write_atomic, EntrySummary, SaveEntryInput,
    VaultData, VaultEntry, VaultSettings,
};
use zeroize::Zeroize;

struct SessionState {
    vault_path: PathBuf,
    key: Option<[u8; KEY_LEN]>,
    salt: Option<[u8; SALT_LEN]>,
    data: Option<VaultData>,
    last_activity: Instant,
    auto_lock_minutes: u64,
    clipboard_clear_seconds: u64,
}

impl SessionState {
    fn new(vault_path: PathBuf) -> Self {
        let defaults = VaultSettings::default();
        Self {
            vault_path,
            key: None,
            salt: None,
            data: None,
            last_activity: Instant::now(),
            auto_lock_minutes: defaults.auto_lock_minutes,
            clipboard_clear_seconds: defaults.clipboard_clear_seconds,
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
    vault_path: String,
    hotkey: String,
}

#[derive(Debug, Clone, Serialize)]
struct ListEntriesResponse {
    entries: Vec<EntrySummary>,
    tags: Vec<String>,
    total_count: usize,
}

fn build_status(session: &SessionState) -> AppStatus {
    AppStatus {
        exists: session.vault_path.exists(),
        unlocked: session.is_unlocked(),
        auto_lock_minutes: session.auto_lock_minutes,
        clipboard_clear_seconds: session.clipboard_clear_seconds,
        vault_path: session.vault_path.to_string_lossy().to_string(),
        hotkey: "Alt+A".to_string(),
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
            let _ = popup.center();
            let _ = popup.show();
            let _ = popup.set_focus();
            let _ = app.emit("popup-opened", ());
        }
    }
}

fn lock_and_emit(app: &AppHandle, state: &AppState) {
    if let Ok(mut session) = state.session.lock() {
        session.lock();
    }
    let _ = app.emit("vault-locked", ());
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

    session.auto_lock_minutes = data.settings.auto_lock_minutes;
    session.clipboard_clear_seconds = data.settings.clipboard_clear_seconds;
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

    session.auto_lock_minutes = parsed.settings.auto_lock_minutes.clamp(1, 120);
    session.clipboard_clear_seconds = parsed.settings.clipboard_clear_seconds.clamp(0, 300);
    session.key = Some(key);
    session.salt = Some(salt);
    session.data = Some(parsed);
    session.touch();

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
    let entries = filter_entries(&data.entries, &q, tag.as_deref());
    let tags = collect_all_tags(&data.entries);
    let total_count = data.entries.len();
    session.touch();

    Ok(ListEntriesResponse {
        entries,
        tags,
        total_count,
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
fn copy_entry_password(id: String, state: State<'_, AppState>) -> Result<u64, String> {
    let (password, clear_after) = {
        let mut session = state
            .session
            .lock()
            .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
        let clear_after = session.clipboard_clear_seconds;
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
fn copy_raw_text(text: String, clear_after_seconds: Option<u64>) -> Result<(), String> {
    clipboard::copy_text(text, clear_after_seconds.unwrap_or(0))
}

#[tauri::command]
fn generate_password(options: GeneratorOptions) -> Result<GeneratedPassword, String> {
    generator::generate_password(&options)
}

#[tauri::command]
fn update_settings(
    auto_lock_minutes: u64,
    clipboard_clear_seconds: u64,
    state: State<'_, AppState>,
) -> Result<AppStatus, String> {
    let mut session = state
        .session
        .lock()
        .map_err(|_| "Внутренняя ошибка состояния".to_string())?;
    let clamped_lock = auto_lock_minutes.clamp(1, 120);
    let clamped_clip = clipboard_clear_seconds.clamp(0, 300);

    if let Some(ref mut data) = session.data {
        data.settings.auto_lock_minutes = clamped_lock;
        data.settings.clipboard_clear_seconds = clamped_clip;
    } else {
        return Err("Хранилище заблокировано".to_string());
    }

    session.auto_lock_minutes = clamped_lock;
    session.clipboard_clear_seconds = clamped_clip;
    session.persist()?;
    session.touch();
    Ok(build_status(&session))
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

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Не удалось открыть проводник: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&dir)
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
fn hide_popup(app: AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.hide();
    }
}

#[tauri::command]
fn show_main_and_focus(app: AppHandle) {
    show_main_window(&app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let vault_path = default_vault_path().expect("failed to resolve app data directory");
    let app_state = AppState {
        session: Arc::new(Mutex::new(SessionState::new(vault_path))),
    };
    let state_for_timer = app_state.clone();
    let state_for_tray = app_state.clone();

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
            // System tray menu
            let open_item = MenuItem::with_id(app, "open", "Открыть хранилище", true, None::<&str>)?;
            let popup_item =
                MenuItem::with_id(app, "popup", "Быстрый поиск (Alt+A)", true, None::<&str>)?;
            let lock_item = MenuItem::with_id(app, "lock", "Заблокировать", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &popup_item, &lock_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("VaultKey — Alt+A для быстрого поиска")
                .on_menu_event({
                    let tray_state = state_for_tray.clone();
                    move |app, event| match event.id.as_ref() {
                        "open" => show_main_window(app),
                        "popup" => toggle_popup_window(app),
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

            // Global hotkey: Alt+A
            let alt_a = Shortcut::new(Some(Modifiers::ALT), Code::KeyA);
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(move |app, shortcut, event| {
                        if shortcut == &alt_a && event.state() == ShortcutState::Pressed {
                            toggle_popup_window(app);
                        }
                    })
                    .build(),
            )?;

            if let Err(err) = app.global_shortcut().register(alt_a) {
                eprintln!("Не удалось зарегистрировать глобальный хоткей Alt+A: {err}");
            }

            // Background auto-lock watcher
            let app_handle = app.handle().clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(15));
                let should_lock = {
                    if let Ok(mut session) = state_for_timer.session.lock() {
                        if session.is_unlocked() {
                            let timeout = Duration::from_secs(session.auto_lock_minutes * 60);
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
            touch_activity,
            list_entries,
            get_entry,
            save_entry,
            delete_entry,
            copy_entry_password,
            copy_entry_username,
            copy_raw_text,
            generate_password,
            update_settings,
            open_vault_folder,
            export_vault_backup,
            hide_popup,
            show_main_and_focus,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VaultKey");
}
