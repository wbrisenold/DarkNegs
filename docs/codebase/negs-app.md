# negs-app

The shared Rust core behind both desktop apps: the editing model and its
undo/render lifecycle (`model.rs`), the helper bridge (`engine.rs`), sidecars
and the per-folder library (`model/library.rs`), sessions and preferences
(`session.rs`), themes (`theme.rs`), and the pure rule modules the UIs read.

Responsibility: see `crates/negs-app/README.md` and `crates/negs-app/Cargo.toml`.

## Workspaces

`model::Workspace` (Library, Develop) is the one window's surface choice,
mirroring `EditorWorkspace` in `EditorModel.swift`. The model owns it, the
title bar's switcher and the View menu only read and set it, and the session
saves it so a relaunch opens where the window was left. `Model::open` moves to
Develop; `can_show_workspace` refuses Develop without a photograph and the
Library while cropping.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
