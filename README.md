# Terminute

A personal SSH client for **Windows, Linux, and macOS** with a familiar workflow —
host sidebar, tabbed sessions, SFTP, snippets — plus the things this project
was built for: **custom backgrounds (PNG/JPEG/GIF), fully custom colors and
fonts, and plain-file export of your saved hosts.**

The core is **Rust**; the UI is a web frontend inside **[Tauri 2](https://tauri.app)**.
Crate names are `terminute-*`.

Built from scratch — not a patched or reverse-engineered Termius. An original
app survives Termius updates and stays auditable. Clean-room notes:
[docs/design-notes.md](docs/design-notes.md).

## Status

**Phases 1–4 complete.** Working Tauri app with an encrypted host vault,
multi-tab/multi-window SSH shells (`russh`), host-key trust-on-first-use,
full theming + custom backgrounds, host export, and the Phase 4 power
features: **SFTP file manager, port forwarding (local/remote/dynamic SOCKS5),
and command snippets.** Phase 5 (hardening + packaging) is next. See
[docs/progress.md](docs/progress.md) and [CHANGELOG.md](CHANGELOG.md).

## Install

Tagged releases publish installers for all three platforms on the
[Releases](https://github.com/FirdausYudha/Terminute/releases) page, built by
CI (`.github/workflows/release.yml`):

| OS | Artifact |
|----|----------|
| Windows | `.msi` / `.exe` setup |
| macOS | `.dmg` (universal — Apple Silicon + Intel) |
| Linux | `.AppImage` and `.deb` |

Builds are currently **unsigned**, so first launch shows a SmartScreen
("More info → Run anyway") or Gatekeeper ("right-click → Open") prompt. Windows 11
ships the required WebView2 runtime; on Linux WebKitGTK is pulled in by the `.deb`.

## Planned scope (v1)

- Host manager: groups, tags, search, jump hosts; sessions in tabs and split panes.
- Terminal: full color themes, custom fonts, custom backgrounds (PNG/JPEG/GIF).
- Encrypted local vault for hosts, keys, and snippets.
- Import from OpenSSH config; export to OpenSSH config, JSON, and CSV.
- SFTP browser, port forwarding (local/remote/dynamic), snippets.

Out of scope for v1: cloud sync, team features, mobile.

## Principles

- **Clean-room.** Never decompile, patch, or copy anything from Termius.
- **No telemetry.** No analytics, no network calls except the SSH/SFTP you start
  and update checks you enable.
- **Secrets stay out** of logs, crash reports, and the frontend.
- `#![forbid(unsafe_code)]` in every application crate.
- Least-privilege Tauri capabilities.

## Layout

```
crates/
  core/    vault, host model, import/export (no UI, no network)
  ssh/     russh wrapper: sessions, SFTP, forwarding, known-hosts
  theme/   theme schema, validation, defaults
  app/     Tauri backend: commands and capabilities
ui/        web frontend (Svelte 5 + Vite, xterm.js)
themes/    bundled example themes (JSON)
docs/      design notes, threat model, progress log
```

## Build

Requires a stable Rust toolchain ([rustup](https://rustup.rs)) and, on Windows,
the MSVC C++ build tools.

```sh
cargo build --workspace
cargo test --workspace
```

The web UI is a **Svelte 5 + Vite** app in `ui/`. Build it with:

```sh
npm --prefix ui install
npm --prefix ui run build
```

## Roadmap

| Phase | Goal |
|------:|------|
| 0 | Foundations: repo, CI, supply-chain checks, threat model, design notes |
| 1 | Spike: Tauri window + russh connection + xterm.js terminal + background layer |
| 2 | Core: encrypted vault, host manager, known-hosts, OpenSSH config import |
| 3 | Theming and export (the reason this project exists) |
| 4 | Tools: tabs/splits, SFTP, port forwarding, snippets, command palette |
| 5 | Hardening and packaging (installers, fuzzing, a11y, performance) |
| 6 | Packaging: installers (MSI/NSIS, AppImage, deb) for personal use |

## License

Dual-licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE)
at your option — kept to leave open-sourcing this later as an option.
