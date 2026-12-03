# Negs project guidance

## Targets and repository boundaries

- The only Negs checkout is `/Users/A1990/Downloads/negs-main-source-truth` on branch `main`, with one Git worktree. `scripts/ensure_canonical_checkout.py` is the enforcement and the full rule: debug builds may carry local uncommitted changes, release packaging needs a clean pushed commit.
- The codebase-memory graph indexes this checkout as `negs-source-truth`; use that alias with graph tools rather than the filesystem path.
- The active workstation target is Intel macOS (`x86_64-apple-darwin`). Keep Intel build, preview, and packaging paths working when changing native code.
- `origin` is this fork (`wbrisenold/DarkNegs`); `upstream` stays pointed at `noahhaasis/negs`. This fork's work goes to `origin` and never to upstream `main`.
- Core image processing belongs in the Rust crates. SwiftUI owns macOS presentation and interaction. Preserve the CLI, web, and non-macOS builds unless a task explicitly narrows scope.
- Keep generated output (`target/`, `.build/`, `/dist/`), personal image assets, and locally licensed LUTs out of Git. Do not add user photos or local app bundles to commits.
- Issues and pull requests: [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).

## Steering files

- Build recipes belong in [`docs/macos-app-build.md`](docs/macos-app-build.md), not here or in `CLAUDE.md`. A recipe copied into a steering file has gone stale every time this repository checked: `--dev` packaging, `swift test`, and worktree seeding all survived months after their gates rejected them.

## Always-on working skills

- Read a skill's `SKILL.md` in full before applying it, and follow only what that file says. If it is unavailable, say so instead of claiming it.
- Load the Ponytail skill (`/Users/A1990/.codex/skills/ponytail/SKILL.md`) when the task asks for the smallest possible change, and the Caveman skill when the user asks for brevity or fewer tokens. Other tasks get plain prose and the complete fix.
- When editing agent guidance or skills, run `cclint` on the changed file (installed at `~/.local/bin/cclint`; from source: `go install github.com/dotcommander/cclint@latest`). This repository keeps skills in `.agents/skills/<name>/SKILL.md` and reference docs in `docs/agents/`, not in a component directory, so both need an explicit type: `cclint --type skill <SKILL.md>` and `cclint --type context <doc.md>`. A bare `cclint` only reaches the root context file here.

## Work routing

- In a harness with subagents, give each actionable task one fresh-context subagent and keep scope, user updates, integration, and the serialised build in the parent. Reuse that subagent for follow-ups about the same outcome; start a new one for a new outcome.
- Subagents share this checkout: only one source-writing task runs at a time, and every worker gets the build-serialisation rule.

## Repository cleanup review

- `repoclean` is an optional MIT-licensed GitHub CLI for repository housekeeping: https://github.com/dotcommander/repoclean (installed at `~/.local/bin/repoclean`). Start with `repoclean --path "$PWD" --report --findings` and inspect proposed actions with `--apply` (dry-run).
- Its Go Git reader cannot open a checkout with `extensions.worktreeConfig` set, and then reports every file as untracked; keep that extension unset (`git config --unset extensions.worktreeConfig`). Verify tracked status with Git itself before acting on any finding.
- Never pass `--confirm` on this repository. Its rules flag required scientific CSV data and active specs, and its delete plan removes `target/**/incremental`, `target/**/examples` and `.fingerprint` entries — warm-build state, not junk. Apply only individually verified changes.
- Protected: `target/`, `macos/.build/`, `dist/`, fixtures, licensed assets, and user files. Record remaining candidates and why they stay.

## Library and sidecar metadata

- A photograph's rating and flag live in its `.negs` sidecar. Edit and the Library workspace both read and write them there: `PhotoLibrary.setFlag`/`setRating` hand their change to `EditorModel.libraryFlagsChanged`, and `PhotoLibrary.reloadMetadata` takes each sidecar's values when the Library opens. The Library catalog only mirrors them. Never add a second store for ratings or flags, and never reset one view from a cached copy of the other.
- The Library catalog's `metadataSynced` flag covers catalogs written before that sharing existed: their ratings and flags go into the sidecars once, on the first Library open, so earlier rejects aren't lost. Do not remove the migration without moving that data first.

## Preview performance contract

- Keep interactive RAW previews at or below 38% of the source dimensions. `EditorModel.rawPreviewScale(requested:)` is the single clamp: requested quality may be lower, never higher. Full-resolution export stays separate from the interactive preview path.
- Keep expensive full-frame exposure metering on the reduced-area meter path; do not restore a full-resolution wide-kernel blur for the meter. Preserve asynchronous, coalesced preview work and reuse cached decoded data, so slider changes never block the main thread.
- Performance is regression-gated. `.github/workflows/release.yml` runs the 12 MP meter test with a 500 ms ceiling and the interactive preview-quality check on the `x86_64-apple-darwin` path; keep both there.
- Local gate commands:

  ```sh
  CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64' \
    cargo test --locked --release --target x86_64-apple-darwin -p spektrafilm-core --lib metering_preview_keeps_area_reduction_on_large_raw_frames
  CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64' \
    cargo test --locked --release --target x86_64-apple-darwin -p spektrafilm-core --lib interactive_preview_at_editor_quality_keeps_expected_detail
  ```

