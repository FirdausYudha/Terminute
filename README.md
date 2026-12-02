# Hearth

> **Working codename — not final.** `Hearth` is a placeholder pending a
> trademark search (see [docs/design-notes.md](docs/design-notes.md)). Rename
> is a find/replace across `hearth-*` crate names before the first release.

An open-source SSH client for **Windows and Linux** with a familiar workflow —
host sidebar, tabbed sessions, SFTP, snippets — plus the things this project
was built for: **custom backgrounds (PNG/JPEG/GIF), fully custom colors and
fonts, and plain-file export of your saved hosts.**

The core is **Rust**; the UI is a web frontend inside **[Tauri 2](https://tauri.app)**.

> **Not affiliated with, endorsed by, or derived from Termius.** This is an
> original, clean-room project. No Termius code, assets, strings, icons, or
> styling are used. See [docs/design-notes.md](docs/design-notes.md).

## Status

**Phase 0 — Foundations.** Repository skeleton, CI, supply-chain checks,
threat model, and design notes. No application code yet; the Tauri + russh +
xterm.js spike is Phase 1. See the roadmap below and
[docs/progress.md](docs/progress.md).

## Planned scope (v1)

- Host manager: groups, tags, search, jump hosts; sessions in tabs and split panes.
- Terminal: full color themes, custom fonts, custom backgrounds (PNG/JPEG/GIF).
- Encrypted local vault for hosts, keys, and snippets.
- Import from OpenSSH config; export to OpenSSH config, JSON, and CSV.
- SFTP browser, port forwarding (local/remote/dynamic), snippets.

Out of scope for v1: cloud sync, team features, mobile, macOS builds.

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
ui/        web frontend (TypeScript, xterm.js) — Phase 1
themes/    bundled example themes (JSON) — Phase 3
docs/      design notes, threat model, progress log
```

## Build

Requires a stable Rust toolchain ([rustup](https://rustup.rs)).

```sh
cargo build --workspace
cargo test --workspace
```

The web UI and Tauri shell arrive in Phase 1; build instructions for them land
with that code.

## Roadmap

| Phase | Goal |
|------:|------|
| 0 | Foundations: repo, CI, supply-chain checks, threat model, design notes |
| 1 | Spike: Tauri window + russh connection + xterm.js terminal + background layer |
| 2 | Core: encrypted vault, host manager, known-hosts, OpenSSH config import |
| 3 | Theming and export (the reason this project exists) |
| 4 | Tools: tabs/splits, SFTP, port forwarding, snippets, command palette |
| 5 | Hardening and packaging (installers, fuzzing, a11y, performance) |
| 6 | Public release |

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) at your option.

Unless you explicitly state otherwise, any contribution you intentionally
submit for inclusion in the work shall be dual-licensed as above, without any
additional terms or conditions.
