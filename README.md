# VaultKey (v0.7.0)

Cross-platform local encrypted password manager built with **Rust + Tauri v2** (Windows, Linux, and Android).

## Features

- **Zero-knowledge local encryption:** Argon2id key derivation (64 MiB, 3 iterations, 4 lanes) + AES-256-GCM authenticated encryption with fresh random salt and nonce.
- **No master password recovery:** The master password is never stored, hinted, or recoverable. Locking zeroes keys and decrypted entries from memory (`zeroize`).
- **Quick Search popup (`Alt+A`, desktop):** Frameless always-on-top search window with tag filtering (`#tag`), pinned favorites first, keyboard navigation (`↑↓` / `Enter` / `Esc`), and one-click copy for passwords, logins, and 2FA codes.
- **Standalone Password Generator (`Alt+G` on desktop, bottom nav / tile on mobile):** Independent generator with configurable length (4–64), character sets, ambiguous character exclusion, strength meter, and clipboard copy.
- **Android Ecosystem Integration:** Quick Settings Tiles (**VaultKey** and **Password Gen**) in the notification shade plus native **VaultKey AutofillService** registration (via `android-extras/apply-android-extras.ps1`).
- **2FA / TOTP (RFC 6238):** Offline 6-digit code generation from Base32 secrets or `otpauth://totp/...` URIs.
- **Favorites & Monogram Avatars:** Pin entries with a star (`★`) and scan lists faster with deterministic monogram badges.
- **Security Audit:** Local check for weak passwords, reused passwords, outdated passwords (configurable threshold), and entries without 2FA.
- **Import / Export & Backups:** Encrypted `.vlt` backups & restore (identical format across PC and phone), plus CSV import/export compatible with Chrome, Edge, and Bitwarden.
- **Customizable Settings:** Interactive shortcut recording (desktop), 6 built-in color palettes, autostart with optional minimized-to-tray launch (desktop), auto-lock timer, clipboard auto-clear, and master password change.
- **Custom in-app dialogs:** Shake animation and inline unsaved warning banner (**Save & Close**, **Discard & Close**, **Keep Editing**) with zero native browser `localhost` popups.

## What's New in v0.7.0

- **New VaultKey app icon (`1024×1024`):** Clean emerald shield emblem with adaptive-icon safe margins (`src-tauri/icons/app-icon.png` + desktop `.png`/`.ico` set).
- **Android ecosystem extras (`android-extras/`):** Ready-to-apply Kotlin **Quick Settings Tiles** (notification shade) and **AutofillService** with an idempotent PowerShell installer script.
- **Redesigned mobile UX:** Thumb-friendly bottom navigation bar (**Vault**, **Generator**, **Audit**, **Settings**), cleaner topbar, deterministic monogram avatars on entry cards, pill-style controls, and tactile tap feedback.
- **Smaller release builds:** Added `[profile.release]` (`strip = true`, `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`) in `src-tauri/Cargo.toml`.

## Testing & Building (Desktop)

```powershell
# Run unit tests (crypto, generator, TOTP, CSV, audit, vault CRUD)
cd src-tauri
cargo test
cd ..

# Regenerate all Desktop & Android icons from app-icon.png
cargo tauri icon src-tauri\icons\app-icon.png

# Run in development mode
cargo tauri dev

# Build release executable and NSIS installer (Windows)
cargo tauri build
```

For Android APK builds, Quick Settings Tiles, AutofillService, and signing, see [MOBILE_BUILD.md](MOBILE_BUILD.md).

## Git Workflow

The repository includes a `.gitignore` that excludes `src-tauri/target/`, `*.vlt` vault files, backups, keystores, and zip archives so secrets and build artifacts are never committed.
