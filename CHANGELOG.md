# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project aims
to follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) from v0.1.0.

## [Unreleased]

### Added — Phase 3 (Theming, background, export)

- `terminute-theme`: appearance model (app + terminal colors, fonts, background),
  validation, bundled presets (Midnight, Daylight, High contrast).
- `terminute-core`: host export/import — shareable (no secrets) or encrypted
  backup; import merges with fresh ids.
- Backend: theme get/save/presets, background image picker (native dialog, asset
  protocol), export/import commands; `tauri-plugin-dialog`.
- Settings panel: live full-app theming, background controls (image, fit,
  position, dim, blur, vignette, tint), export/import.

### Changed

- Default background is a dark-blue gradient (no bundled image).

### Added — Phase 2 (Host vault + session UX)

- Encrypted host vault (`terminute-core`): groups + hosts sealed with a master
  password (`cocoon`); secret-free `HostMeta` view for the UI.
- Backend: unlocked vault + session map in `AppState`; vault/host/group IPC;
  per-session SSH IPC and events keyed by `session_id`; multi-window via
  `window_new`.
- Svelte + Vite frontend: vault unlock, host sidebar (groups, search,
  click-to-connect, edit/delete), host form, session tabs (close + duplicate),
  new-window button.
- CI builds the frontend and installs Tauri's Linux deps before cargo.

### Added — Phase 1 (Spike)

- `terminute-ssh`: async `russh` wrapper (password/key auth, PTY shell, output
  stream, host-key TOFU via a caller-owned callback).
- Tauri shell bridging the UI to SSH; xterm.js terminal over a configurable
  background layer. Integration test against a real server (env-gated).

### Added — Phase 0 (Foundations)

- Cargo workspace with stub crates: `terminute-core`, `terminute-ssh`,
  `terminute-theme`, `terminute-app`.
- Licensing: dual MIT / Apache-2.0.
- Docs: `README`, `SECURITY` (threat model), this changelog.
- CI (build + test on Windows and Linux, `rustfmt`, `clippy`, `cargo deny`,
  `cargo audit`, secret scan), `deny.toml`, and Dependabot.
- `docs/design-notes.md` (clean-room sources, working name) and
  `docs/progress.md`.
