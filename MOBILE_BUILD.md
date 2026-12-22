# Building VaultKey for Android (v0.7.0)

VaultKey uses **Tauri v2**, so the same Rust core and HTML/CSS/JS frontend compile to both Desktop (Windows/Linux) and Mobile (Android/iOS). Desktop-only features (`tray-icon`, `global-shortcut`, `arboard`, and `autostart`) are automatically gated with `#[cfg(desktop)]`.

## Prerequisites (Windows)

1. **Rust Android targets:**
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
   ```
2. **Android Studio** with:
   - **Android SDK**
   - **NDK (Side by side)**
   - **Android SDK Build-Tools** and **Platform-Tools**
3. **Environment variables** (PowerShell, restart terminal after setting):
   ```powershell
   setx JAVA_HOME "C:\Program Files\Android\Android Studio\jbr"
   setx ANDROID_HOME "$env:LOCALAPPDATA\Android\Sdk"
   setx NDK_HOME "$env:LOCALAPPDATA\Android\Sdk\ndk\<YOUR_NDK_VERSION>"
   ```

## Step-by-Step Build (v0.7.0)

Run from the root `vaultkey/` folder:

```powershell
# 1. Verify desktop unit tests pass
cd src-tauri
cargo test
cd ..

# 2. Generate all Desktop & Android icons from the bundled 1024x1024 icon
cargo tauri icon src-tauri\icons\app-icon.png

# 3. Initialize the Android project (only needed once)
cargo tauri android init

# 4. Install Quick Settings Tiles (notification shade) & AutofillService
powershell -ExecutionPolicy Bypass -File .\android-extras\apply-android-extras.ps1

# 5. Build a slim release APK for modern phones (arm64-v8a)
cargo tauri android build --apk --split-per-abi --target aarch64
```

The release build uses `[profile.release]` (`strip`, `opt-level = "s"`, `lto`, `panic = "abort"`) to keep the APK compact (~10–25 MB instead of a 500+ MB universal debug APK).

## Signing the Release APK

Create a keystore **once** (store it outside the Git repo and back it up):
```powershell
& "C:\Program Files\Android\Android Studio\jbr\bin\keytool.exe" -genkey -v `
  -keystore "C:\Users\$env:USERNAME\vaultkey-release.jks" `
  -keyalg RSA -keysize 2048 -validity 10000 -alias vaultkey
```

Align and sign the APK:
```powershell
$BT = "$env:LOCALAPPDATA\Android\Sdk\build-tools\36.0.0"
$UNSIGNED = "src-tauri\gen\android\app\build\outputs\apk\arm64\release\app-arm64-release-unsigned.apk"
& "$BT\zipalign.exe" -p -f 4 $UNSIGNED VaultKey-0.7.0-aligned.apk
& "$BT\apksigner.bat" sign --ks "C:\Users\$env:USERNAME\vaultkey-release.jks" --ks-key-alias vaultkey --out VaultKey-0.7.0-arm64.apk VaultKey-0.7.0-aligned.apk
& "$BT\apksigner.bat" verify --verbose VaultKey-0.7.0-arm64.apk
```

## Enabling Android Ecosystem Features on Your Phone

After installing `VaultKey-0.7.0-arm64.apk`:

1. **Quick Settings Tiles (notification shade):**
   - Swipe down twice on Android → tap the **Edit (pencil)** button.
   - Drag **VaultKey** and **Password Gen** into your active quick settings tiles.
2. **Android Autofill Service:**
   - Open **Android Settings → Passwords & accounts → Autofill service**.
   - Select **VaultKey Autofill**.
   - When you focus a login/password field, Android will show **Unlock VaultKey** above the keyboard to jump straight into your vault.

## Vault Compatibility & Transfer

- The encrypted `.vlt` format is **100% identical** between Windows, Linux, and Android.
- On PC: **Settings → Backup (.vlt)** → copy file to phone.
- On Android: **Settings → Import (.vlt)** → enter the PC vault's master password.
