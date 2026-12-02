# Security

Security is a design feature of this project, not a later pass. Every item in
the threat model below has a mitigation or a documented residual risk, and each
mitigation is meant to carry a test or a CI check as the code lands.

## Reporting a vulnerability

**Do not open a public issue for security problems.**

- Preferred: open a private [GitHub Security Advisory](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability)
  on this repository ("Security" tab → "Report a vulnerability").
- Alternative: email the maintainer.

> TODO (Phase 0): enable private vulnerability reporting on the repo and set a
> dedicated security contact address before the first public release.

We aim to acknowledge reports within a few days and will coordinate a fix and
disclosure timeline with you.

## Supported versions

Pre-1.0: only the latest tagged release is supported. This table is updated at
the first stable release.

## Security baseline

| Area | Decision |
|------|----------|
| Vault encryption | One encrypted vault file. Key derived from the master password with **Argon2id**; data sealed with **XChaCha20-Poly1305** (RustCrypto). Atomic writes, versioned format. |
| Key handling | Secrets live in zeroizing buffers (`zeroize`, `secrecy`), cleared on lock. Optional auto-lock on idle and on system sleep. |
| OS keychain | Optional wrapped unlock key in Windows Credential Manager / Linux Secret Service via `keyring`. Off by default. |
| Host keys | Verify against a known-hosts store; trust-on-first-use with a visible fingerprint prompt; loud warning on change. |
| SSH stack | Pure-Rust `russh`; modern algorithms preferred, legacy ones only behind a per-host opt-in. |
| Webview | Strict Content Security Policy, no remote content, no `eval`. Tauri capabilities allow only the commands each window needs. Backgrounds load from a scoped local folder. |
| IPC boundary | The frontend never receives raw secrets by default; the backend performs the connection and streams terminal bytes. |
| Logging | No secrets or terminal contents in logs. Debug logs are opt-in and redacted. |
| Supply chain | `cargo deny` and `cargo audit` in CI, locked dependencies, pinned GitHub Actions, signed release artifacts with checksums. |
| Telemetry | None. |

## Threat model

| Threat | Mitigation / residual risk |
|--------|----------------------------|
| **Stolen laptop, vault locked** | At rest the vault is encrypted (Argon2id + XChaCha20-Poly1305). Without the master password the data is unreadable. Residual risk: a weak master password is brute-forceable — Argon2id parameters are tuned to slow this and the UI warns on weak passwords. |
| **Malware reading files at rest** | Secrets only ever exist decrypted in zeroizing memory while unlocked; the on-disk vault is encrypted. Export files are owner-only and secrets are excluded by default. Residual risk: malware running as the user while the vault is *unlocked* can read process memory — out of scope for a local client; mitigated by auto-lock on idle/sleep. |
| **Malicious server** (terminal escape sequences, host-key change) | Host keys verified against a known-hosts store with a loud warning on change; terminal rendering constrained by the webview. Residual risk: exotic escape sequences — tracked as a xterm.js hardening item in Phase 5. |
| **Malicious theme or image file** | Theme and background files are parsed by fuzzed parsers (Phase 5), loaded from scoped local folders only, never from URLs, and copied into the app data folder. Size limits guard against resource-exhaustion. |
| **Compromised dependency** | `cargo deny` + `cargo audit` in CI, locked `Cargo.lock`, pinned GitHub Actions, Dependabot updates, and a secret scanner. Residual risk: a supply-chain attack between audit runs — minimized by minimal dependencies and review of updates. |

This table is maintained as features land; each new feature updates the
relevant row or adds one.
