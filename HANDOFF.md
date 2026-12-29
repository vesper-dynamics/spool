# Checkpoint · 0.5.0-dev

Initial public implementation of **Spool**, a `lazygit`-style terminal Git UI built on `bd-git` (`gix`), `bd-ui`, `bd-terminal`, `bd-theme`, and `bd-search`.

## Verified

- `./scripts/check` passes (`cargo fmt`, `cargo clippy -D warnings`, `cargo test`, `cargo doc -D warnings`, `--help`).
- Headless fixtures verify repository snapshot loading, in-place vs. unified diff rendering, file staging and explicit reviewed discard. The discard tests reject stale content before and after confirmation, staged/opaque views and bare Enter; a valid reviewed discard preserves the staged index.

## Open for workstation testing

- Interactive physical terminal checks (resizing, mouse wheel scrolling, `Ctrl+Z` suspend/resume inside `weft` and tmux, monochrome/`NO_COLOR` readability).


## Everyday workflow checkpoint
`g` opens a context-sensitive Git actions menu. Selected local branches and
commits expose integration and history operations; cached remote branches
can be tracked. A distinct reviewed force-with-lease command refuses changed
remote tips, normal push never forces. Stash save/inspect/apply/pop/drop and
local tag creation/deletion work; conflicts are marked, can be restored from
an exact side or opened via the configured editor, then explicitly staged.
Hunks can now be unstaged in the staged diff. Git and editor operations release
the terminal/signal lease and redraw on return.

Strict checks cover 13 shared Git tests and six Spool tests, plus real
PTY menu/cancellation, reviewed stash/apply, editor handoff, local bare
remote push and clean exit. Shared Git fixtures exercise real fetch, pull,
push, rejection of divergence and stale lease, merge/rebase conflict
recovery, cherry-pick, revert, amend, tracking branches and tag/stash changes.
Only disposable repositories were used. Physical terminal, live network
authentication and interactive rebase ordering remain unverified/not provided.
