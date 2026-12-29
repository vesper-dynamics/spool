//! Headless `bd-ui::Canvas` renderer for Spool's multi-pane lazygit layout and
//! GitComet-style in-place inline diff viewer.
use crate::app::{DiffMode, Mode, Pane, SpoolApp};
use bd_git::{DiffLine, LineKind, SpanKind};
use bd_ui::{Canvas, Constraint, Direction, Frame, Layout, Rect, Role, Viewport};

/// Paint the entire Spool workspace into `canvas`.
pub fn render(app: &SpoolApp, canvas: &mut Canvas) {
    let area = canvas.area();
    if area.width < 24 || area.height < 8 {
        canvas.label(area, "Terminal too small for Spool", Role::Alert);
        return;
    }

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(1),
        ])
        .split(area);

    render_header(app, canvas, vertical[0]);

    let left_width = if area.width >= 100 {
        36
    } else if area.width >= 72 {
        28
    } else {
        area.width / 2
    };
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_width), Constraint::Min(20)])
        .split(vertical[1]);

    let left_panes = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(46),
            Constraint::Percentage(22),
            Constraint::Percentage(32),
        ])
        .split(columns[0]);

    render_files(app, canvas, left_panes[0]);
    render_branches(app, canvas, left_panes[1]);
    render_commits(app, canvas, left_panes[2]);
    render_diff(app, canvas, columns[1]);
    render_footer(app, canvas, vertical[2]);

    render_modal(app, canvas);
}

fn render_header(app: &SpoolApp, canvas: &mut Canvas, area: Rect) {
    let branch = app.snapshot.status.branch.as_deref().unwrap_or("detached");
    let left = format!(
        " Spool · {branch} · {} staged · {} unstaged",
        app.snapshot.status.staged, app.snapshot.status.worktree
    );
    let right = if let Some(notice) = &app.notice {
        format!("{notice}  [{}] ", app.diff_mode.label())
    } else {
        let state = app
            .workflow
            .as_ref()
            .map(|c| {
                if let Some(integration) = c.integration {
                    format!(
                        "{} · {} conflicts · ",
                        integration.name(),
                        c.conflicts.len()
                    )
                } else if !c.conflicts.is_empty() {
                    format!("{} conflicts · ", c.conflicts.len())
                } else if let Some((ahead, behind)) = c.divergence {
                    format!("↑{ahead} ↓{behind} · ")
                } else {
                    String::new()
                }
            })
            .unwrap_or_default();
        format!("{state}[{}] ", app.diff_mode.label())
    };
    canvas.status_bar(area, &left, &right, Role::Focus);
}

fn render_files(app: &SpoolApp, canvas: &mut Canvas, area: Rect) {
    let files = app.visible_files();
    let title = if !app.filter.is_empty() || app.mode == Mode::Filter {
        format!("1 Files ({}) /{}", files.len(), app.filter)
    } else {
        format!("1 Files ({})", files.len())
    };
    let inner = canvas.frame(
        area,
        Frame {
            active: app.pane == Pane::Files && app.mode == Mode::Browse,
            ..Frame::new(&title)
        },
    );
    if inner.is_empty() {
        return;
    }
    if files.is_empty() {
        canvas.label(inner, "Working tree clean", Role::Muted);
        return;
    }
    let height = usize::from(inner.height);
    let sel = app.file_idx.min(files.len() - 1);
    let start = sel.saturating_sub(height.saturating_sub(1));
    for (row_i, entry) in files.iter().skip(start).take(height).enumerate() {
        let abs = start + row_i;
        let focused = app.pane == Pane::Files && abs == sel;
        let s_ch = entry.staged.map_or(' ', |k| k.code());
        let w_ch = entry.worktree.map_or(' ', |k| k.code());
        let conflict = app
            .workflow
            .as_ref()
            .is_some_and(|c| c.conflicts.contains(&entry.path));
        let badge = if conflict {
            "[!!] ".to_owned()
        } else {
            format!("[{s_ch}{w_ch}] ")
        };
        let row_rect = Rect::new(inner.x, inner.y + row_i as u16, inner.width, 1);
        if focused {
            canvas.fill(
                usize::from(row_rect.x),
                usize::from(row_rect.y),
                usize::from(row_rect.width),
                Role::Focus,
            );
            canvas.spans(
                row_rect,
                &[(&badge, Role::FocusMatch), (&entry.path, Role::Focus)],
            );
        } else {
            let badge_role = if entry.staged.is_some() {
                Role::Success
            } else if entry.worktree == Some(bd_git::ChangeKind::Untracked) {
                Role::Alert
            } else {
                Role::Changed
            };
            canvas.spans(row_rect, &[(&badge, badge_role), (&entry.path, Role::Body)]);
        }
    }
}

