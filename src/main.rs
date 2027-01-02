//! Spool CLI entry point and its adapter to the shared terminal runner.
use bd_terminal::{
    Capabilities, Event, Options,
    runner::{self, Flow, Interactive},
};
use bd_theme::{Depth, Theme};
use bd_ui::surface::{self, Surface};
use spool::{Action, DiffMode, SpoolApp, view};
use std::{env, io, path::PathBuf, process::ExitCode};

const USAGE: &str = "spool [--mode in-place|unified] [--theme NAME] [REPO_PATH]";

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let mut mode = DiffMode::InPlace;
    let mut explicit_theme: Option<Theme> = None;
    let mut path: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "{USAGE}\nLazygit-style terminal Git UI with GitComet-style in-place inline diffs."
                );
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("spool {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--mode" => match args.next().as_deref() {
                Some("in-place") => mode = DiffMode::InPlace,
                Some("unified") => mode = DiffMode::Unified,
                _ => {
                    eprintln!("Usage: {USAGE}");
                    return ExitCode::from(2);
                }
            },
            "--theme" => match args.next().and_then(|s| s.parse::<Theme>().ok()) {
                Some(parsed) => explicit_theme = Some(parsed),
                None => {
                    eprintln!("spool: unknown theme");
                    return ExitCode::from(2);
                }
            },
            other if !other.starts_with('-') && path.is_none() => {
                path = Some(PathBuf::from(other));
            }
            _ => {
                eprintln!("Usage: {USAGE}");
                return ExitCode::from(2);
            }
        }
    }

    let root = match path.or_else(|| env::current_dir().ok()) {
        Some(p) => p,
        None => {
            eprintln!("spool: cannot determine current directory");
            return ExitCode::FAILURE;
        }
    };

    let depth = Depth::from_colors(Capabilities::detect().colors);
    let theme = bd_ui::resolve_user_theme(explicit_theme, bd_theme::no_color());

    let app = match SpoolApp::open(&root, mode, theme, depth) {
        Ok(app) => app,
        Err(_) => {
            eprintln!(
                "spool: {} is not a trusted Git worktree root",
                root.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let mut ui = Ui {
        app,
        surface: Surface::default(),
        edit: false,
    };
    let options = Options {
        mouse: true,
        ..Default::default()
    };
    match runner::run(&mut ui, options) {
        Ok(exit) => exit.code().into(),
        Err(err) => {
            eprintln!("spool: {err}");
            ExitCode::FAILURE
        }
    }
}

/// The application, its cells and which foreground work it asked for.
struct Ui {
    app: SpoolApp,
    surface: Surface,
    edit: bool,
}

impl Interactive for Ui {
    fn render(&mut self, size: (usize, usize)) -> io::Result<&[String]> {
        let app = &self.app;
        let frame = self
            .surface
            .draw(surface::fit(size), app.design(), |c| view::render(app, c))?;
        Ok(frame.rows)
    }

    fn handle(&mut self, event: Event, size: (usize, usize)) -> io::Result<Flow> {
        let Event::Input(key) = event else {
            return Ok(Flow::Idle);
        };
        let page = surface::fit(size).1.saturating_sub(6).max(1);
        Ok(match self.app.handle(key, page) {
            Action::Draw => Flow::Redraw,
            Action::Refresh => {
                self.app.refresh();
                Flow::Redraw
            }
            Action::Quit => Flow::Exit,
            Action::Suspend => Flow::Suspend,
            Action::Ignore => Flow::Idle,
            action @ (Action::ExecuteWorkflow | Action::EditFile) => {
                self.edit = action == Action::EditFile;
                Flow::Handoff
            }
        })
    }

    fn handoff(&mut self) -> io::Result<()> {
        if !self.edit {
            self.app.execute_pending();
        } else if let Some(path) = self.app.take_editor_file() {
            // A configured executable and whitespace-separated arguments,
            // never shell expansion of filenames or editor settings.
            let editor = env::var("VISUAL")
                .or_else(|_| env::var("EDITOR"))
                .unwrap_or_else(|_| "micro".into());
            let mut words = editor.split_whitespace();
            let result = words.next().map(|program| {
                std::process::Command::new(program)
                    .args(words)
                    .arg(path)
                    .status()
            });
            self.app.refresh();
            self.app.notice = if matches!(result, Some(Ok(status)) if status.success()) {
                Some("Editing complete; review the file before staging".into())
            } else {
                Some("Editor did not complete; configure VISUAL or EDITOR".into())
            };
        }
        Ok(())
    }
}
