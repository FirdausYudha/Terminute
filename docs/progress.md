# Progress log

Short notes per phase: what was built, what was tested, what is uncertain, and
the next decision. Newest first.

## Named Terminute, SSH verified, Docker dropped (2026-12-03)

- Project named **Terminute** (crates `hearth-*` → `terminute-*`).
- SSH core verified: `terminute-ssh` connected to a real sshd (password auth,
  PTY shell, output stream) — integration test passed.
- Tauri app builds with the SSH commands + host-key TOFU wired in.
- **Dropped the Docker test server** (not wanted) — the app needs no Docker. The
  integration test is now env-configured (`TERMINUTE_TEST_HOST/PORT/USER/PASS`)
  against any real server, and skips when unset. Connect from the app's bar.

## Phase 1 — Spike (started, 2026-12-03)

**Built**

- `docker/` — a local throwaway OpenSSH test server (`linuxserver/openssh-server`)
  with password + public-key auth, bound to `127.0.0.1:2222`. This is the
  server the spike connects to. Test keys are gitignored.

**Toolchain**

- Rust **1.100.1** installed via winget (`stable-x86_64-pc-windows-msvc`).
- Verified: `cargo build --workspace` compiles clean (the crates are pure libs,
  so no system linker is needed yet). Dropped unused path deps from
  `terminute-app` — they return in Phase 1 when it wires the other crates.
- `node`/`npm` and `docker` present.
- **Still needed:** VS 2022 C++ Build Tools (VCTools) — Tauri's final binary
  needs the MSVC linker. Docker Desktop must be started to run the test server.

The spike code (Tauri window, `russh` connection, xterm.js terminal, background
layer) is written only once the Build Tools are in, so each step can be built
and verified rather than guessed.

**Next decision**

Install the prerequisites (Rust MSVC toolchain + VS 2022 C++ Build Tools,
several GB) — by me via winget or by the owner — then build the spike. Nothing
further written blind until the toolchain can compile it.

## Update — scoped to private (2026-12-03)

GitHub repo will be private/personal. Removed `CODE_OF_CONDUCT.md` and
`CONTRIBUTING.md`, and trimmed public-distribution framing from `README`,
`SECURITY`, and `docs/design-notes.md` (trademark search, vulnerability
reporting, public-release phase). The clean-room / original-app approach is
kept — still the right engineering call, and it leaves open-sourcing as an
option.

## Phase 0 — Foundations (in progress, 2026-12-02)

**Built**

- Cargo workspace (`resolver = "2"`, `members = ["crates/*"]`) with four stub
  crates, each `#![forbid(unsafe_code)]`: `terminute-core`, `terminute-ssh`,
  `terminute-theme`, `terminute-app`.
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
- `repository` URL in `Cargo.toml` is a placeholder (`OWNER/terminute`).

**Next decision**

Confirm the working name direction (or pick another), then approve moving to
Phase 1 (the Tauri + russh + xterm.js spike). Phase 0 exit criteria: CI green
on both OSes; `SECURITY.md` and `docs/design-notes.md` exist (both present).
