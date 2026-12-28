# Security Policy

- Spool operates only on an explicitly supplied trusted local Git worktree root.
- Read-only inspection uses `bd-git` (`gix` with isolated config and `bail_if_untrusted(true)`).
- Write operations (stage, unstage, discard, commit, branch switch/create) require explicit user action, validate relative paths and ref names, and never run automatically on startup or refresh.
- Destructive worktree discards require a reviewed, current unstaged tracked diff and explicit `y` confirmation. Stale, binary, opaque and staged reviews are rejected; Enter does not approve destruction. The final Git checkout is not atomic with the review recheck.
- All untrusted repository text (filenames, commit messages, diff lines) is sanitized by `bd-ui` before rendering to the terminal.