fn render_branches(app: &SpoolApp, canvas: &mut Canvas, area: Rect) {
    let title = format!("2 Branches ({})", app.snapshot.branches.len());
    let inner = canvas.frame(
        area,
        Frame {
            active: app.pane == Pane::Branches && app.mode == Mode::Browse,
            ..Frame::new(&title)
        },
    );
    if inner.is_empty() {
        return;
    }
    if app.snapshot.branches.is_empty() {
        canvas.label(inner, "Unborn branch", Role::Muted);
        return;
    }
    let height = usize::from(inner.height);
    let sel = app
        .branch_idx
        .min(app.snapshot.branches.len().saturating_sub(1));
    let start = sel.saturating_sub(height.saturating_sub(1));
    for (row_i, branch) in app
        .snapshot
        .branches
        .iter()
        .skip(start)
        .take(height)
        .enumerate()
    {
        let abs = start + row_i;
        let focused = app.pane == Pane::Branches && abs == sel;
        let prefix = if branch.current { "* " } else { "  " };
        let row_rect = Rect::new(inner.x, inner.y + row_i as u16, inner.width, 1);
        if focused {
            canvas.fill(
                usize::from(row_rect.x),
                usize::from(row_rect.y),
                usize::from(row_rect.width),
                Role::Focus,
            );
            canvas.spans(
                row_rect,
                &[(prefix, Role::FocusMatch), (&branch.name, Role::Focus)],
            );
        } else {
            let role = if branch.current {
                Role::Accent
            } else {
                Role::Body
            };
            canvas.spans(row_rect, &[(prefix, Role::Success), (&branch.name, role)]);
        }
    }
}

fn render_commits(app: &SpoolApp, canvas: &mut Canvas, area: Rect) {
    let title = format!("3 Commits ({})", app.snapshot.commits.len());
    let inner = canvas.frame(
        area,
        Frame {
            active: app.pane == Pane::Commits && app.mode == Mode::Browse,
            ..Frame::new(&title)
        },
    );
    if inner.is_empty() {
        return;
    }
    if app.snapshot.commits.is_empty() {
        canvas.label(inner, "No commits yet", Role::Muted);
        return;
    }
    let height = usize::from(inner.height);
    let sel = app
        .commit_idx
        .min(app.snapshot.commits.len().saturating_sub(1));
    let start = sel.saturating_sub(height.saturating_sub(1));
    for (row_i, commit) in app
        .snapshot
        .commits
        .iter()
        .skip(start)
        .take(height)
        .enumerate()
    {
        let abs = start + row_i;
        let focused = app.pane == Pane::Commits && abs == sel;
        let sha = format!("{} ", commit.short_id);
        let row_rect = Rect::new(inner.x, inner.y + row_i as u16, inner.width, 1);
        if focused {
            canvas.fill(
                usize::from(row_rect.x),
                usize::from(row_rect.y),
                usize::from(row_rect.width),
                Role::Focus,
            );
            canvas.spans(
                row_rect,
                &[(&sha, Role::FocusMatch), (&commit.summary, Role::Focus)],
            );
        } else {
            canvas.spans(
                row_rect,
                &[(&sha, Role::Accent), (&commit.summary, Role::Body)],
            );
        }
    }
}

