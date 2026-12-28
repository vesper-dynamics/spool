# Spool

<img align="right" src="assets/repo-mark.svg" alt="Spool repository mark: Git branch paths and revision nodes" width="96" height="96">

A fast, `lazygit`-style terminal Git interface for Linux with **in-place inline diffs**, built in pure Rust on **`gix`** (`bd-git`), **`bd-ui`**, and **`bd-terminal`**.

[Build & run](#quick-start) · [Checks](scripts/check) · [Development checkpoint](HANDOFF.md) · [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon)

**Status:** `0.5.0-dev` · Pure Rust · `#![forbid(unsafe_code)]` · `#![deny(missing_docs)]`

```text
┌─ Spool · main · +2 / ~3 ─────────────────────────────────────── [IN-PLACE] ─┐
├─ Files (3) ───────────┬─ Diff · src/diff.rs (unstaged) ─────────────────────┤
│ > [ M] src/diff.rs    │ @@ -12,4 +12,4 @@                                   │
│   [M ] src/lib.rs     │  12  fn greet(name user: &str) {                    │
│   [??] README.md      │  13      println!("Hello, {name user}");            │
├─ Branches (2) ────────┤  14  }                                              │
│ * main                │                                                     │
│   feature/spool       │                                                     │
├─ Commits (24) ────────┤                                                     │
│   2167472 Wire local… │                                                     │
│   c566fed Initial sn… │                                                     │
└───────────────────────┴─────────────────────────────────────────────────────┘
  Tab Pane  j/k Move  Space Stage  d In-Place/Unified  c Commit  / Filter  ? Help  q Quit
```

## Why Spool

- **In-place inline diffs by default (GitComet / difftastic style):** Instead of showing every edited line twice as separate `-` and `+` rows, Spool pairs modified lines and highlights the exact removed and inserted code tokens **in place** on a single line. Press `d` anytime to toggle classic unified `-`/`+` view.
- **Shared Git core with Synweft:** All `gix` inspection, token-level diffing, and validated Git operations live in [`bd-git`](https://github.com/vesper-dynamics/bd-git/blob/main/README.md) so terminal (`spool`) and desktop (`synweft`) views stay 100% consistent.
- **Seamless terminal handoff:** Uses `bd-terminal` (`Screen` + `Signals`) and `bd-ui`'s incremental cell diffing—preserving scrollback, restoring raw/alternate-screen modes on exit or `SIGTERM`, and handling `Ctrl+Z` suspend/resume cleanly inside `weft`, Bash, or tmux.
- **Zero-unsafe, offline-first:** No network access, no background daemon, and 100% headless-testable UI state.

## Quick start

Keep `bd-git`, `bd-ui`, `bd-terminal`, `bd-theme`, and `bd-search` alongside this checkout. Requires Rust 1.100.1 on Linux.

```sh
# Open the current Git worktree
cargo run --locked

# Open an explicit worktree in unified diff mode
cargo run --locked -- --mode unified /path/to/repo
```

## Keybindings

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab` or `1` / `2` / `3` | Switch between **Files**, **Branches**, and **Commits** panes |
| `j` / `k` or `↑` / `↓` | Navigate rows in the active pane |
| `J` / `K` or `PgDn` / `PgUp` or Mouse Wheel | Scroll the diff viewer |
| `Space` | Stage or unstage the selected file |
| `a` / `A` | Stage all / Unstage all changes |
| `s` | Toggle between **Unstaged** and **Staged** diff for the selected file |
| `d` | Toggle **In-Place** inline diff ↔ **Unified** `-`/`+` diff |
| `c` | Open commit message dialog (`Enter` commits, `Esc` cancels) |
| `n` | Create and switch to a new branch |
| `Enter` (on Branches) | Checkout the selected local branch |
| `x` | Discard the reviewed unstaged tracked-file diff (explicit `y` confirms; `n` or Esc cancels) |
| `/` | Live fuzzy file filter powered by `bd-search` |
| `r` | Refresh repository snapshot via `gix` |
| `?` | Toggle help overlay |
| `Ctrl+Z` | Suspend cleanly and restore terminal state |
| `q` / `Ctrl+C` | Exit and restore terminal state |

The discard action refuses staged, opaque or stale reviews. It checks the path's current diff, status and branch/HEAD again before the Git checkout. A concurrent change during the checkout itself remains outside that review check.

## Architecture

- [`src/app.rs`](src/app.rs): Headless `SpoolApp` state machine (panes, selection, fuzzy filtering, modals, and `bd-git` actions).
- [`src/view.rs`](src/view.rs): Pure `bd-ui::Canvas` renderer using `status_bar`, `badge`, `spans`, `keybar`, `Frame`, `dialog`, and `scroll_track`.
- [`src/main.rs`](src/main.rs): Thin `bd-terminal` event loop owning raw mode, alternate screen, mouse scroll, and POSIX signals.

## Verify

```sh
./scripts/check
```

See [AGENTS.md](AGENTS.md), [SECURITY.md](SECURITY.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [ROADMAP.md](ROADMAP.md).
