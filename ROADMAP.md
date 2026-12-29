# Roadmap

The ordinary local and configured-remote workflow is implemented: file/hunk
stage and unstage, commits/amend, branch creation/switch/track/delete, commit
diff inspection, fetch/fast-forward pull/push, exact-lease rewrite, stashes,
local tags, merge/rebase/cherry-pick/revert and conflict recovery.

Further work:
- Interactive rebase ordering, squash/fixup and commit message rewriting.
- Dedicated remote/config and worktree management; remote tags and deletion.
- Deeper diff grammar highlighting and faster very large repository views.
- Physical terminal/multiplexer and live SSH/HTTPS authentication testing.