- Report timings with host, build mode, image dimensions, preview scale, and whether the number is engine-only or end-to-end. One local result is not a general performance promise; verify user-visible RAW behaviour separately from unit tests.

## Warm builds and fast iteration

- Keep the local artifact trees warm and never clear them between iterations: `target/macos-app` holds the Intel debug app (`x86_64-apple-darwin/intel-debug` for Cargo, `swift-x86_64-apple-macosx14.0` for SwiftPM), and the release test cache lives in `target/x86_64-apple-darwin/release`.
- Iterate with `rtk scripts/run_cached_debug_app.sh`. It rebuilds changed crates only, relinks incrementally, verifies, promotes, and opens `dist/negs-macos/Negs.app`. Its disk floor adapts to the tree (6 GiB cold, 1 GiB warm) and cannot be lowered: when space runs short, stop builds and reclaim from duplicate trees such as `target/debug`, then rebuild once so the next iteration stays incremental.
- For Rust-only feedback, build into the same warm tree: `cargo build --locked --profile intel-debug -p spektrafilm-native --target x86_64-apple-darwin --target-dir target/macos-app`. A whole-workspace build into `target/debug` compiles a second tree and doubles disk use.
- For Swift-only edits: `swift build --package-path macos --scratch-path target/macos-app/swift-x86_64-apple-macosx14.0 -c debug --triple x86_64-apple-macosx14.0`.

## UI verification: Cua Driver only

- Drive and inspect the running app with Cua Driver (`cua-driver`, installed at `~/.local/bin/cua-driver`). It reads the accessibility tree and a screenshot from a window in the background and can click, drag, scroll and type without moving the user's pointer.
- Element tokens belong to one read and one process: act on them through a batch, which re-reads and targets by role and name.

  ```sh
  cua-driver call get_window_state '{"pid":P,"window_id":W}'
  cua-driver call run_steps '{"app":"dev.negs.app","steps":[{"click":{"role":"button","name":"Add light"}}],"observe":{}}'
  ```

  A one-shot `call click` with an `element_token` from another invocation is refused as stale, and a pixel `drag` needs a `get_window_state` in the same session; both work inside `run_steps`.
- All UI checks, screenshots and interaction tests use Cua Driver. Do not substitute `osascript` or System Events clicks, `screencapture`, or moving the pointer by hand, and do not add a second automation dependency: there is no fallback. A check Cua Driver cannot run stays unrun and is reported as such rather than passing by another route.
- Keep the setup working: after an update run `cua-driver permissions status` and `cua-driver doctor`, and keep the app reachable by bundle id `dev.negs.app` with a real accessibility tree for the controls under test.

## Checks before a push

- Install the local push gate once per clone: `git config core.hooksPath .githooks`. `.githooks/pre-push` runs CI's first step (`cargo clippy` with `-D warnings`) on the crates the push touches, then `scripts/check_readme_screenshots.py`. Run `bash scripts/pre_push_gate.sh` by hand when a hook is not installed. `NEGS_SKIP_PREPUSH=1` bypasses it.
- Local Rust is newer than CI's `1.93.1`, so a local lint result can disagree with CI in both directions. `rustup toolchain install 1.93.1 --component clippy` reproduces CI, and the gate prefers that toolchain when it is present.
- A push is not checked by a build: run `rtk scripts/run_cached_debug_app.sh` for Swift/UI work and look at the screen. A green app build never lints a library target, which is how lint errors reached `main`.
- Read [`docs/macos-app-build.md`](docs/macos-app-build.md) before building or opening Negs; it owns build commands, the canonical app path, promotion checks, and visual acceptance. For app-wide UI consistency work or screenshot-based bugs, follow the screen audit in [`docs/native-macos-ui.md`](docs/native-macos-ui.md).
- Do not invoke XCTest or `swift test` in CI for this repository, and do not attempt a local XCTest run either. This workstation has Command Line Tools only, so the test target fails with `no such module 'XCTest'`; that is expected, not a blocker. Verify Swift through the app build and the screen check, and never report an XCTest run as a missing or pending verification.

## Build and package

- Serialize local builds: only one Cargo, SwiftPM, or packaging build at a time, including from another terminal or agent.
- Reuse the established outputs (`target/macos-app` for packaged app builds and SwiftPM scratch output under it); never create dated, per-feature, or duplicate build directories. This Intel workstation uses `MACOS_ARCHS=x86_64` with the default `BUILD_TARGET_DIR=target/macos-app`.
- `MACOS_ARCHS=x86_64 rtk bash scripts/package_macos_app.sh` builds the optimized Intel package; the gate verifies feature strings, source revision, Intel architecture, signature, and the single canonical app bundle. Local package builds keep caches unless `CLEAN_BUILD_CACHE=1` is set deliberately.
- Reclaim build-cache space only through `scripts/cleanup_storage.py`, after stopping builds, and never during normal iteration.
- Public CI and release builds must stay reproducible without local files, external LUTs, or developer credentials. Keep third-party assets out of source tarballs.
- Fork release publishing (debug-bundle assets, `gh` target, note requirements): [`docs/agents/fork-release.md`](docs/agents/fork-release.md).
- README captures and the capture manifest: [`docs/agents/readme-captures.md`](docs/agents/readme-captures.md).
