# Security Policy

## Audit Status

**VaultKey has NOT yet undergone an independent third-party security audit.**

It is built with widely vetted cryptographic primitives (`argon2`, `aes-gcm`, `zeroize`, and `OsRng`), but as an early open-source project it should be evaluated with that context in mind. Review the source code before relying on it for critical accounts.

## Security Design

- **Key derivation:** Argon2id (64 MiB memory, 3 iterations, 4 lanes) with a fresh 16-byte random salt per vault.
- **Authenticated encryption:** AES-256-GCM with a fresh 12-byte random nonce on every save.
- **Zero-recovery policy:** Master passwords are never stored, hinted, or transmitted. If lost, vault contents cannot be recovered.
- **Memory hygiene:** Derived keys and decrypted vault entries are zeroized on lock (`zeroize`).
- **Offline by design:** No accounts, no cloud backend, and no telemetry.
- **Android Autofill:** The native `VaultKeyAutofillBridge` decrypts the vault in-process via Rust JNI and zeroizes keys, plaintext buffers, and passwords immediately after building the picker list.

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.8.x` | Yes |
| `< 0.8.0` | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, use **GitHub Security Advisories** (**Security → Advisories → Report a vulnerability**) on this repository so the issue can be investigated and fixed before disclosure.

When reporting, include:
1. Affected version and platform (Windows, Linux, or Android).
2. Clear reproduction steps or proof of concept.
3. Expected vs. actual security impact.

## Important User Precautions

- Never commit `*.vlt` vault files, unencrypted `*.csv` exports, or Android signing keystores (`*.jks`, `*.keystore`, `keystore.properties`) to any repository.
- Delete unencrypted CSV exports immediately after transferring entries.
- Back up both your encrypted `.vlt` file and your Android signing keystore separately.
