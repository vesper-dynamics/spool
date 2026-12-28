# Checkpoint · 0.5.0-dev

Initial public implementation of **Spool**, a `lazygit`-style terminal Git UI built on `bd-git` (`gix`), `bd-ui`, `bd-terminal`, `bd-theme`, and `bd-search`.

## Verified

- `./scripts/check` passes (`cargo fmt`, `cargo clippy -D warnings`, `cargo test`, `cargo doc -D warnings`, `--help`).
- Headless fixtures verify repository snapshot loading, in-place vs. unified diff rendering, file staging and explicit reviewed discard. The discard tests reject stale content before and after confirmation, staged/opaque views and bare Enter; a valid reviewed discard preserves the staged index.

## Open for workstation testing

- Interactive physical terminal checks (resizing, mouse wheel scrolling, `Ctrl+Z` suspend/resume inside `weft` and tmux, monochrome/`NO_COLOR` readability).
