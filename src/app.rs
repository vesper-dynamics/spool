//! Headless state machine for Spool. Owns pane focus, selection, fuzzy file
//! filtering, in-place diff state, and explicit `bd-git` actions without any
//! terminal I/O so every behavior is deterministically unit-testable.
use crate::workflow::{Choice, Menu};
use bd_git::{
    FileDiff, FileEntry, RepoSnapshot,
    workflow::{Catalog, Operation, Review, catalog, prepare},
};
use bd_search::Query;
use bd_terminal::{Gesture, Key, Mouse};
use bd_theme::{Depth, Design, Theme};
use std::path::{Path, PathBuf};

/// Left-hand navigation pane currently holding keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Changed, staged, and untracked files.
    Files,
    /// Local branches.
    Branches,
    /// Recent commit history.
    Commits,
}

impl Pane {
    /// Cycle forward through panes (`Tab`).
    pub const fn next(self) -> Self {
        match self {
            Self::Files => Self::Branches,
            Self::Branches => Self::Commits,
            Self::Commits => Self::Files,
        }
    }

    /// Cycle backward through panes (`Shift+Tab`).
    pub const fn prev(self) -> Self {
        match self {
            Self::Files => Self::Commits,
            Self::Branches => Self::Files,
            Self::Commits => Self::Branches,
        }
    }
}

/// How modified lines are rendered in the diff pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffMode {
    /// GitComet / difftastic-style in-place token highlighting on one line.
    InPlace,
    /// Classic unified `-` / `+` line pairs.
    Unified,
}

impl DiffMode {
    /// Short display badge label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::InPlace => "IN-PLACE",
            Self::Unified => "UNIFIED",
        }
    }

    /// Toggle between in-place and unified diff rendering.
    pub const fn toggle(self) -> Self {
        match self {
            Self::InPlace => Self::Unified,
            Self::Unified => Self::InPlace,
        }
    }
}

/// Active modal or input mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Normal multi-pane navigation.
    Browse,
    /// Live fuzzy file filter (`/`).
    Filter,
    /// Commit message entry dialog (`c`).
    Commit(String),
    /// New branch name entry dialog (`n`).
    NewBranch(String),
    /// Confirmation prompt before discarding unstaged changes (`x`).
    ConfirmDiscard(FileDiff),
    /// Centered keyboard help overlay (`?`).
    Help,
    /// Reviewed Git command menu.
    Workflows(Menu),
    /// Explicit approval for a resolved operation.
    ConfirmWorkflow(Review, u16),
    /// New tag name and exact commit ID.
    NewTag(String, String),
    /// Read-only stash inspection.
    InspectStash(String),
}

/// Result returned to the terminal event loop after processing one key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Redraw the current frame.
    Draw,
    /// Reload the repository snapshot from `bd-git` and redraw.
    Refresh,
    /// Exit Spool cleanly and restore terminal state.
    Quit,
    /// Suspend Spool (`Ctrl+Z`), releasing and reacquiring the terminal cleanly.
    Suspend,
    /// Ignore event without redrawing.
    Ignore,
    /// Release terminal ownership and execute the approved Git operation.
    ExecuteWorkflow,
    /// Release the terminal and open the explicitly selected file in the editor.
    EditFile,
}

/// Complete headless state for one Spool terminal session.
pub struct SpoolApp {
    /// Validated local Git worktree root.
    pub root: PathBuf,
    /// Most recent `gix` repository snapshot.
    pub snapshot: RepoSnapshot,
    /// Local workflow state; absence means the read failed, not clean.
    pub workflow: Option<Catalog>,
    pending_workflow: Option<Review>,
    pending_editor: Option<String>,
    /// Currently focused left pane.
    pub pane: Pane,
    /// Active input or modal mode.
    pub mode: Mode,
    /// Active diff rendering style (in-place by default).
    pub diff_mode: DiffMode,
    /// Whether the diff pane inspects staged (`true`) or unstaged (`false`) changes.
    pub staged_diff: bool,
    /// Live fuzzy filter string for the Files pane.
    pub filter: String,
    /// Selected index in the filtered Files list.
    pub file_idx: usize,
    /// Selected index in the Branches list.
    pub branch_idx: usize,
    /// Selected index in the Commits list.
    pub commit_idx: usize,
    /// Vertical scroll offset in the diff pane.
    pub diff_scroll: usize,
    /// Selected hunk index for single-hunk staging (`[` / `]` and `h`).
    pub hunk_idx: usize,
    /// Cached diff for the currently selected file.
    pub current_diff: Option<FileDiff>,
    /// Cached commit-to-commit diffs when browsing the Commits pane.
    pub commit_diffs: Vec<FileDiff>,
    /// Transient status notice shown in the top/bottom bar.
    pub notice: Option<String>,
    /// Resolved color theme.
    pub theme: Theme,
    /// Terminal color capability depth.
    pub depth: Depth,
    /// Monochrome / `NO_COLOR` flag.
    pub monochrome: bool,
}

