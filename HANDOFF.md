# spool · handoff

Updated 2026-12-31.

## True now

- Browse status, history and diffs; stage hunks; run everyday Git operations.
- Normal push never forces. The separate rewrite needs the exact remote state.
- The terminal is released for Git and the editor, then redrawn. `bd_terminal::runner`
  owns the event loop.

## Broken or untested

- Real remotes, tmux, mouse wheel and `NO_COLOR` are untested by a person.
- No interactive rebase ordering.

## Next

- Try it on real daily repositories, starting with read-only use.
