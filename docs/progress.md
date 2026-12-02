# Progress log

Short notes per phase: what was built, what was tested, what is uncertain, and
the next decision. Newest first.

## Phase 0 — Foundations (in progress, 2026-12-02)

**Built**

- Cargo workspace (`resolver = "2"`, `members = ["crates/*"]`) with four stub
  crates, each `#![forbid(unsafe_code)]`: `hearth-core`, `hearth-ssh`,
  `hearth-theme`, `hearth-app`.
- Dual MIT / Apache-2.0 licensing.
- Governance: `README`, `CONTRIBUTING`, `CODE_OF_CONDUCT`, `SECURITY` (baseline
  + threat model), `CHANGELOG`.
- CI (`.github/workflows/ci.yml`): `rustfmt`, `clippy -D warnings`, build + test
  on Linux and Windows, `cargo deny`, `cargo audit`, and a gitleaks secret scan.
- Supply chain: `deny.toml`, Dependabot for cargo + github-actions.
- `docs/design-notes.md` (clean-room sources + working name).

**Tested**

- _Not verified locally:_ no Rust toolchain is installed on this machine, so
  `cargo fmt/clippy/build/test` have not been run here. The crates are trivial
  stubs expected to compile cleanly; CI is the first real check. **Action:**
  install rustup and run the four commands locally, or push and read the CI run,
  before closing Phase 0.

**Uncertain / open**

- Working name `Hearth` is provisional — trademark search still owed.
- GitHub Actions are pinned to major tags (`@v4`, `@v2`); SHA-pinning is left as
  a Phase 5 hardening step.
- CodeQL and issue/PR templates deferred: CodeQL until `ui/` has frontend code
  (Phase 1), templates to Phase 6 per the roadmap.
- `repository` URL in `Cargo.toml` is a placeholder (`OWNER/hearth`).

**Next decision**

Confirm the working name direction (or pick another), then approve moving to
Phase 1 (the Tauri + russh + xterm.js spike). Phase 0 exit criteria: CI green
on both OSes; `SECURITY.md` and `docs/design-notes.md` exist (both present).
