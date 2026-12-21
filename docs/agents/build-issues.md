# Known build and verification issues

Read this file before every build. Check each item against the current tree.
Update this file when an issue is fixed or a new one is found.

## Current status

- Last full build: not run after the latest edits.
- Last `./bin/tpl check`: 30 passed, 1 failed (C31 headless harness hgui test).
- `cargo fmt --all -- --check`: failed; tree is not formatted.
- Full clippy: not run.

## Known compile risks

- `Flag::Maybe` added; check every exhaustive `Flag` match:
  - `app/src/library_shell.rs:2925`
  - `app/src/library_shell.rs:5379`
  - `app/src/strip.rs:640`
- New `cull_vision.rs` uses `ort`; verify `Session::builder`, `ort::inputs!`, and `try_extract_tensor` API use.
- New `Page::Compare` and filter submenu code; check borrow and `&'static str` requirements.
- New `Browse::clear_metadata_filters` and filter commands; check callers and tests.
- `Set::ALL`, `FlagFilter::CHOICES`, `Sort::ALL`, `Filter::ALL`, and `Stats` changed; check count assertions and struct literals.

## Known security and correctness issues

- Predictable temp paths plus `File::create` / `fs::write` permit symlink races:
  - `crates/spektrafilm-io/src/save.rs:339`
  - `crates/negs-app/src/session.rs:53`
  - `crates/negs-library/src/sidecar.rs:239`
- Subprocess output collected unbounded: `app/src/masks_ai.rs:842`.
- Subprocesses resolve through mutable `PATH`: `app/src/masks_ai.rs`, `app/src/reveal.rs`, `app/src/retouch.rs`.
- Recoverable preview lifecycle uses `unwrap()`: `crates/negs-app/src/model.rs:3782`.
- Tiled export default increased 250_000 to 2_400_000; no visible VRAM fallback: `crates/spektrafilm-core/src/tiled_export.rs:72`.
- Worker protocol is stringly typed across JSON boundary; no shared protocol crate.
- Detached threaded lifecycle creates stale-result, cancellation, and shutdown risk.

## Additional Rust review findings

- High: recoverable processing error converted to panic: `crates/spektrafilm-core/src/pipeline.rs:1021`.
- Medium: public export state uses unchecked `unwrap()`: `crates/spektrafilm-core/src/tiled_export.rs:1409`, `:1596`.
- Medium: poisoned GPU cache locks panic future renders: `crates/spektrafilm-gpu/src/wgpu_backend.rs:1195`, `:2670`.
- Medium: inconsistent poisoned-cache handling: `crates/spektrafilm-core/src/input_gamut.rs:255`.
- Medium: thumbnail global locks use `expect("lock poisoned")`: `app/src/thumbs.rs:129`.

## Verification gaps

- CI omits `cargo clippy --all-targets --all-features -- -D warnings`.
- UI gates mostly test startup and screenshots; no real click, key, drag, or export flow.
- Contract tests rely mostly on source-text grep.
- App CI omits several scripts and tests from path filters.
- Package validation is manual only.
- No runtime tests for atomic-export failure, cache collisions, or edit persistence across photo switch and reopen.
- RAW export, hgui interaction, host CUA, and GPU stress are not verified.

## Build rules

- Builds are serialized. Do not start a second Cargo build, check, test, or package command while one runs.
- Use `./bin/tpl build` for the Linux app, then `./bin/tpl check`.
- Do not run a build until the user allows it.
