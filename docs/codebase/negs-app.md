# negs-app

Pure-Rust shared application core: everything the desktop apps need that does not
touch a window system. Owns the domain state and the `Model` orchestrator,
inspector view models, the engine client, the preview and thumbnail pipeline,
theme tokens and the ICC/colour-display math, behind minimal `platform` and
`host` boundaries that each toolkit implements.

- **Consumed by** the desktop app in `app/` and the Windows app in `windows/`.
  The SwiftUI macOS app in `macos/` keeps its own presentation and reaches the
  engine through `spektrafilm-native`.
- **Depends on** `spektrafilm-io`, `spektrafilm-math`, `negs-library`,
  `negs-marks`, `rawler`.
- **Own workspace root.** Not a member of the top-level workspace: build and test
  it from this directory, not with a workspace-wide cargo invocation.
- **Not here:** window systems and drawing; `app/` and `windows/` own those.

`make docs-gate` requires this page in the same branch as any
`crates/negs-app/**/*.rs` change.
