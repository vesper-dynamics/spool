# Spool

<img align="right" src="assets/repo-mark.svg" alt="Spool repository mark: Git branch paths and revision nodes" width="96" height="96">

**A fast terminal Git workspace with token-level inline diffs.** Browse files, branches and commits without leaving your terminal; stage a file or hunk, review what changed, commit, synchronize remotes and manage local history when ready. Built in Rust on the same Git engine as bd-vcs.

[Build & run](#quick-start) · [Checks](scripts/check) · [Development checkpoint](HANDOFF.md) · [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon)

**Status:** `0.5.0-dev` · Pure Rust · `#![forbid(unsafe_code)]` · `#![deny(missing_docs)]`

![Spool showing changes in a sample renderer](assets/screenshots/main.png)

*Actual Spool terminal UI over a disposable example Git repository. The token-level in-place diff highlights removed and added text; no private repository data is shown.*



## Why Spool

- **In-place inline diffs by default (GitComet / difftastic style):** Instead of showing every edited line twice as separate `-` and `+` rows, Spool pairs modified lines and highlights the exact removed and inserted code tokens **in place** on a single line. Press `d` anytime to toggle classic unified `-`/`+` view.
- **Shared Git core with bd-vcs:** All `gix` inspection, token-level diffing, and validated Git operations live in [`bd-git`](https://github.com/vesper-dynamics/bd-git/blob/main/README.md) so terminal (`spool`) and desktop (`bd-vcs`) views use the same Git inspection and action contracts.
- **Seamless terminal handoff:** Uses `bd-terminal` (`Screen` + `Signals`) and `bd-ui`'s incremental cell diffing—preserving scrollback, restoring raw/alternate-screen modes on exit or `SIGTERM`, and handling `Ctrl+Z` suspend/resume cleanly inside `weft`, Bash, or tmux.
- **Zero-unsafe, offline-first:** No network until an explicitly reviewed Git sync action, no background daemon, and headless-testable UI state.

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
| `[` / `]`, `h` | Select a hunk; stage or unstage it according to the diff view |
| `g` | Context-sensitive Git actions (sync, history, stashes, tags, conflicts) |
| `e` | Edit selected regular file in VISUAL/EDITOR (default micro) |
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

## Everyday Git workflow

Open the **Git actions** menu with `g`. Use arrow keys or `j/k` and Enter
to review; `y` confirms and Esc cancels. Select a branch or commit first to
get its relevant history actions. The normal path is:

- Fetch a configured remote, pull the configured upstream **fast-forward only**,
  push the current branch (first push sets its upstream), and track a cached
  remote branch from the Branches pane.
- Stage/unstage files or hunks, commit, amend staged changes, merge/rebase onto
  a local branch or cached upstream, cherry-pick/revert a selected commit,
  delete merged branches, and create/delete local tags.
- Save tracked changes to a stash; inspect its diff, apply, pop, or drop it.
  Untracked files stay untouched when saving a stash.
- Unmerged files show `!!`. Use `e` to edit, or review a Git index side in
  the action menu; Space stages an explicit resolution. Use the menu to
  continue, abort, or skip a stopped operation where Git supports it.

Normal push cannot force. If the cached upstream diverged after a history
rewrite, the menu offers a separately reviewed **force-with-lease** action
with the exact cached remote commit. It requires `!`, not `y`. This can
rewrite published history and will be refused if the remote moved.

Spool releases raw/alternate-screen mode while a reviewed Git operation or
editor runs; normal Git authentication, hooks, progress and errors use the
terminal. Advanced operations use the system Git executable. It does not
fetch on startup/refresh. Integrations and stash apply require a clean
worktree; review guards refuse stale input. Large comparisons above the
bounded read cap, non-UTF-8 paths and unsupported Git states can require
the CLI. Interactive rebase ordering, arbitrary refspecs and remote
configuration management are not provided by this UI.

## Architecture

- [`src/app.rs`](src/app.rs): Headless `SpoolApp` state machine (panes, selection, fuzzy filtering, modals, and `bd-git` actions).
- [`src/view.rs`](src/view.rs): Pure `bd-ui::Canvas` renderer using `status_bar`, `badge`, `spans`, `keybar`, `Frame`, `dialog`, and `scroll_track`.
- [`src/workflow.rs`](src/workflow.rs): Visible, typed Git action menu; review and effects are owned by bd-git.
- [`src/main.rs`](src/main.rs): Command line and a thin adapter to `bd_terminal::runner`, which owns raw mode, the alternate screen, and POSIX signals; deliberate foreground handoff for Git and editor commands.

## Verify

```sh
./scripts/check
```

See [AGENTS.md](AGENTS.md), [SECURITY.md](SECURITY.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [ROADMAP.md](ROADMAP.md).
