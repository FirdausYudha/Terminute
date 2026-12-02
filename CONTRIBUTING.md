# Contributing

Thanks for your interest. A few rules keep this project shareable and safe.

## Clean-room (non-negotiable)

This is an original project, **not** a Termius derivative. Do **not** decompile,
patch, trace, pixel-match, or copy anything from Termius — code, assets,
strings, CSS, icons, color palettes, or wording. Design from general SSH-client
conventions only. See [docs/design-notes.md](docs/design-notes.md).

## Never commit secrets

No real hosts, keys, tokens, passwords, or personal vault data — ever. Test
fixtures use throwaway credentials only. CI runs a secret scanner; it will fail
the build if secrets are detected.

## Code

- Work in **small, reviewable commits**. One logical change per commit.
- Every feature ships with **tests** and a **docs** entry.
- Application crates keep `#![forbid(unsafe_code)]`. Any exception needs a
  written justification in the PR description.
- Before opening a PR, make sure these pass locally:

  ```sh
  cargo fmt --all
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

## Security

Found a vulnerability? **Do not open a public issue.** See
[SECURITY.md](SECURITY.md) for the private reporting route.

## Conduct

By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).
