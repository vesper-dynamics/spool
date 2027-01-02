# Working on spool

A `lazygit`-style terminal Git interface.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [src/app.rs](src/app.rs), [src/view.rs](src/view.rs) and [src/main.rs](src/main.rs).

**Rules here**

- `src/app.rs` (state) and `src/view.rs` (drawing) never touch terminal I/O.
- Git inspection, diffs and validated mutations stay in bd-git, shared with bd-vcs.
- `src/main.rs` adapts the application to `bd_terminal::runner`, which owns the screen and signals, and runs Git and the editor in its handoff.
