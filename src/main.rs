//! Spool CLI entry point owning `bd-terminal` screen lease and POSIX signals.
use bd_terminal::{
    Options, Screen,
    signals::{Signal, Signals},
};
use bd_theme::{Depth, Theme};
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

    let depth = match bd_terminal::Capabilities::detect().colors {
        0 => Depth::Mono,
        16 => Depth::Ansi16,
        256 => Depth::Indexed,
        _ => Depth::TrueColor,
    };
    let monochrome = bd_theme::no_color();
    let theme = bd_ui::resolve_user_theme(explicit_theme, monochrome);

    let mut app = match SpoolApp::open(&root, mode, theme, depth, monochrome) {
        Ok(app) => app,
        Err(_) => {
            eprintln!(
                "spool: {} is not a trusted Git worktree root",
                root.display()
            );
            return ExitCode::FAILURE;
        }
    };

    match run_tui(&mut app) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("spool: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_tui(app: &mut SpoolApp) -> io::Result<u8> {
    let mut signals = Signals::install()?;
    let protocols = Options {
        mouse: true,
        ..Default::default()
    };
    let mut screen = Screen::with_options(protocols)?;
    let mut surface = bd_ui::surface::Surface::default();
    let mut last = (0, 0);
    let mut dirty = true;

    loop {
        let physical = screen.size();
        let size = if physical.0.saturating_mul(physical.1) > bd_ui::surface::CELLS {
            (physical.0.min(360), physical.1.min(120))
        } else {
            physical
        };
        if dirty || physical != last {
            let frame = surface
                .draw(size, app.design(), |c| view::render(app, c))
                .map_err(io::Error::other)?;
            screen.present_rows(frame.rows)?;
            last = physical;
            dirty = false;
        }

        let action = match signals.poll()? {
            Some(Signal::SIGTSTP) => Action::Suspend,
            Some(sig) => return Ok(128 + sig as u8),
            None => {
                let Some(key) = screen.read(80)? else {
                    continue;
                };
                app.handle(key, size.1.saturating_sub(6).max(1))
            }
        };

        match action {
            Action::Quit => return Ok(0),
            Action::Suspend => {
                drop(screen);
                signals.suspend()?;
                screen = Screen::with_options(protocols)?;
                surface = bd_ui::surface::Surface::default();
                dirty = true;
            }
            Action::ExecuteWorkflow | Action::EditFile => {
                drop(screen);
                drop(signals);
                if action == Action::EditFile {
                    if let Some(path) = app.take_editor_file() {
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
                        app.refresh();
                        app.notice = if matches!(result, Some(Ok(status)) if status.success()) {
                            Some("Editing complete; review the file before staging".into())
                        } else {
                            Some("Editor did not complete; configure VISUAL or EDITOR".into())
                        };
                    }
                } else {
                    app.execute_pending();
                }
                signals = Signals::install()?;
                screen = Screen::with_options(protocols)?;
                surface = bd_ui::surface::Surface::default();
                dirty = true;
            }
            Action::Refresh => {
                app.refresh();
                dirty = true;
            }
            Action::Draw => dirty = true,
            Action::Ignore => {}
        }
    }
}
