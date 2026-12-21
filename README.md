# VaultKey (v0.6.0)

Cross-platform local encrypted password manager built with **Rust + Tauri v2** (Windows, Linux, and Android-ready mobile build).

## Features

- **Zero-knowledge local encryption:** Argon2id key derivation (64 MiB, 3 iterations, 4 lanes) + AES-256-GCM authenticated encryption with fresh random salt and nonce.
- **No master password recovery:** The master password is never stored, hinted, or recoverable. Locking zeroes keys and decrypted entries from memory (`zeroize`).
- **Quick Search popup (`Alt+A`, desktop):** Frameless always-on-top search window with tag filtering (`#tag`), pinned favorites first, keyboard navigation (`↑↓` / `Enter` / `Esc`), and one-click copy for passwords, logins, and 2FA codes.
- **Standalone Password Generator (`Alt+G` on desktop, top bar button on mobile):** Independent generator accessible with configurable length (4–64), character sets, ambiguous character exclusion, strength meter, and clipboard copy.
- **2FA / TOTP (RFC 6238):** Offline 6-digit code generation from Base32 secrets or `otpauth://totp/...` URIs.
- **Favorites:** Pin entries with a star (`★`) so they stay at the top of both the main list and Quick Search.
- **Security Audit:** Local check for weak passwords, reused passwords, outdated passwords (configurable threshold), and entries without 2FA.
- **Import / Export & Backups:** Encrypted `.vlt` backups & restore (identical format across PC and phone), plus CSV import/export compatible with Chrome, Edge, and Bitwarden.
- **Customizable Settings:** Interactive shortcut recording (desktop), 6 built-in color palettes, autostart with optional minimized-to-tray launch (desktop), auto-lock timer, clipboard auto-clear, and master password change.
- **System Tray (desktop):** Closing any window hides it to the tray while keeping global shortcuts active.
- **Custom in-app dialogs:** Shake animation and inline unsaved warning banner (**Save & Close**, **Discard & Close**, **Keep Editing**) with zero native browser `localhost` popups.

## Vault Storage Location

- **Windows:** `%APPDATA%\VaultKey\vault.vlt`
- **Linux:** `~/.local/share/VaultKey/vault.vlt`
- **Android / iOS:** Private app sandbox data directory (`app_data_dir()/vault.vlt`)

## What's New in v0.6.0

- **Mobile-ready unified Tauri v2 backend:** Desktop-only crates (`tray-icon`, `global-shortcut`, `dirs`, `arboard`, `autostart`) are cleanly gated via `#[cfg(desktop)]`.
- **Separated capabilities:** `global-shortcut:default` moved to `src-tauri/capabilities/desktop.json` so mobile builds pass capability checks.
- **Dynamic desktop windows:** `popup` and `generator` windows are now built dynamically on desktop only (`WebviewWindowBuilder`).
- **Responsive mobile UI:** Safe-area insets, full-screen modals, touch-friendly action grids, hidden desktop-only controls on phones, WebView clipboard fallback, and a dedicated mobile **Generator** modal.
- **Android build guide:** See [MOBILE_BUILD.md](MOBILE_BUILD.md) for step-by-step APK build instructions.

## Testing & Building (Desktop)

```powershell
# Run unit tests (crypto, generator, TOTP, CSV, audit, vault CRUD)
cd src-tauri
cargo test

# Run in development mode
cargo tauri dev

# Build release executable and NSIS installer (Windows)
cargo tauri build
```

For Linux packages:
```bash
cargo tauri build --bundles deb,appimage
```

For Android APK builds, follow [MOBILE_BUILD.md](MOBILE_BUILD.md).

## Git Workflow

The repository includes a `.gitignore` that excludes `src-tauri/target/`, `*.vlt` vault files, backups, and zip archives so secrets and build artifacts are never committed.
