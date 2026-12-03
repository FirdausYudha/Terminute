# Progress log

Short notes per phase: what was built, what was tested, what is uncertain, and
the next decision. Newest first.

## Phase 4 — SFTP, snippets, port forwarding (built, 2026-12-03)

The three remaining Termius-style features. First, a batch of UI polish +
foundation (committed): connect feedback, collapsible sidebar, host right-click
menu + host duplicate, Settings dropdowns, Snippets, and the SSH **Connection**
refactor (shell via `Connection::open_shell()`) so one authenticated transport
can multiplex channels. Then Groups A–D:

- **SFTP (`terminute-ssh` + `russh-sftp` 2.4)** — `Connection::open_sftp()` →
  `Sftp` wrapper (`list` / `canonicalize` / `read` / `write` / `mkdir` / `rename`
  / `remove`). Backend IPC stores `Arc<Sftp>` per panel; up/downloads go through
  native dialogs (whole-file `read`/`write` — large files buffer in memory,
  noted). Frontend `Sftp.svelte`: breadcrumb, up-nav, per-row download/rename/
  delete, upload + new folder.
- **Port forwarding (`terminute-ssh`)** — `forward_local`, `forward_remote`
  (via a `Handler::server_channel_open_forwarded_tcpip` → mpsc of inbound
  channels), and `forward_dynamic` (a hand-rolled no-auth SOCKS5 CONNECT). Each
  returns a stoppable `Forward`; listeners bind `127.0.0.1`. IPC: `forward_add`
  (tagged `local|remote|dynamic`), `forward_list`, `forward_remove`. Frontend
  `Forwards.svelte`: active list + add form.
- **Snippets** — `terminute-core` `Snippet`/`Snippets` store (tested), plain
  `snippets.json`, IPC, and `Snippets.svelte` (run into the active tab).
- **Shared** — `spawn_hostkey_gate` factored out of `ssh_connect` and reused by
  SFTP + forwards (TOFU prompts route to the existing modal). Credentials
  resolve in the backend only; sftp/forward ids are opaque.

**Verified by me:** `cargo test --workspace` (core 8, theme 3, ssh 1 ignored),
`clippy --workspace --all-targets -D warnings`, `fmt --check`, `npm run build`;
app builds + launches. **Needs owner click-test (real server):** SFTP
browse/upload/download/mkdir/rename/delete; local + remote + SOCKS forwards;
snippet run.

**Deferred (noted):** per-host snippets; SFTP drag-drop / recursive / resumable
/ chmod; streaming large transfers; `0.0.0.0` binds. **Next:** owner click-test;
then flip the repo to public with a legit description (re-add the public-facing
framing trimmed when it went private).

## Phase 3 — Theming, background controls, export (built, 2026-12-03)

Headline features landed. Default background is now a dark-blue gradient. Seven
commits (M1–M7):

- **Theme model (`terminute-theme`)** — one `appearance.json` (outside the vault)
  holds app-chrome colors, terminal palette/font, UI font, and background
  settings. Validation + 3 presets (Midnight, Daylight, High contrast). Tested.
- **Export/import (`terminute-core`)** — shareable bundle (secrets stripped) or
  encrypted backup (whole vault); import merges with fresh ids. Tested.
- **Backend** — theme get/save/presets; `choose_background` (native dialog → copy
  into app data → asset URL, 15 MB guard); `export_hosts`/`import_hosts`. Added
  `tauri-plugin-dialog` + the `protocol-asset` feature + a scoped asset protocol.
- **Frontend** — Settings panel (gear): live theming via CSS vars + xterm restyle
  (full app chrome + terminal colors + fonts, preset picker); background controls
  (image, fit/position, dim, blur, vignette, tint) rendered as `#bg`/`#tint`/
  `#vignette` layers; export/import UI.

**Verified by me:** `cargo test` (theme + core), `clippy -D warnings`, `fmt`,
`npm run build`; app builds + launches. **Needs owner click-test:** Settings
live edits, background image pick, export/import round-trip.

**Deferred (noted):** per-host themes; font-file upload (family selection only);
GIF pause-on-blur. **Next:** owner click-tests; Phase 4 (SFTP / snippets / port
forwarding) after review.

## Phase 2 — Host vault + session UX (built, 2026-12-03)

Turned the spike into a usable client. Seven small commits (M1–M7):

- **Vault (`terminute-core`)** — `Vault`/`Host`/`Group` model sealed with a
  master password into one encrypted blob via `cocoon` (pbkdf2 + AEAD). CRUD +
  a secret-free `HostMeta` view. Unit-tested (round-trip, wrong-password,
  secret hiding, CRUD).
- **Backend** — `AppState` holds the unlocked vault (+ master password, backend
  only) and a map of live sessions keyed by generated id. Vault/host/group IPC;
  session IPC keyed by `session_id`; events carry `session_id` so each tab/window
  routes its own I/O. Secrets resolved from the in-memory vault at connect time,
  never emitted to the UI.
- **Frontend (Svelte + Vite)** — `ui/` is now a Vite project (builds to the now
  git-ignored `ui/dist`), xterm from npm. Components: vault unlock, host sidebar
  (groups + search + click-to-connect + edit/delete), host form, session tabs
  (close + duplicate), multi-window.
- **CI** — builds the frontend and installs Tauri's Linux deps before cargo.

**Verified:** `cargo test` (core), `cargo build`/`clippy`/`fmt`, `npm run build`
all pass; the app launches and renders. **Not yet verified by me:** the live
click-through (create vault → add host → connect → tabs → windows) needs the
real window, which I can't screenshot for a dev build — owner to click-test.

**Decisions locked:** frontend = Svelte + Vite; secrets = one encrypted vault
file (`vault.dat`, cocoon, master password).

**Next:** owner click-tests Phase 2; then Phase 3 (theming + full background
controls + host export) after review.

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
