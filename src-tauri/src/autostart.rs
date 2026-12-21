#[cfg(desktop)]
use std::env;

#[cfg(target_os = "windows")]
use std::process::Command;

#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[cfg(desktop)]
const APP_REG_NAME: &str = "VaultKey";

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(target_os = "linux")]
fn desktop_file_path() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .ok_or_else(|| "Failed to locate user config directory (~/.config)".to_string())?;
    Ok(base.join("autostart").join("vaultkey.desktop"))
}

pub fn set_autostart(enabled: bool, start_minimized: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let exe = env::current_exe()
            .map_err(|e| format!("Failed to determine executable path: {e}"))?;
        let exe_str = exe.to_string_lossy().to_string();
        if enabled {
            let value = if start_minimized {
                format!("\"{exe_str}\" --minimized")
            } else {
                format!("\"{exe_str}\"")
            };
            let output = Command::new("reg")
                .args(["add", RUN_KEY, "/v", APP_REG_NAME, "/t", "REG_SZ", "/d", &value, "/f"])
                .output()
                .map_err(|e| format!("Failed to invoke reg.exe: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "Failed to enable autostart: {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
        } else {
            let _ = Command::new("reg")
                .args(["delete", RUN_KEY, "/v", APP_REG_NAME, "/f"])
                .output();
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let exe = env::current_exe()
            .map_err(|e| format!("Failed to determine executable path: {e}"))?;
        let exe_str = exe.to_string_lossy().to_string();
        let path = desktop_file_path()?;
        if enabled {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create autostart directory: {e}"))?;
            }
            let exec_line = if start_minimized {
                format!("\"{exe_str}\" --minimized")
            } else {
                format!("\"{exe_str}\"")
            };
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=VaultKey\nExec={exec_line}\nX-GNOME-Autostart-enabled=true\n"
            );
            fs::write(&path, content)
                .map_err(|e| format!("Failed to write autostart desktop entry: {e}"))?;
        } else if path.exists() {
            let _ = fs::remove_file(&path);
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (enabled, start_minimized);
        Ok(())
    }
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("reg")
            .args(["query", RUN_KEY, "/v", APP_REG_NAME])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[cfg(target_os = "linux")]
    {
        desktop_file_path().map(|p| p.exists()).unwrap_or(false)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}