enum RenderedDiffRow {
    FileHeader(String),
    HunkHeader(String, bool),
    Line(DiffLine),
}

fn flatten_diff(app: &SpoolApp) -> Vec<RenderedDiffRow> {
    if app.pane == Pane::Commits || matches!(app.mode, Mode::InspectStash(_)) {
        let mut rows = Vec::new();
        for diff in &app.commit_diffs {
            rows.push(RenderedDiffRow::FileHeader(format!(
                "── {} (+{} -{}) ──",
                diff.path, diff.additions, diff.deletions
            )));
            for hunk in &diff.hunks {
                rows.push(RenderedDiffRow::HunkHeader(
                    format!(
                        "@@ -{},{} +{},{} @@",
                        hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
                    ),
                    false,
                ));
                let lines = match app.diff_mode {
                    DiffMode::InPlace => hunk.lines.clone(),
                    DiffMode::Unified => hunk.to_unified_lines(),
                };
                for line in lines {
                    rows.push(RenderedDiffRow::Line(line));
                }
            }
        }
        return rows;
    }
    let Some(diff) = &app.current_diff else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (hi, hunk) in diff.hunks.iter().enumerate() {
        let selected = hi == app.hunk_idx;
        let tag = if selected {
            if app.staged_diff {
                "  [h: unstage hunk]"
            } else {
                "  [h: stage hunk]"
            }
        } else {
            ""
        };
        rows.push(RenderedDiffRow::HunkHeader(
            format!(
                "@@ -{},{} +{},{} @@{tag}",
                hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
            ),
            selected,
        ));
        let lines = match app.diff_mode {
            DiffMode::InPlace => hunk.lines.clone(),
            DiffMode::Unified => hunk.to_unified_lines(),
        };
        for line in lines {
            rows.push(RenderedDiffRow::Line(line));
        }
    }
    rows
}

