# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project aims
to follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) from v0.1.0.

## [Unreleased]

### Added — Phase 0 (Foundations)

- Cargo workspace with stub crates: `hearth-core`, `hearth-ssh`, `hearth-theme`,
  `hearth-app`.
- Licensing: dual MIT / Apache-2.0.
- Governance docs: `README`, `CONTRIBUTING`, `CODE_OF_CONDUCT`, `SECURITY`
  (with threat model), this changelog.
- CI (build + test on Windows and Linux, `rustfmt`, `clippy`, `cargo deny`,
  `cargo audit`, secret scan), `deny.toml`, and Dependabot.
- `docs/design-notes.md` (clean-room sources, working name) and
  `docs/progress.md`.
