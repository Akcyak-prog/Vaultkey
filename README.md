# VaultKey

![License](https://img.shields.io/badge/license-MIT-blue.svg)
![Version](https://img.shields.io/badge/version-0.9.0-2dd4bf.svg)
![Built with Tauri](https://img.shields.io/badge/Tauri-v2-FFC131.svg)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20Android-informational.svg)

**VaultKey** is a lightweight, offline-first encrypted password manager built with **Rust + Tauri v2**. No accounts, no cloud backend, no subscriptions, and no telemetry — your vault stays on your own devices as a single encrypted `.vlt` file.

> **Security notice:** VaultKey uses standard cryptographic primitives (`Argon2id` + `AES-256-GCM` + `zeroize`), but it has **not yet undergone an independent third-party security audit**. See [SECURITY.md](SECURITY.md) before relying on it for critical accounts.

## Download

End users do not need Rust, Android Studio, or a terminal. Download prebuilt installers from **GitHub Releases**:

- **Windows:** `VaultKey_x.x.x_x64-setup.exe` (NSIS installer)
- **Linux:** `.AppImage` / `.deb`
- **Android:** signed `arm64-v8a` `.apk` (enable *Install unknown apps* when installing)

## Features

| Feature | Windows / Linux | Android |
| :--- | :---: | :---: |
| **Argon2id + AES-256-GCM local vault (`.vlt`)** | Yes | Yes |
| **Zero-recovery master password & `zeroize`** | Yes | Yes |
| **Offline 2FA / TOTP (RFC 6238)** | Yes | Yes |
| **Password Generator** | `Alt+G` mini-window | Bottom nav + Quick Tile |
| **Quick Search / System integration** | `Alt+A` popup + tray | Quick Tiles + JNI Autofill |
| **Security Audit (weak / reused / old / no 2FA)** | Yes | Yes |
| **Favorites & monogram avatars** | Yes | Yes |
| **6 color palettes & custom in-app dialogs** | Yes | Yes |
| **Backup & restore (`.vlt`) + CSV I/O** | Yes | Yes |
| **Autostart minimized to tray** | Yes | — |

## What's New in v0.9.0

- **Custom vault location (sync-friendly mode):** Choose any folder or `.vlt` file path (e.g., Syncthing / Nextcloud) via **Settings → Change Location**, persisted in `config.json`.
- **Android Keystore biometric helper:** Added `android-extras/java/com/local/vaultkey/VaultKeyBiometricHelper.kt` (AES-256-GCM hardware-backed keystore wrapper ready to plug into `BiometricPrompt`).

## What's New in v0.8.0

- **Real Android Autofill (Rust JNI + native Kotlin Activity):**
  - Fixed `PendingIntent.FLAG_MUTABLE` requirement for Android 12+.
  - Fixed `inputType` bitmask checks (`TYPE_MASK_CLASS` / `TYPE_MASK_VARIATION`) and added HTML/hint/idEntry detection for browsers and apps.
  - Added `src-tauri/src/android_autofill.rs` JNI bridge (zeroizes decrypted data immediately after returning entries).
  - Added native `VaultKeyAutofillActivity.kt` to unlock `vault.vlt` on a background thread, rank matching entries by domain/package/favorites, and return `EXTRA_AUTHENTICATION_RESULT` with `AutofillValue.forText(...)` to fill login and password fields directly.
- **Arch Linux build guide & bash installer:** Added [ARCH_LINUX_BUILD.md](ARCH_LINUX_BUILD.md) and `android-extras/apply-android-extras.sh`.
- **Open-source release pack:** Added MIT `LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`, and GitHub Actions workflows (`.github/workflows/ci.yml` and `release.yml`).

## Building from Source

- **Arch Linux (Desktop + Android):** [ARCH_LINUX_BUILD.md](ARCH_LINUX_BUILD.md)
- **Windows (Android APK):** [MOBILE_BUILD.md](MOBILE_BUILD.md)

```bash
# Run unit tests
cd src-tauri && cargo test && cd ..

# Regenerate all Desktop & Android icons
cargo tauri icon src-tauri/icons/app-icon.png

# Build desktop release
cargo tauri build
```

## Contributing

Contributions and security reports are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

## License

Licensed under the [MIT License](LICENSE).
