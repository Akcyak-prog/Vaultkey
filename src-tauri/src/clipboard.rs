#[cfg(desktop)]
use arboard::Clipboard;
#[cfg(desktop)]
use std::thread;
#[cfg(desktop)]
use std::time::Duration;
#[cfg(desktop)]
use zeroize::Zeroize;

/// Copies text to the system clipboard on desktop platforms.
/// On mobile platforms, returns an error sentinel so the UI uses the WebView clipboard API.
#[cfg(desktop)]
pub fn copy_text(secret: String, clear_after_seconds: u64) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|e| format!("Failed to access clipboard: {e}"))?;
    clipboard
        .set_text(secret.clone())
        .map_err(|e| format!("Failed to copy to clipboard: {e}"))?;

    if clear_after_seconds > 0 {
        let mut expected = secret;
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(clear_after_seconds));
            if let Ok(mut cb) = Clipboard::new() {
                if let Ok(current) = cb.get_text() {
                    if current == expected {
                        let _ = cb.set_text(String::new());
                    }
                }
            }
            expected.zeroize();
        });
    }

    Ok(())
}

#[cfg(not(desktop))]
pub fn copy_text(_secret: String, _clear_after_seconds: u64) -> Result<(), String> {
    Err("USE_WEB_CLIPBOARD".to_string())
}
