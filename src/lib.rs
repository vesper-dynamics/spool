//! Lazygit-style terminal Git interface with in-place inline diffs.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod app;
pub mod view;
pub mod workflow;

pub use app::{Action, DiffMode, Mode, Pane, SpoolApp};
