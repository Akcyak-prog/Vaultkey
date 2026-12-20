use arboard::Clipboard;
use std::thread;
use std::time::Duration;
use zeroize::Zeroize;

/// Copies text to the system clipboard.
/// If `clear_after_seconds > 0`, spawns a background thread that clears the clipboard
/// only if its content still matches the copied secret.
pub fn copy_text(secret: String, clear_after_seconds: u64) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|e| format!("Не удалось открыть буфер обмена: {e}"))?;
    clipboard
        .set_text(secret.clone())
        .map_err(|e| format!("Не удалось скопировать в буфер обмена: {e}"))?;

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
