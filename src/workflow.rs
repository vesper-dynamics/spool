//! Git workflow menu. All effects belong to bd-git reviewed plans; this module
//! only translates a visible target into a typed operation.
use crate::app::{Pane, SpoolApp};
use bd_git::workflow::{Catalog, ConflictSide, Operation, Stash};

/// One menu choice, including a non-mutating inspection or tag name entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Prepare a typed Git operation.
    Run(Operation),
    /// Enter a tag name for this exact commit.
    NewTag(String),
    /// Inspect stash commit changes without applying them.
    Inspect(Stash),
}
/// One visible menu row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Human-readable target/action.
    pub label: String,
    /// Typed operation.
    pub choice: Choice,
}
/// Menu state is independent of terminal width and input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    /// Available actions ordered by relevance.
    pub items: Vec<Item>,
    /// Selected row.
    pub selected: usize,
}
impl Menu {
    /// Build actions for current checkout and selection; never runs Git writes.
    pub fn new(app: &SpoolApp, state: &Catalog) -> Self {
        let mut items = Vec::new();
        let mut add = |label: String, op: Operation| {
            items.push(Item {
                label,
                choice: Choice::Run(op),
            })
        };
        if let Some(operation) = state.integration {
            if state.conflicts.is_empty() {
                add(
                    format!("Continue {}", operation.name()),
                    Operation::Continue,
                );
            }
            add(format!("Abort {}", operation.name()), Operation::Abort);
            if operation != bd_git::workflow::Integration::Merge {
                add(
                    format!("Skip current {} commit", operation.name()),
                    Operation::Skip,
                );
            }
        }
        if let Some(file) = app
            .selected_file()
            .filter(|f| app.pane == Pane::Files && state.conflicts.contains(&f.path))
        {
            add(
                format!("Restore ours: {}", file.path),
                Operation::Resolve {
                    path: file.path.clone(),
                    side: ConflictSide::Ours,
                },
            );
            add(
                format!("Restore theirs: {}", file.path),
                Operation::Resolve {
                    path: file.path.clone(),
                    side: ConflictSide::Theirs,
                },
            );
        }
        if state.integration.is_none() && state.conflicts.is_empty() {
            if let Some(upstream) = &state.upstream {
                add(
                    format!(
                        "Pull {}/{} (fast-forward only)",
                        upstream.remote,
                        upstream.reference.trim_start_matches("refs/heads/")
                    ),
                    Operation::Pull,
                );
                add("Merge cached upstream".into(), Operation::MergeUpstream);
                if state
                    .divergence
                    .is_some_and(|(ahead, behind)| ahead > 0 && behind > 0)
                {
                    add(
                        "Force push with exact lease (rewrite)".into(),
                        Operation::ForcePushWithLease,
                    );
                }
                add(
                    "Rebase onto cached upstream".into(),
                    Operation::RebaseUpstream,
                );
            }
            for remote in &state.remotes {
                add(format!("Fetch {remote}"), Operation::Fetch(remote.clone()));
                if state.branch.is_some() && state.head.is_some() {
                    add(format!("Push to {remote}"), Operation::Push(remote.clone()));
                }
            }
            if app.pane == Pane::Branches {
                for branch in &state.remote_branches {
                    add(
                        format!("Track {branch}"),
                        Operation::TrackRemote(branch.clone()),
                    );
                }
            }
            if app.snapshot.status.staged > 0 {
                add(
                    "Amend current commit (keep message)".into(),
                    Operation::Amend,
                );
            }
            if app.pane == Pane::Branches
                && let Some(branch) = app
                    .snapshot
                    .branches
                    .get(app.branch_idx)
                    .filter(|b| !b.current)
            {
                add(
                    format!("Merge {}", branch.name),
                    Operation::Merge(branch.name.clone()),
                );
                add(
                    format!("Rebase onto {}", branch.name),
                    Operation::Rebase(branch.name.clone()),
                );
                add(
                    format!("Delete merged branch {}", branch.name),
                    Operation::DeleteBranch(branch.name.clone()),
                );
            }
            if app.pane == Pane::Commits
                && let Some(commit) = app.snapshot.commits.get(app.commit_idx)
            {
                add(
                    format!("Cherry-pick {}", commit.short_id),
                    Operation::CherryPick(commit.id.clone()),
                );
                add(
                    format!("Revert {}", commit.short_id),
                    Operation::Revert(commit.id.clone()),
                );
            }
            if !state.clean && state.head.is_some() {
                add("Stash tracked changes".into(), Operation::StashSave);
            }
            for stash in &state.stashes {
                add(
                    format!("Apply {}", stash.selector),
                    Operation::StashApply(stash.clone()),
                );
                add(
                    format!("Pop {}", stash.selector),
                    Operation::StashPop(stash.clone()),
                );
                add(
                    format!("Drop {}", stash.selector),
                    Operation::StashDrop(stash.clone()),
                );
            }
            for tag in &state.tags {
                add(
                    format!("Delete local tag {tag}"),
                    Operation::TagDelete(tag.clone()),
                );
            }
        }
        for stash in &state.stashes {
            items.push(Item {
                label: format!("Inspect {}: {}", stash.selector, stash.summary),
                choice: Choice::Inspect(stash.clone()),
            });
        }
        if state.integration.is_none() && state.conflicts.is_empty() {
            let commit = if app.pane == Pane::Commits {
                app.snapshot
                    .commits
                    .get(app.commit_idx)
                    .map(|c| c.id.clone())
            } else {
                state.head.clone()
            };
            if let Some(id) = commit {
                items.push(Item {
                    label: format!("Create local tag at {}", &id[..7]),
                    choice: Choice::NewTag(id),
                });
            }
        }
        Self { items, selected: 0 }
    }
    /// Move selection without wrapping off either end.
    pub fn move_by(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.items.len().saturating_sub(1));
    }
}