fn render_diff(app: &SpoolApp, canvas: &mut Canvas, area: Rect) {
    let title = if let Mode::InspectStash(ref label) = app.mode {
        format!("Stash: {label}")
    } else if app.pane == Pane::Commits {
        match app.snapshot.commits.get(app.commit_idx) {
            Some(c) => format!(
                "Commit {} · {} ({} files)",
                c.short_id,
                c.summary,
                app.commit_diffs.len()
            ),
            None => "Commit diff".into(),
        }
    } else {
        match &app.current_diff {
            Some(diff) => format!(
                "Diff · {} ({}) +{} -{}",
                diff.path,
                if app.staged_diff {
                    "staged"
                } else {
                    "unstaged"
                },
                diff.additions,
                diff.deletions
            ),
            None => "Diff".into(),
        }
    };
    let inner = canvas.frame(
        area,
        Frame {
            active: false,
            footer: if app.pane == Pane::Commits || matches!(app.mode, Mode::InspectStash(_)) {
                "J/K scroll · d in-place/unified"
            } else if app.staged_diff {
                "J/K scroll · [/] hunk · h unstage hunk · d in-place/unified"
            } else {
                "J/K scroll · [/] hunk · h stage hunk · d in-place/unified"
            },
            ..Frame::new(&title)
        },
    );
    if inner.is_empty() {
        return;
    }
    if app.pane != Pane::Commits && !matches!(app.mode, Mode::InspectStash(_)) {
        if let Some(file) = app.selected_file().filter(|f| {
            app.workflow
                .as_ref()
                .is_some_and(|c| c.conflicts.contains(&f.path))
        }) {
            canvas.document(inner, &format!("Unresolved conflict: {}\n\n[e] Edit in your configured editor.\n[g] Restore a reviewed Git index side.\n[Space] Stage your resolved file.\n\nOpen Git actions to continue or abort the integration.", file.path), 0);
            return;
        }

        let Some(diff) = &app.current_diff else {
            canvas.label(
                inner,
                "Select a changed file to inspect its in-place diff.",
                Role::Muted,
            );
            return;
        };
        if diff.binary {
            canvas.label(
                inner,
                "Binary or oversized file (diff omitted).",
                Role::Muted,
            );
            return;
        }
    }

    let rows = flatten_diff(app);
    if rows.is_empty() {
        canvas.label(inner, "No textual differences in this view.", Role::Muted);
        return;
    }

    let height = usize::from(inner.height);
    let max_scroll = rows.len().saturating_sub(height);
    let scroll = app.diff_scroll.min(max_scroll);
    let content_w = inner.width.saturating_sub(1);

    for (i, row) in rows.iter().skip(scroll).take(height).enumerate() {
        let r = Rect::new(inner.x, inner.y + i as u16, content_w, 1);
        match row {
            RenderedDiffRow::FileHeader(hdr) => {
                canvas.label(r, hdr, Role::Accent);
            }
            RenderedDiffRow::HunkHeader(hdr, selected) => {
                canvas.label(r, hdr, if *selected { Role::Changed } else { Role::Info });
            }
            RenderedDiffRow::Line(line) => {
                let lineno = line
                    .new_line
                    .or(line.old_line)
                    .map_or_else(|| "    ".into(), |n| format!("{n:>4}"));
                let (marker, marker_role) = match line.kind {
                    LineKind::Context => ("   ", Role::Gutter),
                    LineKind::Added => (" + ", Role::Success),
                    LineKind::Removed => (" - ", Role::Error),
                    LineKind::Modified => (" ~ ", Role::Changed),
                };
                let mut segs: Vec<(&str, Role)> = Vec::with_capacity(line.spans.len() + 2);
                segs.push((&lineno, Role::Gutter));
                segs.push((marker, marker_role));
                for span in &line.spans {
                    let role = match (line.kind, span.kind) {
                        (LineKind::Added, _) => Role::Success,
                        (LineKind::Removed, _) => Role::Error,
                        (LineKind::Modified, SpanKind::Removed) => Role::Error,
                        (LineKind::Modified, SpanKind::Inserted) => Role::Success,
                        (_, SpanKind::Unchanged) => Role::Body,
                        (_, SpanKind::Removed) => Role::Error,
                        (_, SpanKind::Inserted) => Role::Success,
                    };
                    segs.push((&span.text, role));
                }
                canvas.spans(r, &segs);
            }
        }
    }

    let vp = Viewport { offset: scroll };
    canvas.scroll_track(inner, vp, rows.len());
}

