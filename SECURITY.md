# Security Policy

- Spool operates only on an explicitly supplied trusted local Git worktree root.
- Read-only inspection uses `bd-git` (`gix` with isolated config and `bail_if_untrusted(true)`).
- Write operations (stage, unstage, discard, commit, branch switch/create) require explicit user action, validate relative paths and ref names, and never run automatically on startup or refresh.
- Destructive worktree discards require a reviewed, current unstaged tracked diff and explicit `y` confirmation. Stale, binary, opaque and staged reviews are rejected; Enter does not approve destruction. The final Git checkout is not atomic with the review recheck.
- All untrusted repository text (filenames, commit messages, diff lines) is sanitized by `bd-ui` before rendering to the terminal.


- The Git actions menu is read-only until a resolved operation is reviewed and
  confirmed. A normal push never forces. Rewriting a remote branch requires
  separate `!` confirmation and an exact upstream lease; moved remote tips
  are refused. No unbounded or automatic remote sync.
- Git runs with normal trusted-repository configuration and terminal
  authentication after releasing the UI. Remote URLs are not shown in
  review dialogs. Editing an explicitly selected regular path uses the
  configured executable, without shell expansion; symlinks are refused.
- Stash/abort/side replacement can discard work only after explicit review.
  Merge/rebase/pull and stash application refuse a dirty worktree. The exact
  review guard is not atomic with the following Git operation.
