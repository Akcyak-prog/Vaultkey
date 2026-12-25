# Contributing to VaultKey

Thanks for your interest in contributing to VaultKey!

## Local Development

### Prerequisites
- Rust (stable toolchain via `rustup`)
- Tauri CLI v2 (`cargo install tauri-cli --version "^2.0.0" --locked`)
- Platform dependencies:
  - **Arch Linux:** see [ARCH_LINUX_BUILD.md](ARCH_LINUX_BUILD.md)
  - **Windows:** WebView2 Runtime + Visual Studio C++ Build Tools

### Running Tests
```bash
cd src-tauri
cargo test
```

### Code Conventions
- Keep all code, comments, UI labels, error messages, tests, and documentation in **English**.
- Never introduce native browser `alert()`, `confirm()`, or `prompt()` dialogs — use the in-app dialog modal instead.
- Never commit build artifacts, `.vlt` vault files, CSV exports, or Android keystores.
- Gate desktop-only dependencies and commands with `#[cfg(desktop)]`, and Android-only JNI code with `#[cfg(target_os = "android")]`.

### Pull Requests
1. Fork the repository and create a feature branch.
2. Keep changes focused and ensure `cargo test` passes.
3. Describe what changed and how you tested it (desktop and/or Android).