fn render_footer(app: &SpoolApp, canvas: &mut Canvas, area: Rect) {
    let hints: &[(&str, &str)] = match &app.mode {
        Mode::Filter => &[
            ("Type", "Filter files"),
            ("Enter", "Apply"),
            ("Esc", "Clear"),
        ],
        Mode::Commit(_) => &[
            ("Type", "Commit message"),
            ("Enter", "Commit"),
            ("Esc", "Cancel"),
        ],
        Mode::NewBranch(_) => &[
            ("Type", "Branch name"),
            ("Enter", "Create"),
            ("Esc", "Cancel"),
        ],
        Mode::ConfirmDiscard(_) => &[("y", "Discard"), ("n/Esc", "Cancel")],
        Mode::Help => &[("Esc/?", "Close help")],
        Mode::Workflows(_) => &[("↑/↓", "Select"), ("Enter", "Review"), ("Esc", "Cancel")],
        Mode::ConfirmWorkflow(review, _)
            if matches!(
                review.operation(),
                bd_git::workflow::Operation::ForcePushWithLease
            ) =>
        {
            &[("!", "Rewrite remote history"), ("n/Esc", "Cancel")]
        }
        Mode::ConfirmWorkflow(_, _) => &[("y", "Confirm"), ("n/Esc", "Cancel")],
        Mode::NewTag(_, _) => &[("Type", "Tag name"), ("Enter", "Review"), ("Esc", "Cancel")],
        Mode::InspectStash(_) => &[("j/k", "Scroll"), ("d", "Diff mode"), ("Esc", "Return")],
        Mode::Browse => &[
            ("Tab", "Pane"),
            ("g", "Git actions"),
            ("j/k", "Move"),
            ("Space", "Stage"),
            ("d", "Diff mode"),
            ("s", "Staged"),
            ("c", "Commit"),
            ("e", "Edit"),
            ("/", "Filter"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
    };
    canvas.keybar(area, hints);
}

fn render_modal(app: &SpoolApp, canvas: &mut Canvas) {
    match &app.mode {
        Mode::Commit(buf) => {
            let body = format!("Message:\n\n> {buf}_");
            canvas.dialog("Commit staged changes", &body, "Enter Commit · Esc Cancel");
        }
        Mode::NewBranch(buf) => {
            let body = format!("New branch from HEAD:\n\n> {buf}_");
            canvas.dialog("Create branch", &body, "Enter Create · Esc Cancel");
        }
        Mode::ConfirmDiscard(review) => {
            let body = format!(
                "Discard the reviewed unstaged edits in:\n\n- {}\n\nThis cannot be undone.",
                review.path
            );
            canvas.dialog("Confirm discard", &body, "y Discard · n/Esc Cancel");
        }
        Mode::Workflows(menu) => {
            let area = bd_ui::center(canvas.area(), 76, 17);
            canvas.region(area, |modal| {
                let inner = modal.frame(
                    modal.area(),
                    Frame {
                        active: true,
                        footer: "↑/↓ Select · Enter Review · Esc Cancel",
                        ..Frame::new("Git actions")
                    },
                );
                let height = usize::from(inner.height);
                let start = menu.selected.saturating_sub(height.saturating_sub(1));
                if menu.items.is_empty() {
                    modal.label(inner, "No operations available for this state", Role::Muted);
                }
                for (i, item) in menu.items.iter().enumerate().skip(start).take(height) {
                    let row = Rect::new(inner.x, inner.y + (i - start) as u16, inner.width, 1);
                    let role = if i == menu.selected {
                        Role::Focus
                    } else {
                        Role::Body
                    };
                    modal.label(row, &item.label, role);
                }
                modal.scroll_track(inner, Viewport { offset: start }, menu.items.len());
            });
        }
        Mode::ConfirmWorkflow(review, scroll) => {
            let area = bd_ui::center(canvas.area(), 88, 15);
            canvas.region(area, |modal| {
                let inner = modal.frame(
                    modal.area(),
                    Frame {
                        active: true,
                        footer: if matches!(
                            review.operation(),
                            bd_git::workflow::Operation::ForcePushWithLease
                        ) {
                            "! Rewrite remote history · n/Esc Cancel"
                        } else {
                            "y Confirm · n/Esc Cancel · j/k Scroll"
                        },
                        ..Frame::new(review.title())
                    },
                );
                modal.document(inner, review.details(), *scroll);
            });
        }
        Mode::NewTag(name, _) => {
            canvas.dialog(
                "Create local tag",
                &format!("Tag name:\n\n> {name}_"),
                "Enter Review · Esc Cancel",
            );
        }
        Mode::Help => {
            let body = "# Spool shortcuts\n\
                - Tab / 1-3: Switch Files, Branches, Commits\n\
                - j/k or arrows: Move selection; J/K: Scroll diff\n\
                - Space: Stage/unstage file; a/A: Stage/unstage all\n\
                - d: Toggle In-Place inline diff vs Unified diff\n\
                - s: Toggle Unstaged vs Staged diff\n\
                - c: Commit; n: New branch; g: Git actions; e: Edit; x: Discard\n\
                - /: Fuzzy filter files; r: Refresh; Ctrl+Z: Suspend; q: Quit";
            canvas.dialog("Help", body, "Esc or ? to close");
        }
        Mode::Browse | Mode::Filter | Mode::InspectStash(_) => {}
    }
}
