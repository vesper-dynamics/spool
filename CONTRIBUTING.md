# Contributing

Spool is part of the Baby Dragon family of Rust tools and is developed AI-first under human architectural guidance.

- Keep `src/app.rs` and `src/view.rs` headless and unit-tested without requiring a PTY.
- Keep shared Git logic in `bd-git` so `spool` and `synweft` share one implementation.
- Preserve `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`, and locked offline builds.
- Run `./scripts/check` before submitting a change.
