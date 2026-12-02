# Design notes

Tracks where every borrowed element comes from and under which license, and
records the clean-room decisions. Checked against the clean-room rules before
each release. This is a practical guide, not legal advice.

## Clean-room statement

This project is designed from general SSH-client conventions only. Nothing is
decompiled, traced, pixel-matched, or copied from Termius — no code, assets,
strings, CSS, icons, color palettes, or wording. Wireframes and specs are
original.

## Working name and trademark

- **Working codename:** `Hearth` (crates `hearth-*`). **Provisional.**
- **Trademark check:** _not yet done._ Before the first public release, run a
  trademark search for the final name (USPTO TESS, EUIPO, and a general web +
  package-registry search for crates.io / npm / GitHub collisions). Record the
  result here.
- The name must not be `Termius`, a similar spelling, or a confusingly similar
  mark. A descriptive tagline ("an SSH client") is fine.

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

## Open decisions (carried from the project plan)

- Final project name (+ trademark result).
- Frontend framework: Svelte (default) or switch.
- Vault format: single encrypted file (default) or encrypted SQLite.
- First public release: Windows + Linux together, or Linux first.
- End-to-end encrypted sync after v1.0: yes/no.
