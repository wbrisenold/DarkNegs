# Negs project guidance

## Targets and repository boundaries

- The only Negs checkout is `/Users/A1990/Downloads/negs-main-source-truth` on branch `main`. Iterative debug builds may use local uncommitted changes; release packaging requires a clean pushed commit. `scripts/ensure_canonical_checkout.py` enforces the path, branch, and single-worktree rule.
- The codebase-memory graph indexes this checkout as `negs-source-truth`; use that project alias with graph tools rather than the filesystem path.
- The active workstation target is Intel macOS (`x86_64-apple-darwin`). Keep Intel build, preview, and packaging paths working when changing native code.
- Keep the `upstream` remote pointed at `noahhaasis/negs`. Develop and push this fork's work on a branch; never push this fork's feature work to upstream `main`.
- Core image processing belongs in the Rust crates. SwiftUI owns macOS presentation and interaction. Preserve the CLI, web, and non-macOS builds unless a task explicitly narrows scope.
- Keep generated output (`target/`, `.build/`, `/dist/`), personal image assets, and locally licensed LUTs out of Git. Do not add user photos or local app bundles to commits.
- When creating, updating, or reporting GitHub issues, follow [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md) so completion reflects merged PRs and their target branch.

## Always-on working skills

- Skill provenance: Read the full `SKILL.md` before applying a skill. Follow only instructions present in that file; if it is unavailable, state that and do not claim to have used the skill.
- For every coding task, load and follow the installed Ponytail skill at `/Users/A1990/.codex/skills/ponytail/SKILL.md` in full mode unless the user selects another intensity. Apply its minimal-solution ladder throughout investigation, implementation, and review; user-requested completeness and quality remain binding.
- For every response, use the Caveman skill for concise, plain language when installed. The Codex-adapted source is [Radzievskyi/caveman-codex](https://github.com/Radzievskyi/caveman-codex); check configured skill directories if missing, and report the blocker rather than inventing skill rules.
- When editing agent guidance or skills, run `cclint` on the changed files if installed (`cclint AGENTS.md` for this file). It is an optional MIT-licensed Claude Code component linter; install outside the checkout with `go install github.com/dotcommander/cclint@latest`.

## Task subagent routing

- Assign one fresh-context subagent to every distinct actionable user task, including research and implementation. Treat a clarification, retry, or new request about the same outcome as a follow-up: route it to that task's existing subagent with `followup_task`. Start a new subagent for each new outcome; do not carry one task's context into another.
- Keep the parent agent responsible for scope, user updates, integration, final review, and the repository's serialized build. Because subagents share this checkout, assign only one source-writing task at a time and pass the build-serialization rule to any worker.
- Keep each subagent assigned until its task is complete. If its thread is unavailable, start a fresh-context replacement with a concise evidence-based handoff. This routing applies within the active conversation; a new conversation starts with new subagent handles.

## Repository cleanup review

- `repoclean` is an optional free MIT-licensed GitHub CLI for surfacing repository housekeeping candidates: https://github.com/dotcommander/repoclean. Install with `go install github.com/dotcommander/repoclean@latest` (Go 1.25+), or build it outside this checkout.
- Start with `repoclean --path "$PWD" --report --findings` and inspect its proposed actions with `repoclean --path "$PWD" --apply` (dry-run). Do not use `--confirm` on this repository: its generic rules can archive required scientific CSV data and active specs, rename linked docs, or untrack Linux launchers. Apply only individually verified housekeeping changes.
- Treat `target/`, `macos/.build/`, `dist/`, fixtures, licensed assets, and user files as protected. Preserve the canonical app and build caches. `repoclean`'s Go Git reader may report incomplete repository metadata for this checkout's Git extensions; verify tracked status with Git itself before acting on findings.
- After implementing each feature, run the full report and dry-run review above. Inspect the complete findings list, verify tracked status and feature/build dependencies for each proposed action, and apply only individually verified housekeeping changes. Record any remaining candidates and why they stay.

## Preview performance contract

- Keep interactive RAW previews at or below 38% of the source dimensions. `EditorModel.rawPreviewScale(requested:)` is the single clamp: requested quality may be lower, never higher. Full-resolution export remains separate from the interactive preview path.
- Keep expensive full-frame exposure metering on the reduced-area meter path; do not restore a full-resolution wide-kernel blur for the meter. Preserve asynchronous/coalesced preview work and reuse cached decoded/processed data where valid; slider changes should not synchronously block the main/UI thread.
- Treat performance as a regression-gated feature. The optimized Intel Rust gate is in `.github/workflows/release.yml`: run the 12 MP meter test with a 500 ms ceiling and the interactive preview-quality check. Keep both checks on the `x86_64-apple-darwin` release test path.
- Local gate commands:

  ```sh
  CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64' \
    cargo test --locked --release --target x86_64-apple-darwin -p spektrafilm-core --lib metering_preview_keeps_area_reduction_on_large_raw_frames
  CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64' \
    cargo test --locked --release --target x86_64-apple-darwin -p spektrafilm-core --lib interactive_preview_at_editor_quality_keeps_expected_detail
  ```

- Report measured timings with the host, build mode, image dimensions, preview scale, and whether the number is engine-only or end-to-end. A single local result is not a general performance promise. Verify user-visible RAW behavior separately from unit tests and meter microbenchmarks.

## Warm builds and fast iteration

- Keep the local artifact trees warm and never clear them between iterations. The Intel debug app loop lives in `target/macos-app` (`x86_64-apple-darwin/intel-debug` for Cargo and `swift-x86_64-apple-macosx14.0` for SwiftPM); the release test cache lives in `target/x86_64-apple-darwin/release`.
- Iterate with `rtk scripts/run_cached_debug_app.sh`: it rebuilds only changed crates, relinks incrementally, promotes, and opens `dist/negs-macos/Negs.app`. The runner requires 6 GiB free for a cold tree and 1 GiB once its warm artifacts exist; keep at least 1 GiB free and stop builds before reclaiming space.
- For Rust-only feedback without a Swift relink, build into the same warm tree: `cargo build --locked --profile intel-debug -p spektrafilm-native --target x86_64-apple-darwin --target-dir target/macos-app`. Do not run whole-workspace builds into `target/debug`; that compiles a second, unrelated tree and doubles disk use.
- For Swift-only edits, relink incrementally with `swift build --package-path macos --scratch-path target/macos-app/swift-x86_64-apple-macosx14.0 -c debug --triple x86_64-apple-macosx14.0`.
- When space must be reclaimed, stop builds, prefer duplicate or disposable trees such as `target/debug` before the warm app or release caches, and rebuild once immediately after so the next iteration stays incremental.
- Ship the debug app for fork releases. Once the app built by `rtk scripts/run_cached_debug_app.sh` passes the owner's manual checks, package `dist/negs-macos/Negs.app` as it stands and publish it; do not rerun `scripts/package_macos_app.sh` unless an optimized package is explicitly requested. Re-run the app runner first only when source changed after the last build, so the bundle's manifest names the commit it was built from.
- Build the fork release assets directly from that bundle: `ditto -c -k --keepParent dist/negs-macos/Negs.app <name>.zip`, an `hdiutil` DMG around a copy of the bundle plus an `/Applications` symlink, `git archive` of the same commit for the GPL source, and `shasum -a 256` over all of them.
- Always pass `--repo wbrisenold/DarkNegs` to `gh release` and `gh api`: this checkout has an `upstream` remote, so `gh` otherwise resolves release commands to `noahhaasis/negs`. Release notes must say the build is macOS Intel only and give build steps for the other platforms.

## Build and package

- Read [`docs/macos-app-build.md`](docs/macos-app-build.md) before building or opening Negs. It defines the only supported source branch, build commands, canonical app path, promotion checks, and GitHub artifact gate.
- For app-wide UI consistency requests or screenshot-based UI bugs, follow the screen audit and label review in [`docs/native-macos-ui.md`](docs/native-macos-ui.md) before making broad changes.
- For user-visible UI work, follow the fresh-app visual acceptance steps in [`docs/macos-app-build.md`](docs/macos-app-build.md); source changes and a successful build alone do not establish that the requested change is visible or usable.
- Run `rtk scripts/run_cached_debug_app.sh` for iterative Intel UI work. It builds local changes, verifies, promotes, and opens only `dist/negs-macos/Negs.app`.
- Verify Swift app code through the `swift build` app runner (`rtk scripts/run_cached_debug_app.sh`) and CI build/package steps. Do not invoke XCTest or `swift test` in CI for this repository.
- Use `MACOS_ARCHS=x86_64 rtk bash scripts/package_macos_app.sh` for the optimized Intel release package. Local package builds retain caches by default; set `CLEAN_BUILD_CACHE=1` only when intentionally reclaiming build-cache space. The package gate verifies feature strings, source revision, Intel architecture, signature, and the single canonical app bundle.
- Serialize local builds: run only one Cargo, SwiftPM, or packaging build at a time. Do not start a second build while one is running, including from another terminal or agent.
- Reuse the established local outputs (`target/macos-app` for packaged app builds and SwiftPM scratch output under it); do not create dated, per-feature, or duplicate build directories. For this Intel workstation, use `MACOS_ARCHS=x86_64` and the default `BUILD_TARGET_DIR=target/macos-app`.
- Use the app runner for local Swift verification; CI verifies Swift app code through its build/package steps and uses explicit isolated caches and cleanup.
- Build-cache cleanup is opt-in for local runs. Never clear SwiftPM/Cargo caches during normal iteration; use `scripts/cleanup_storage.py` only when reclaiming disk space and after stopping builds.
- Before switching a local build configuration, stop the prior build and remove stale generated outputs instead of keeping parallel copies. Use `scripts/cleanup_storage.py` to inspect safe cleanup candidates; preserve `target/release` binaries referenced by the app, tests, and analysis scripts. CI may use its isolated matrix outputs.
- Public CI and release builds must remain reproducible without local files, external LUTs, or developer credentials. Keep third-party assets out of source tarballs.
- Avoid committing build output or screenshots; keep only source, tests, docs, and intentional small fixtures.
