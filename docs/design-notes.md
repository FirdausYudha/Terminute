# Design notes

Tracks where every borrowed element comes from and under which license, and
records the clean-room decisions. Checked against the clean-room rules before
each release. This is a practical guide, not legal advice.

## Clean-room statement

This project is designed from general SSH-client conventions only. Nothing is
decompiled, traced, pixel-matched, or copied from Termius — no code, assets,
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
| Color palette | original | — | TODO (Phase 3) |
| App logo/icon | original | — | TODO |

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

Spike status: image + dim (opacity) + blur are wired from `config.json`.
Vignette, fit/positioning, and tint are not built yet.

## Decisions (resolved in Phase 2)

- **Frontend framework: Svelte + Vite.** Builds to `ui/dist` (git-ignored);
  xterm.js from npm.
- **Vault format: one encrypted file.** `vault.dat` in the app data dir, the
  whole vault (groups + hosts + secrets) sealed with a master password via the
  `cocoon` crate (pbkdf2 KDF + ChaCha20-Poly1305/AES-GCM — no hand-rolled
  crypto). Secrets are decrypted only in the backend and never sent to the UI;
  the frontend sees a secret-free `HostMeta`. There is no master-password
  recovery by design.

## Open decisions

- Host export (Phase 3): metadata-only, or an encrypted bundle that includes
  secrets. Leaning encrypted bundle, since the vault already holds secrets.
