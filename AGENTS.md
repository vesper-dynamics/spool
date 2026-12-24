# Working on Spool

Spool is a `lazygit`-style terminal Git interface for Baby Dragon built on `bd-git` (`gix`), `bd-ui`, `bd-terminal`, `bd-theme`, and `bd-search`.

## Start with one behavior

1. Check `git status --short --branch` and recent commits. Read [README.md](README.md) and [HANDOFF.md](HANDOFF.md).
2. Keep `src/app.rs` (pure state machine) and `src/view.rs` (headless `bd-ui::Canvas` renderer) completely independent of terminal I/O so every interaction is unit-testable without a PTY.
3. Keep all Git inspection, inline diff computation, and validated mutations in `bd-git` so `spool` and `synweft` share one authoritative Git engine.
4. Preserve seamless terminal state handoff: `src/main.rs` owns `bd_terminal::Screen` and `Signals` (`Ctrl+Z` suspend/resume, `SIGWINCH`, `SIGTERM`, clean alternate-screen restoration).
5. Run `./scripts/check` before committing. Never weaken a test or lint to land a patch. Commit cleanly with `Agent:` trailers.