impl SpoolApp {
    /// Open a trusted Git worktree at `root` and load its initial `gix` snapshot.
    pub fn open(
        root: impl AsRef<Path>,
        diff_mode: DiffMode,
        theme: Theme,
        depth: Depth,
        monochrome: bool,
    ) -> Result<Self, bd_git::Error> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|_| bd_git::Error::Open)?;
        let snapshot = bd_git::inspect_full(&root, 80)?;
        let workflow = catalog(&root).ok();
        let mut app = Self {
            root,
            snapshot,
            workflow,
            pending_workflow: None,
            pending_editor: None,
            pane: Pane::Files,
            mode: Mode::Browse,
            diff_mode,
            staged_diff: false,
            filter: String::new(),
            file_idx: 0,
            branch_idx: 0,
            commit_idx: 0,
            diff_scroll: 0,
            hunk_idx: 0,
            current_diff: None,
            commit_diffs: Vec::new(),
            notice: None,
            theme,
            depth,
            monochrome,
        };
        app.include_conflicts();
        app.reload_diff();
        Ok(app)
    }

    /// Resolve the `bd-theme::Design` snapshot for `bd-ui::Canvas`.
    pub fn design(&self) -> Design {
        Design::from(self.theme.resolve(self.monochrome)).resolve(if self.monochrome {
            Depth::Mono
        } else {
            self.depth
        })
    }

    /// Return files matching the active `bd-search` filter query.
    pub fn visible_files(&self) -> Vec<&FileEntry> {
        if self.filter.trim().is_empty() {
            return self.snapshot.files.iter().collect();
        }
        let Ok(query) = Query::parse(&self.filter) else {
            return Vec::new();
        };
        self.snapshot
            .files
            .iter()
            .filter(|entry| query.find(&entry.path).is_some())
            .collect()
    }

    /// Currently selected file entry, if any.
    pub fn selected_file(&self) -> Option<&FileEntry> {
        let files = self.visible_files();
        files
            .get(self.file_idx.min(files.len().saturating_sub(1)))
            .copied()
    }

    /// Refresh the repository snapshot from `bd-git` while preserving selection where possible.
    pub fn refresh(&mut self) {
        let prior_path = self.selected_file().map(|f| f.path.clone());
        self.workflow = catalog(&self.root).ok();
        match bd_git::inspect_full(&self.root, 80) {
            Ok(snap) => {
                self.snapshot = snap;
                self.include_conflicts();
                let files = self.visible_files();
                if let Some(prev) = prior_path
                    && let Some(pos) = files.iter().position(|f| f.path == prev)
                {
                    self.file_idx = pos;
                } else {
                    self.file_idx = self.file_idx.min(files.len().saturating_sub(1));
                }
                self.branch_idx = self
                    .branch_idx
                    .min(self.snapshot.branches.len().saturating_sub(1));
                self.commit_idx = self
                    .commit_idx
                    .min(self.snapshot.commits.len().saturating_sub(1));
                self.reload_diff();
            }
            Err(_) => {
                self.include_conflicts();
                self.notice = Some("Failed to refresh Git snapshot".into());
            }
        }
    }

    fn include_conflicts(&mut self) {
        if let Some(c) = &self.workflow {
            for path in &c.conflicts {
                if !self.snapshot.files.iter().any(|f| &f.path == path) {
                    self.snapshot.files.push(FileEntry {
                        path: path.clone(),
                        staged: None,
                        worktree: Some(bd_git::ChangeKind::Modified),
                    });
                }
            }
        }
    }

    fn prepare_workflow(&mut self, operation: Operation) -> Action {
        match prepare(&self.root, operation) {
            Ok(review) => self.mode = Mode::ConfirmWorkflow(review, 0),
            Err(_) => {
                self.mode = Mode::Browse;
                self.notice =
                    Some("Action unavailable: check worktree, conflicts, and target".into());
            }
        }
        Action::Draw
    }

    /// Execute a separately confirmed, single-use operation. Main releases
    /// the terminal and signal lease first so normal Git auth/progress works.
    pub fn execute_pending(&mut self) {
        let Some(review) = self.pending_workflow.take() else {
            return;
        };
        let title = review.title().to_owned();
        let result = review.execute();
        self.refresh();
        self.notice = Some(match result {
            Ok(()) => format!("{title} complete"),
            Err(bd_git::Error::Stale) => "Action cancelled: reviewed repository changed".into(),
            Err(_) => format!("{title} did not complete; check Git output and conflicts"),
        });
    }

    /// Take the explicitly selected editor path once, revalidating its root.
    pub fn take_editor_file(&mut self) -> Option<PathBuf> {
        self.pending_editor
            .take()
            .and_then(|path| bd_git::editable_file(&self.root, &path).ok())
    }

    /// Recompute the in-place diff for the currently selected file or commit.
    pub fn reload_diff(&mut self) {
        self.hunk_idx = 0;
        self.diff_scroll = 0;
        if self.pane == Pane::Commits {
            self.commit_diffs = self
                .snapshot
                .commits
                .get(self.commit_idx)
                .and_then(|c| bd_git::diff_commit(&self.root, &c.id, 3).ok())
                .unwrap_or_default();
            return;
        }
        let Some(entry) = self.selected_file() else {
            self.current_diff = None;
            return;
        };
        let path = entry.path.clone();
        // Auto-select staged diff if the file only has staged changes.
        let use_staged = if self.staged_diff {
            entry.staged.is_some()
        } else {
            entry.worktree.is_none() && entry.staged.is_some()
        };
        self.staged_diff = use_staged;
        self.current_diff = bd_git::diff_file(&self.root, &path, use_staged, 3).ok();
    }

    /// Process one decoded terminal key/mouse event and return the next [`Action`].
    pub fn handle(&mut self, key: Key, page: usize) -> Action {
        self.notice = None;
        match key {
            Key::Ctrl(3) => return Action::Quit,
            Key::Ctrl(26) => return Action::Suspend,
            Key::Mouse(Mouse {
                gesture: Gesture::Scroll(delta),
                ..
            }) => {
                if delta > 0 {
                    self.diff_scroll = self.diff_scroll.saturating_add(delta as usize * 3);
                } else {
                    self.diff_scroll = self.diff_scroll.saturating_sub((-delta) as usize * 3);
                }
                return Action::Draw;
            }
            _ => {}
        }

        match &mut self.mode {
            Mode::Workflows(menu) => {
                match key {
                    Key::Esc | Key::Char('q') => self.mode = Mode::Browse,
                    Key::Down | Key::Char('j') => menu.move_by(1),
                    Key::Up | Key::Char('k') => menu.move_by(-1),
                    Key::PageDown => menu.move_by(5),
                    Key::PageUp => menu.move_by(-5),
                    Key::Enter => {
                        let Some(item) = menu.items.get(menu.selected).cloned() else {
                            return Action::Ignore;
                        };
                        match item.choice {
                            Choice::Run(op) => return self.prepare_workflow(op),
                            Choice::NewTag(id) => self.mode = Mode::NewTag(String::new(), id),
                            Choice::Inspect(stash) => {
                                match bd_git::diff_commit(&self.root, &stash.id, 3) {
                                    Ok(diffs) => {
                                        self.commit_diffs = diffs;
                                        self.diff_scroll = 0;
                                        self.mode = Mode::InspectStash(format!(
                                            "{}: {}",
                                            stash.selector, stash.summary
                                        ));
                                    }
                                    Err(_) => self.notice = Some("Could not inspect stash".into()),
                                }
                            }
                        }
                    }
                    _ => return Action::Ignore,
                }
                return Action::Draw;
            }
            Mode::ConfirmWorkflow(review, scroll) => {
                match key {
                    Key::Char(ch)
                        if (ch == '!'
                            && matches!(review.operation(), Operation::ForcePushWithLease))
                            || (matches!(ch, 'y' | 'Y')
                                && !matches!(
                                    review.operation(),
                                    Operation::ForcePushWithLease
                                )) =>
                    {
                        self.pending_workflow = Some(review.clone());
                        self.mode = Mode::Browse;
                        return Action::ExecuteWorkflow;
                    }
                    Key::Esc | Key::Char('n' | 'N') => self.mode = Mode::Browse,
                    Key::Down | Key::Char('j') => *scroll = scroll.saturating_add(1),
                    Key::Up | Key::Char('k') => *scroll = scroll.saturating_sub(1),
                    _ => return Action::Ignore,
                }
                return Action::Draw;
            }
            Mode::NewTag(name, commit) => {
                match key {
                    Key::Esc => self.mode = Mode::Browse,
                    Key::Enter => {
                        let op = Operation::TagCreate {
                            name: name.clone(),
                            commit: commit.clone(),
                        };
                        return self.prepare_workflow(op);
                    }
                    Key::Backspace => {
                        name.pop();
                    }
                    Key::Char(ch) if !ch.is_control() && !ch.is_whitespace() && name.len() < 96 => {
                        name.push(ch)
                    }
                    _ => return Action::Ignore,
                }
                return Action::Draw;
            }
            Mode::InspectStash(_) => {
                match key {
                    Key::Esc | Key::Char('q') => {
                        self.mode = Mode::Browse;
                        self.reload_diff();
                    }
                    Key::Down | Key::Char('j') => {
                        self.diff_scroll = self.diff_scroll.saturating_add(1)
                    }
                    Key::Up | Key::Char('k') => {
                        self.diff_scroll = self.diff_scroll.saturating_sub(1)
                    }
                    Key::PageDown | Key::Char('J') => {
                        self.diff_scroll = self.diff_scroll.saturating_add(page)
                    }
                    Key::PageUp | Key::Char('K') => {
                        self.diff_scroll = self.diff_scroll.saturating_sub(page)
                    }
                    Key::Char('d') => self.diff_mode = self.diff_mode.toggle(),
                    _ => return Action::Ignore,
                }
                return Action::Draw;
            }
            Mode::Help => {
                if matches!(key, Key::Esc | Key::Char('?' | 'q') | Key::Enter) {
                    self.mode = Mode::Browse;
                    return Action::Draw;
                }
                return Action::Ignore;
            }
            Mode::ConfirmDiscard(review) => {
                let review = review.clone();
                let target = review.path.clone();
                match key {
                    Key::Char('y' | 'Y') => {
                        self.mode = Mode::Browse;
                        if !self.discard_review_matches(&review) {
                            self.notice = Some("Discard cancelled: reviewed file or index changed · press r to refresh".into());
                            return Action::Draw;
                        }
                        match bd_git::discard(&self.root, &target) {
                            Ok(()) => {
                                self.notice = Some(format!("Discarded {target}"));
                                return Action::Refresh;
                            }
                            Err(_) => {
                                self.notice = Some(format!("Could not discard {target}"));
                                return Action::Draw;
                            }
                        }
                    }
                    Key::Char('n' | 'N') | Key::Esc => {
                        self.mode = Mode::Browse;
                        return Action::Draw;
                    }
                    _ => return Action::Ignore,
                }
            }
            Mode::Commit(buf) => match key {
                Key::Esc => {
                    self.mode = Mode::Browse;
                    return Action::Draw;
                }
                Key::Enter => {
                    let msg = buf.trim().to_owned();
                    self.mode = Mode::Browse;
                    if msg.is_empty() {
                        self.notice = Some("Commit message cannot be empty".into());
                        return Action::Draw;
                    }
                    match bd_git::commit(&self.root, &msg) {
                        Ok(()) => {
                            self.notice = Some(format!("Committed: {msg}"));
                            return Action::Refresh;
                        }
                        Err(_) => {
                            self.notice =
                                Some("Commit failed (stage changes & check git user)".into());
                            return Action::Draw;
                        }
                    }
                }
                Key::Backspace => {
                    buf.pop();
                    return Action::Draw;
                }
                Key::Char(ch) if !ch.is_control() && buf.len() < 240 => {
                    buf.push(ch);
                    return Action::Draw;
                }
                _ => return Action::Ignore,
            },
            Mode::NewBranch(buf) => match key {
                Key::Esc => {
                    self.mode = Mode::Browse;
                    return Action::Draw;
                }
                Key::Enter => {
                    let name = buf.trim().to_owned();
                    self.mode = Mode::Browse;
                    match bd_git::create_branch(&self.root, &name) {
                        Ok(()) => {
                            self.notice = Some(format!("Switched to new branch {name}"));
                            return Action::Refresh;
                        }
                        Err(_) => {
                            self.notice = Some(format!("Could not create branch '{name}'"));
                            return Action::Draw;
                        }
                    }
                }
                Key::Backspace => {
                    buf.pop();
                    return Action::Draw;
                }
                Key::Char(ch) if !ch.is_control() && !ch.is_whitespace() && buf.len() < 96 => {
                    buf.push(ch);
                    return Action::Draw;
                }
                _ => return Action::Ignore,
            },
            Mode::Filter => match key {
                Key::Esc => {
                    self.filter.clear();
                    self.file_idx = 0;
                    self.mode = Mode::Browse;
                    self.reload_diff();
                    return Action::Draw;
                }
                Key::Enter => {
                    self.mode = Mode::Browse;
                    self.reload_diff();
                    return Action::Draw;
                }
                Key::Backspace => {
                    self.filter.pop();
                    self.file_idx = 0;
                    self.reload_diff();
                    return Action::Draw;
                }
                Key::Char(ch) if !ch.is_control() && self.filter.len() < 96 => {
                    self.filter.push(ch);
                    self.file_idx = 0;
                    self.reload_diff();
                    return Action::Draw;
                }
                _ => return Action::Ignore,
            },
            Mode::Browse => {}
        }

        match key {
            Key::Char('q') => Action::Quit,
            Key::Char('?') => {
                self.mode = Mode::Help;
                Action::Draw
            }
            Key::Char('r') => Action::Refresh,
            Key::Char('e') if self.pane == Pane::Files => {
                if let Some(path) = self.selected_file().map(|f| f.path.clone())
                    && bd_git::editable_file(&self.root, &path).is_ok()
                {
                    self.pending_editor = Some(path);
                    Action::EditFile
                } else {
                    self.notice = Some("Select a regular worktree file to edit".into());
                    Action::Draw
                }
            }
            Key::Char('g') => {
                self.workflow = catalog(&self.root).ok();
                if let Some(state) = &self.workflow {
                    self.mode = Mode::Workflows(Menu::new(self, state));
                } else {
                    self.notice = Some("Could not read Git workflows".into());
                }
                Action::Draw
            }
            Key::Tab => {
                self.pane = self.pane.next();
                self.reload_diff();
                Action::Draw
            }
            Key::Modified(inner, mods) if *inner == Key::Tab && mods.shift => {
                self.pane = self.pane.prev();
                self.reload_diff();
                Action::Draw
            }
            Key::Char('1') => {
                self.pane = Pane::Files;
                self.reload_diff();
                Action::Draw
            }
            Key::Char('2') => {
                self.pane = Pane::Branches;
                Action::Draw
            }
            Key::Char('3') => {
                self.pane = Pane::Commits;
                self.reload_diff();
                Action::Draw
            }
            Key::Char('[') if self.pane == Pane::Files => {
                self.hunk_idx = self.hunk_idx.saturating_sub(1);
                Action::Draw
            }
            Key::Char(']') if self.pane == Pane::Files => {
                if let Some(diff) = &self.current_diff
                    && !diff.hunks.is_empty()
                {
                    self.hunk_idx = (self.hunk_idx + 1).min(diff.hunks.len() - 1);
                }
                Action::Draw
            }
            Key::Char('h') if self.pane == Pane::Files => {
                let Some(diff) = self.current_diff.clone() else {
                    return Action::Ignore;
                };
                let staged = self.staged_diff;
                let result = if staged {
                    bd_git::unstage_hunk(&self.root, &diff, self.hunk_idx, 3)
                } else if bd_git::diff_file(&self.root, &diff.path, false, 3).as_ref() != Ok(&diff)
                {
                    Err(bd_git::Error::Stale)
                } else {
                    bd_git::stage_hunk(&self.root, &diff, self.hunk_idx)
                };
                match result {
                    Ok(()) => {
                        self.notice = Some(format!(
                            "{} hunk #{}",
                            if staged { "Unstaged" } else { "Staged" },
                            self.hunk_idx + 1
                        ));
                        Action::Refresh
                    }
                    Err(bd_git::Error::Stale) => {
                        self.notice = Some("Reviewed diff changed · press r to refresh".into());
                        Action::Draw
                    }
                    Err(_) => {
                        self.notice = Some("Could not apply selected hunk".into());
                        Action::Draw
                    }
                }
            }
            Key::Char('d') => {
                self.diff_mode = self.diff_mode.toggle();
                self.notice = Some(format!("Diff mode: {}", self.diff_mode.label()));
                Action::Draw
            }
            Key::Char('s') => {
                self.staged_diff = !self.staged_diff;
                self.reload_diff();
                Action::Draw
            }
            Key::Char('/') => {
                self.pane = Pane::Files;
                self.mode = Mode::Filter;
                Action::Draw
            }
            Key::Char('c') => {
                if self.snapshot.status.staged == 0 {
                    self.notice = Some("Stage at least one file before committing (Space)".into());
                } else {
                    self.mode = Mode::Commit(String::new());
                }
                Action::Draw
            }
            Key::Char('n') => {
                self.mode = Mode::NewBranch(String::new());
                Action::Draw
            }
            Key::Char('a') => match bd_git::stage_all(&self.root) {
                Ok(()) => {
                    self.notice = Some("Staged all changes".into());
                    Action::Refresh
                }
                Err(_) => {
                    self.notice = Some("Failed to stage all".into());
                    Action::Draw
                }
            },
            Key::Char('A') => match bd_git::unstage_all(&self.root) {
                Ok(()) => {
                    self.notice = Some("Unstaged all changes".into());
                    Action::Refresh
                }
                Err(_) => {
                    self.notice = Some("Failed to unstage all".into());
                    Action::Draw
                }
            },
            Key::Char(' ') if self.pane == Pane::Files => {
                if let Some(path) = self.selected_file().map(|f| f.path.clone())
                    && self
                        .workflow
                        .as_ref()
                        .is_some_and(|c| c.conflicts.contains(&path))
                {
                    self.notice = Some(match bd_git::stage(&self.root, &path) {
                        Ok(()) => format!("Marked {path} resolved"),
                        Err(_) => format!("Could not stage {path}"),
                    });
                    return Action::Refresh;
                }

                let Some(entry) = self.selected_file() else {
                    return Action::Ignore;
                };
                let path = entry.path.clone();
                let res = if entry.worktree.is_some() {
                    bd_git::stage(&self.root, &path)
                } else {
                    bd_git::unstage(&self.root, &path)
                };
                match res {
                    Ok(()) => Action::Refresh,
                    Err(_) => {
                        self.notice = Some(format!("Stage toggle failed for {path}"));
                        Action::Draw
                    }
                }
            }
            Key::Char('x') if self.pane == Pane::Files => {
                if let Some(review) = self.current_diff.clone().filter(|diff| {
                    !self.staged_diff
                        && self
                            .selected_file()
                            .is_some_and(|entry| entry.path == diff.path)
                        && self.discard_review_matches(diff)
                }) {
                    self.mode = Mode::ConfirmDiscard(review);
                } else {
                    self.notice = Some("Discard requires a current, reviewable unstaged tracked diff · press r to refresh".into());
                }
                Action::Draw
            }
            Key::Enter if self.pane == Pane::Branches => {
                if let Some(branch) = self.snapshot.branches.get(self.branch_idx) {
                    let name = branch.name.clone();
                    if branch.current {
                        return Action::Ignore;
                    }
                    match bd_git::switch_branch(&self.root, &name) {
                        Ok(()) => {
                            self.notice = Some(format!("Switched to {name}"));
                            return Action::Refresh;
                        }
                        Err(_) => {
                            self.notice = Some(format!("Cannot switch to {name}"));
                            return Action::Draw;
                        }
                    }
                }
                Action::Ignore
            }
            Key::Down | Key::Char('j') => {
                self.move_selection(1);
                Action::Draw
            }
            Key::Up | Key::Char('k') => {
                self.move_selection(-1);
                Action::Draw
            }
            Key::Char('J') | Key::PageDown => {
                self.diff_scroll = self.diff_scroll.saturating_add(page.max(1));
                Action::Draw
            }
            Key::Char('K') | Key::PageUp => {
                self.diff_scroll = self.diff_scroll.saturating_sub(page.max(1));
                Action::Draw
            }
            _ => Action::Ignore,
        }
    }

    /// Verify the visible unstaged review again immediately before a discard.
    ///
    /// This prevents accidental edits between review and approval from being
    /// destroyed. The subsequent Git command is not an atomic compare-and-swap
    /// with this inspection; concurrent mutation during that command remains
    /// outside the guarantee.
    fn discard_review_matches(&self, review: &FileDiff) -> bool {
        let Some(entry) = self
            .snapshot
            .files
            .iter()
            .find(|file| file.path == review.path)
        else {
            return false;
        };
        if review.binary
            || review.hunks.is_empty()
            || review.worktree_fingerprint.is_none()
            || !matches!(
                entry.worktree,
                Some(bd_git::ChangeKind::Modified | bd_git::ChangeKind::Deleted)
            )
        {
            return false;
        }
        // Older bd-git inspection can report an unavailable disk file as empty.
        // For a modified (not deleted) file, require metadata to corroborate an
        // empty fingerprint; refuse unreadable or oversized content masquerading
        // as an empty file.
        if entry.worktree == Some(bd_git::ChangeKind::Modified)
            && review.worktree_fingerprint == Some(bd_git::diff::fingerprint(&[]))
            && !std::fs::symlink_metadata(self.root.join(&review.path))
                .is_ok_and(|meta| meta.is_file() && meta.len() == 0)
        {
            return false;
        }
        let Ok(snapshot) = bd_git::inspect_full(&self.root, 1) else {
            return false;
        };
        if snapshot.status.head != self.snapshot.status.head
            || snapshot.status.branch != self.snapshot.status.branch
            || !snapshot.files.iter().any(|file| file == entry)
        {
            return false;
        }
        bd_git::diff_file(&self.root, &review.path, false, 3)
            .is_ok_and(|current| current == *review)
    }

    fn move_selection(&mut self, delta: isize) {
        match self.pane {
            Pane::Files => {
                let len = self.visible_files().len();
                if len > 0 {
                    let next = (self.file_idx as isize + delta).clamp(0, (len - 1) as isize);
                    if next as usize != self.file_idx {
                        self.file_idx = next as usize;
                        self.reload_diff();
                    }
                }
            }
            Pane::Branches => {
                let len = self.snapshot.branches.len();
                if len > 0 {
                    self.branch_idx =
                        (self.branch_idx as isize + delta).clamp(0, (len - 1) as isize) as usize;
                }
            }
            Pane::Commits => {
                let len = self.snapshot.commits.len();
                if len > 0 {
                    let next =
                        (self.commit_idx as isize + delta).clamp(0, (len - 1) as isize) as usize;
                    if next != self.commit_idx {
                        self.commit_idx = next;
                        self.reload_diff();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    fn git(root: &Path, args: &[&str]) {
        assert!(
            Command::new("git")
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", root)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .current_dir(root)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }

    fn edited_fixture() -> (tempfile::TempDir, SpoolApp) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main"]);
        fs::write(root.join("tracked.txt"), "base\n").unwrap();
        git(root, &["add", "tracked.txt"]);
        git(
            root,
            &[
                "-c",
                "user.name=Tester",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "-qm",
                "Seed",
            ],
        );
        fs::write(root.join("tracked.txt"), "staged\n").unwrap();
        git(root, &["add", "tracked.txt"]);
        fs::write(root.join("tracked.txt"), "reviewed\n").unwrap();
        let app = SpoolApp::open(
            root,
            DiffMode::InPlace,
            Theme::default(),
            Depth::TrueColor,
            false,
        )
        .unwrap();
        (dir, app)
    }

    #[test]
    fn discard_requires_explicit_current_unstaged_review() {
        let (dir, mut app) = edited_fixture();
        let file = dir.path().join("tracked.txt");
        assert_eq!(app.handle(Key::Char('s'), 10), Action::Draw);
        assert!(app.staged_diff);
        assert_eq!(app.handle(Key::Char('x'), 10), Action::Draw);
        assert!(matches!(app.mode, Mode::Browse));
        assert_eq!(app.handle(Key::Char('s'), 10), Action::Draw);
        assert_eq!(app.handle(Key::Char('x'), 10), Action::Draw);
        assert!(matches!(app.mode, Mode::ConfirmDiscard(_)));
        assert_eq!(app.handle(Key::Enter, 10), Action::Ignore);
        assert_eq!(fs::read_to_string(&file).unwrap(), "reviewed\n");
        assert_eq!(app.handle(Key::Char('n'), 10), Action::Draw);
        assert!(matches!(app.mode, Mode::Browse));
        assert_eq!(app.handle(Key::Char('x'), 10), Action::Draw);
        assert_eq!(app.handle(Key::Char('y'), 10), Action::Refresh);
        assert_eq!(fs::read_to_string(&file).unwrap(), "staged\n");
    }

    #[test]
    fn discard_refuses_edits_before_or_after_opening_confirmation() {
        let (dir, mut app) = edited_fixture();
        let file = dir.path().join("tracked.txt");
        fs::write(&file, "external before dialog\n").unwrap();
        assert_eq!(app.handle(Key::Char('x'), 10), Action::Draw);
        assert!(matches!(app.mode, Mode::Browse));
        app.refresh();
        assert_eq!(app.handle(Key::Char('x'), 10), Action::Draw);
        assert!(matches!(app.mode, Mode::ConfirmDiscard(_)));
        fs::write(&file, "external after dialog\n").unwrap();
        assert_eq!(app.handle(Key::Char('y'), 10), Action::Draw);
        assert!(matches!(app.mode, Mode::Browse));
        assert!(app.notice.as_deref().unwrap().contains("cancelled"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "external after dialog\n"
        );
    }

    #[test]
    fn discard_refuses_opaque_binary_and_oversized_disk_content() {
        let (dir, mut app) = edited_fixture();
        let file = dir.path().join("tracked.txt");
        for content in [vec![0, 1, 2], vec![b'x'; 600 * 1024]] {
            fs::write(&file, &content).unwrap();
            app.refresh();
            assert_eq!(app.handle(Key::Char('x'), 10), Action::Draw);
            assert!(matches!(app.mode, Mode::Browse));
            assert_eq!(fs::read(&file).unwrap(), content);
        }
    }

    #[test]
    fn headless_spool_navigates_diffs_in_place_stages_and_renders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main"]);
        fs::write(
            root.join("hello.rs"),
            "fn main() {\n    println!(\"old\");\n}\n",
        )
        .unwrap();
        git(root, &["add", "hello.rs"]);
        git(
            root,
            &[
                "-c",
                "user.name=Tester",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "-qm",
                "Seed",
            ],
        );
        fs::write(
            root.join("hello.rs"),
            "fn main() {\n    println!(\"new\");\n}\n",
        )
        .unwrap();

        let mut app = SpoolApp::open(
            root,
            DiffMode::InPlace,
            Theme::default(),
            Depth::TrueColor,
            false,
        )
        .unwrap();
        assert_eq!(app.visible_files().len(), 1);
        assert!(app.current_diff.is_some());

        // Render full 100x30 canvas headlessly in both InPlace and Unified modes.
        let mut canvas = bd_ui::Canvas::styled(100, 30, app.design());
        crate::view::render(&app, &mut canvas);
        let rows = canvas.finish().plain_rows();
        assert!(rows.iter().any(|r| r.contains("IN-PLACE")));
        assert!(rows.iter().any(|r| r.contains("hello.rs")));

        // Toggle to Unified mode with `d`.
        assert_eq!(app.handle(Key::Char('d'), 10), Action::Draw);
        assert_eq!(app.diff_mode, DiffMode::Unified);

        // Stage file with Space.
        assert_eq!(app.handle(Key::Char(' '), 10), Action::Refresh);
        app.refresh();
        assert_eq!(app.snapshot.status.staged, 1);
    }
    #[test]
    fn workflow_menu_requires_y_and_preserves_reviewed_state() {
        let (folder, mut app) = edited_fixture();
        // Select stash from the visible menu without relying on its position.
        assert_eq!(app.handle(Key::Char('g'), 10), Action::Draw);
        let Mode::Workflows(ref mut menu) = app.mode else {
            panic!("missing Git menu");
        };
        menu.selected = menu
            .items
            .iter()
            .position(|i| matches!(i.choice, Choice::Run(Operation::StashSave)))
            .unwrap();
        assert_eq!(app.handle(Key::Enter, 10), Action::Draw);
        assert!(matches!(app.mode, Mode::ConfirmWorkflow(_, _)));
        assert_eq!(app.handle(Key::Enter, 10), Action::Ignore);
        assert_eq!(app.handle(Key::Char('n'), 10), Action::Draw);
        assert!(
            bd_git::workflow::catalog(folder.path())
                .unwrap()
                .stashes
                .is_empty()
        );
        app.handle(Key::Char('g'), 10);
        let Mode::Workflows(ref mut menu) = app.mode else {
            panic!("missing Git menu");
        };
        menu.selected = menu
            .items
            .iter()
            .position(|i| matches!(i.choice, Choice::Run(Operation::StashSave)))
            .unwrap();
        app.handle(Key::Enter, 10);
        assert_eq!(app.handle(Key::Char('y'), 10), Action::ExecuteWorkflow);
        // Confirmation still doesn't execute until terminal handoff.
        assert!(
            bd_git::workflow::catalog(folder.path())
                .unwrap()
                .stashes
                .is_empty()
        );
        app.execute_pending();
        assert_eq!(
            bd_git::workflow::catalog(folder.path())
                .unwrap()
                .stashes
                .len(),
            1
        );
    }
    #[test]
    fn conflict_is_visible_and_can_be_explicitly_resolved() {
        let (dir, _) = edited_fixture();
        let root = dir.path();
        git(root, &["config", "user.name", "Tester"]);
        git(root, &["config", "user.email", "t@example.invalid"]);
        git(root, &["config", "commit.gpgsign", "false"]);
        git(root, &["reset", "--hard", "HEAD"]);
        git(root, &["switch", "-qc", "topic"]);
        fs::write(root.join("tracked.txt"), "topic\n").unwrap();
        git(root, &["add", "tracked.txt"]);
        git(root, &["commit", "-qm", "Topic"]);
        git(root, &["switch", "-q", "main"]);
        fs::write(root.join("tracked.txt"), "main\n").unwrap();
        git(root, &["add", "tracked.txt"]);
        git(root, &["commit", "-qm", "Main"]);
        let review = prepare(root, Operation::Merge("topic".into())).unwrap();
        assert_eq!(review.execute(), Err(bd_git::Error::Command));
        // Reopening a conflicted repository must not confuse it with a clean tree.
        let mut app = SpoolApp::open(
            root,
            DiffMode::InPlace,
            Theme::default(),
            Depth::TrueColor,
            false,
        )
        .unwrap();
        assert_eq!(app.workflow.as_ref().unwrap().conflicts, ["tracked.txt"]);
        assert_eq!(app.selected_file().unwrap().path, "tracked.txt");
        app.handle(Key::Char('g'), 10);
        let Mode::Workflows(ref mut menu) = app.mode else {
            panic!("missing conflict menu");
        };
        menu.selected = menu
            .items
            .iter()
            .position(|i| {
                matches!(
                    i.choice,
                    Choice::Run(Operation::Resolve {
                        side: bd_git::workflow::ConflictSide::Theirs,
                        ..
                    })
                )
            })
            .unwrap();
        app.handle(Key::Enter, 10);
        assert_eq!(app.handle(Key::Char('y'), 10), Action::ExecuteWorkflow);
        app.execute_pending();
        assert_eq!(
            fs::read_to_string(root.join("tracked.txt")).unwrap(),
            "topic\n"
        );
        assert_eq!(app.handle(Key::Char(' '), 10), Action::Refresh);
        app.refresh();
        assert!(app.workflow.as_ref().unwrap().conflicts.is_empty());
        app.handle(Key::Char('g'), 10);
        let Mode::Workflows(ref mut menu) = app.mode else {
            panic!("missing continuation menu");
        };
        menu.selected = menu
            .items
            .iter()
            .position(|i| matches!(i.choice, Choice::Run(Operation::Continue)))
            .unwrap();
        app.handle(Key::Enter, 10);
        assert_eq!(app.handle(Key::Char('y'), 10), Action::ExecuteWorkflow);
        app.execute_pending();
        assert!(app.workflow.as_ref().unwrap().integration.is_none());
    }
}
