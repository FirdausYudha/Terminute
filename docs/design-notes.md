# Design notes

Tracks where every borrowed element comes from and under which license, and
records the clean-room decisions. Checked against the clean-room rules before
each release. This is a practical guide, not legal advice.

## Clean-room statement

This project is designed from general SSH-client conventions only. Nothing is
decompiled, traced, pixel-matched, or copied from Termius - no code, assets,
strings, CSS, icons, color palettes, or wording. Wireframes and specs are
original.

## Name

- **Terminute** (crates `terminute-*`).
- Private project, so no trademark search is needed. If this is ever published,
  run one first (note the `Term-` prefix echoes `Termius`).

## Asset provenance

| Element | Source | License | Status |
|---------|--------|---------|--------|
| Icons | [Lucide](https://lucide.dev) | ISC | planned (Phase 1+) |
| Terminal font | JetBrains Mono | OFL-1.1 | planned |
| UI font | Inter | OFL-1.1 | planned |
| Color palette | original | - | TODO (Phase 3) |
| App logo/icon | original | - | TODO |

Update this table as real assets are added; every row names a source and
license before it ships.

## Deliberate differences from Termius

Similar in workflow, distinct in identity:

- A different accent color and neutral palette (original, defined in Phase 3).
- A top command bar instead of copying Termius's layout details.
- A different host-card design.
- A theme system as a first-class feature, not a small settings page.

## Fair to use vs. must be original

| Area | Fine (generic conventions) | Must be original |
|------|----------------------------|------------------|
| Layout | Host list in a left sidebar, session tabs, split panes, command palette | Exact proportions/spacing copied from screenshots |
| Visual style | Dark/light themes, rounded cards, terminal in the main area | Palette, gradients, shadows, illustration style |
| Icons/logo | A permissive set such as Lucide (ISC) | Any Termius mark or lookalike; our own icon and name |
| Typography | System and open fonts (JetBrains Mono, Inter) | Fonts/type scales taken from Termius |
| Text | Standard terms: Host, Group, Snippet, Port Forwarding, SFTP | Copied labels, onboarding/marketing copy, error messages |
| Branding | A descriptive tagline | The name Termius or similar/confusing names |

## Background controls (planned)

The custom background is a headline feature. Target controls (the terminal area
and the workspace each get their own, independent):

- **Image**: PNG, JPEG, animated GIF; loaded from a local path (copied into the
  app data folder, never fetched from a URL).
- **Fit / positioning**: cover, contain, tile; alignment (center, top-left, …)
  and scale.
- **Dim** (opacity) and **blur**.
- **Vignette**: edge darkening for text readability.
- **Tint overlay**: a color wash with adjustable strength.
- Guardrails: size warning for large files, GIF pause when unfocused / on
  battery saver, one-click "background off".

Status (Phase 3, shipped): image (picked via native dialog, copied into app
data, shown over the asset protocol), fit/positioning, dim (opacity), blur,
vignette, and tint are all wired, live-editable in Settings and saved to
`appearance.json`. One-click off = clear the image (the dark-blue gradient
shows). Deferred: GIF pause-on-blur/battery (a CSS-background GIF can't be
paused), large-file handling beyond the 15 MB reject.

## Decisions (resolved in Phase 2)

- **Frontend framework: Svelte + Vite.** Builds to `ui/dist` (git-ignored);
  xterm.js from npm.
- **Vault format: one encrypted file.** `vault.dat` in the app data dir, the
  whole vault (groups + hosts + secrets) sealed with a master password via the
  `cocoon` crate (pbkdf2 KDF + ChaCha20-Poly1305/AES-GCM - no hand-rolled
  crypto). Secrets are decrypted only in the backend and never sent to the UI;
  the frontend sees a secret-free `HostMeta`. There is no master-password
  recovery by design.

## Resolved (Phase 3)

- **Theming: full app theming.** App chrome (CSS-var seam) + terminal palette +
  fonts, stored in `appearance.json` outside the vault; 3 bundled presets.
- **Host export: both.** A shareable JSON with secrets stripped, or a
  password-encrypted `.tvault` backup (the whole vault, same `cocoon` seal).
  Import reads either and merges with fresh ids.

## Resolved (Phase 4)

- **One multiplexed connection.** `terminute-ssh::connect()` returns a
  `Connection` holding an `Arc<Handle>`; shells, SFTP, and forwards are opened on
  it (russh channel methods take `&self`). SFTP and forwards each use their own
  dedicated connection, re-resolving credentials from the backend vault.
- **SFTP: full file manager** via `russh-sftp` (not hand-rolled - the SFTP packet
  protocol is large). Whole-file `read`/`write` for transfers for now (large
  files buffer in memory; stream later if needed).
- **Port forwarding: local + remote + dynamic (SOCKS5).** SOCKS5 CONNECT (no
  auth) is hand-parsed (~60 lines, no dependency). **All listeners bind
  `127.0.0.1`** - tunnels are never exposed to the LAN; remote forwards bind the
  server's loopback (widening needs `GatewayPorts` on the server).
- **Snippets: global**, in a plain `snippets.json` outside the vault (not secret).
  Per-host snippets deferred.
- **Secrets stay in the backend.** SFTP/forward handles are keyed by opaque ids;
  no secret is sent to the UI. Up/downloads use native file dialogs (no arbitrary
  FS path from the frontend).
