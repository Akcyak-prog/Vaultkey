# VaultKey (v0.8.0)

Cross-platform local encrypted password manager built with **Rust + Tauri v2** (Linux, Windows, and Android).

## What's New in v0.8.0

- **Real Android Autofill (Rust JNI + native Kotlin Activity):**
  - Fixed `PendingIntent.FLAG_MUTABLE` requirement for Android 12+.
  - Fixed `inputType` bitmask checks (`TYPE_MASK_CLASS` / `TYPE_MASK_VARIATION`) and added HTML/hint/idEntry detection for browsers and apps.
  - Added `src-tauri/src/android_autofill.rs` JNI bridge (zeroizes decrypted vault data immediately after returning entries).
  - Added native `VaultKeyAutofillActivity.kt` that unlocks `vault.vlt` on a background thread, ranks matching entries by domain/package/favorites, and returns `EXTRA_AUTHENTICATION_RESULT` with `AutofillValue.forText(...)` to fill username and password fields directly.
- **Arch Linux build guide & bash installer:** Added `ARCH_LINUX_BUILD.md` and `android-extras/apply-android-extras.sh` for building both Linux desktop (AppImage/binary) and Android APK on Arch Linux.

## Quick Build Commands

### Arch Linux (Desktop + Android)
See [ARCH_LINUX_BUILD.md](ARCH_LINUX_BUILD.md) for full `pacman`, SDK/NDK, and signing steps.

```bash
# Desktop tests & Linux build
cd src-tauri && cargo test && cd ..
cargo tauri icon src-tauri/icons/app-icon.png
cargo tauri build --bundles appimage

# Android APK build (after SDK/NDK setup)
cargo tauri android init
chmod +x android-extras/apply-android-extras.sh
./android-extras/apply-android-extras.sh
cargo tauri android build --apk --split-per-abi --target aarch64
```

### Windows
See [MOBILE_BUILD.md](MOBILE_BUILD.md) for PowerShell Android instructions (`android-extras/apply-android-extras.ps1`).
