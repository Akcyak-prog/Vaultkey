# Building VaultKey for Android (v0.6.0)

VaultKey uses **Tauri v2**, so the same Rust core and HTML/CSS/JS frontend compile to both Desktop (Windows/Linux) and Mobile (Android/iOS). Desktop-only features (`tray-icon`, `global-shortcut`, `arboard`, and `autostart`) are automatically gated with `#[cfg(desktop)]`.

## Prerequisites (Windows)

1. **Rust Android targets:**
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
   ```
2. **Android Studio** (or standalone Android command-line tools):
   - Install the **Android SDK** (API 34 or 35).
   - Install **NDK (Side by side)** (e.g., `27.x` or latest LTS).
   - Install **Android SDK Build-Tools** and **Platform-Tools**.
3. **Environment variables** (PowerShell, restart terminal after setting):
   ```powershell
   setx JAVA_HOME "C:\Program Files\Android\Android Studio\jbr"
   setx ANDROID_HOME "$env:LOCALAPPDATA\Android\Sdk"
   setx NDK_HOME "$env:LOCALAPPDATA\Android\Sdk\ndk\<YOUR_NDK_VERSION>"
   ```
   Replace `<YOUR_NDK_VERSION>` with the folder name inside `Sdk\ndk\`.
4. **Tauri CLI v2** (if not already installed):
   ```powershell
   cargo install tauri-cli --version "^2.0.0"
   ```

## Initialize & Build the APK

Run these commands from the root `vaultkey/` folder:

```powershell
# 1. Verify desktop tests still pass
cd src-tauri
cargo test
cd ..

# 2. Generate the Android Gradle project once (creates src-tauri/gen/android)
cargo tauri android init

# 3. Build a debug APK for quick installation on your phone
cargo tauri android build --debug --apk
```

After the build completes, the APK will be generated under:
```text
src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```

Transfer the `.apk` to your Android phone and install it (you may need to allow "Install unknown apps" for your file manager).

For a single architecture (faster build for modern phones):
```powershell
cargo tauri android build --debug --apk --target aarch64
```

## Vault Compatibility & Transfer

- The encrypted `.vlt` file format is **100% identical** between Windows, Linux, and Android.
- On Android, VaultKey stores `vault.vlt` inside the app's private data directory (`app_data_dir()`).
- To move your entries from PC to phone:
  1. On PC, open **Settings → Backup (.vlt)** to create an encrypted backup.
  2. Copy that `.vlt` file to your phone.
  3. On Android, create a vault (or open your vault), go to **Settings → Import (.vlt)**, select the file, and enter its master password.

## Notes for Mobile Builds

- `src-tauri/capabilities/desktop.json` isolates `global-shortcut:default` so mobile builds never fail capability checks.
- Clipboard copying on mobile automatically falls back to WebView `navigator.clipboard.writeText(...)` when `arboard` is not available.
- On phones, the standalone **Password Generator** is available directly in the top bar (no `Alt+G` hotkey needed).
- Commit `src-tauri/gen/android/` only if you customize native Android files; otherwise keep it generated locally.
