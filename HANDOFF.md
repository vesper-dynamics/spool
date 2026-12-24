# Checkpoint · 0.5.0-dev

Initial public implementation of **Spool**, a `lazygit`-style terminal Git UI built on `bd-git` (`gix`), `bd-ui`, `bd-terminal`, `bd-theme`, and `bd-search`.

## Verified

- `./scripts/check` passes (`cargo fmt`, `cargo clippy -D warnings`, `cargo test`, `cargo doc -D warnings`, `--help`).
- Headless unit tests verify repository snapshot loading, in-place vs. unified diff rendering, file staging/unstaging, fuzzy filtering, commit dialog, and branch creation against disposable Git fixtures.

## Open for workstation testing

- Interactive physical terminal checks (resizing, mouse wheel scrolling, `Ctrl+Z` suspend/resume inside `weft` and tmux, monochrome/`NO_COLOR` readability).
