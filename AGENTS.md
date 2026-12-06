# Negs project guidance

## Verification: headless checks only

- Run headless checks: `cargo test` for the crate you touched, the regression-gate commands below, `cargo clippy`, and the `scripts/` checks the pre-push gate drives. Builds are fine: `cargo build`, `swift build`, `rtk scripts/run_cached_debug_app.sh`.
- The user verifies the app: opens it, tries the change. Ask; wait for verdict.
- Say what each headless result proves. Behaviour stays unverified until the user tests it. A build, a passing test or a screenshot you took is not a UI pass.
- Never drive the app: no CUA Driver, no accessibility-tree reads or screenshots of the running app, no `osascript` or System Events, no synthetic clicks, drags or keystrokes. A check only UI automation could run stays unrun, reported as such.

## Targets and repository boundaries

- Only Negs checkout: `/Users/A1990/Downloads/negs-main-source-truth`, branch `main`, one Git worktree. `scripts/ensure_canonical_checkout.py` enforces it and holds the full rule: debug builds may carry local uncommitted changes; release packaging needs a clean pushed commit.
- Codebase-memory graph alias: `negs-source-truth`. Use the alias with graph tools, not the filesystem path.
- Workstation target: Intel macOS (`x86_64-apple-darwin`). Keep Intel build, preview and packaging paths working in native changes.
- `origin` is this fork (`wbrisenold/DarkNegs`); `upstream` stays `noahhaasis/negs`. Fork work goes to `origin`, never upstream `main`.
- Core image processing belongs in the Rust crates. SwiftUI owns macOS presentation and interaction. Preserve CLI, web and non-macOS builds unless a task narrows scope.
- Keep generated output (`target/`, `.build/`, `/dist/`), personal image assets and locally licensed LUTs out of Git. No user photos or local app bundles in commits.
- Issues and pull requests: [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).

## Steering files

- Build recipes belong in [`docs/macos-app-build.md`](docs/macos-app-build.md), not here or `CLAUDE.md`. Copied recipes go stale every time this repository checked: `--dev` packaging, `swift test` and worktree seeding all survived months after their gates rejected them.

## Always-on working skills

- Read a skill's `SKILL.md` in full before applying it; follow only what that file says. Unavailable: say so, don't claim it.
- Load Ponytail (`/Users/A1990/.codex/skills/ponytail/SKILL.md`) for the smallest possible change; Caveman when the user asks for brevity or fewer tokens. Other tasks get plain prose and the complete fix.
- Editing agent guidance or skills: run `cclint` on the changed file (`~/.local/bin/cclint`; from source `go install github.com/dotcommander/cclint@latest`). Skills live in `.agents/skills/<name>/SKILL.md`, reference docs in `docs/agents/`, so both need an explicit type: `cclint --type skill <SKILL.md>` and `cclint --type context <doc.md>`. A bare `cclint` reaches only the root context file here.

## Code comments

- Write every new or edited comment terse, in the caveman register: drop articles (`a`, `an`, `the`), filler and hedging, let fragments stand. Covers `//`, `///` and `//!` alike, Rust and Swift.
- Keep technical substance exact. Never drop `not`, `never`, `no`, `only` or `except`; keep numbers, units, code symbols, API names and error strings unchanged. Changing meaning is worse than saving words.
- State each fact once. A comment that explains why may run a sentence longer than the code it describes; never a paragraph.
- `// SAFETY:` comments, and anything about data loss, destructive actions or security, stay full unambiguous prose.
- Do not churn a file only to shorten existing comments. Crate pass in progress, one crate at a time.

## Work routing

- Harness with subagents: one fresh-context subagent per actionable task. Parent keeps scope, user updates, integration and the serialised build. Reuse that subagent for follow-ups on the same outcome; new one for a new outcome.
- Subagents share this checkout: one source-writing task at a time, and every worker gets the build-serialisation rule.

## Repository cleanup review

- `repoclean`: optional MIT GitHub CLI, https://github.com/dotcommander/repoclean (`~/.local/bin/repoclean`). Start `repoclean --path "$PWD" --report --findings`; inspect actions with `--apply` (dry-run).
- Its Go Git reader can't open a checkout with `extensions.worktreeConfig` set, and then reports every file untracked; keep it unset (`git config --unset extensions.worktreeConfig`). Verify tracked status with Git itself before acting on a finding.
- Never pass `--confirm` here. Its rules flag required scientific CSV data and active specs; its delete plan removes `target/**/incremental`, `target/**/examples` and `.fingerprint` entries, warm-build state, not junk. Apply only individually verified changes.
- Protected: `target/`, `macos/.build/`, `dist/`, fixtures, licensed assets, user files. Record remaining candidates and why they stay.

## Culling

- The Library's Cull sheet is OpenPhotoCull 1:1 (`zwoodard/OpenPhotoCull@8824c83`, MIT): same thresholds, verdicts, grouping, chips and keyboard. `crates/negs-cull` holds the pure maths; `spektrafilm-native` bridges `cull_analyze`, `cull_regroup`, `cull_cluster`; Vision stays in `CullAnalyzer.swift`; no second model.
- Results live in `LibraryPhoto.analysis` (catalog schema 4). Ratings and flags stay in the `.negs` sidecars: keep → picked, delete → rejected, unmark → none. Never add a cull-only mark store.
- `CullReview.swift` opens over the Library's visible scope. Grouping uses stored timestamp + dHash only, so duplicate/scene threshold changes regroup without decoding; blur/exposure thresholds refilter instantly.
- Port map and deviations: [`docs/codebase/negs-cull.md`](docs/codebase/negs-cull.md). The deliberate mapping deviations are SwiftUI/AppKit instead of React/Tauri, the 1024 px analysis frame, the native helper's camelCase `subjectFocus` field, cached thumbnails in the detail/comparison views, catalog persistence, and scoping to the Library's visible photographs. Keep each listed there.

## Library and sidecar metadata

- A photograph's rating and flag live in its `.negs` sidecar. Editor and Library workspace both read and write them there: `PhotoLibrary.setFlag`/`setRating` hand the change to `EditorModel.libraryFlagsChanged`, and `PhotoLibrary.reloadMetadata` takes each sidecar's values when the Library opens. The Library catalog only mirrors them. Never add a second store for ratings or flags; never reset one view from a cached copy of the other.
- Catalog `metadataSynced` covers catalogs written before that sharing: their ratings and flags go into the sidecars once, on first Library open, so earlier rejects aren't lost. Don't remove the migration without moving that data first.

## Preview performance contract

- Interactive RAW previews at or below 38% of source dimensions. `EditorModel.rawPreviewScale(requested:)` is the single clamp: requested quality may be lower, never higher. Full-resolution export stays separate from the interactive preview path.
- Expensive full-frame exposure metering stays on the reduced-area meter path; don't restore a full-resolution wide-kernel blur for the meter. Keep preview work async and coalesced, and reuse cached decoded data, so slider changes never block the main thread.
- Performance is regression-gated. `.github/workflows/release.yml` runs the 12 MP meter test with a 500 ms ceiling and the interactive preview-quality check on the `x86_64-apple-darwin` path; keep both there.
- Local gate commands:

  ```sh
  CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64' \
    cargo test --locked --release --target x86_64-apple-darwin -p spektrafilm-core --lib metering_preview_keeps_area_reduction_on_large_raw_frames
  CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64' \
    cargo test --locked --release --target x86_64-apple-darwin -p spektrafilm-core --lib interactive_preview_at_editor_quality_keeps_expected_detail
  ```

- Report timings with host, build mode, image dimensions, preview scale, and whether the number is engine-only or end-to-end. One local result is no general performance promise; verify user-visible RAW behaviour apart from unit tests.

## Warm builds and fast iteration

- Keep local artifact trees warm; never clear them between iterations. `target/macos-app` holds the Intel debug app (`x86_64-apple-darwin/intel-debug` for Cargo, `swift-x86_64-apple-macosx14.0` for SwiftPM); the release test cache lives in `target/x86_64-apple-darwin/release`.
- After a push, `rtk scripts/open_ci_app.sh` downloads the CI-built Intel app for that commit (waiting for the run) and opens it; use it instead of building locally when the warm trees are gone.
- Iterate with `rtk scripts/run_cached_debug_app.sh`. It rebuilds changed crates only, relinks incrementally, verifies, promotes and opens `dist/negs-macos/Negs.app`. Disk floor adapts to the tree (6 GiB cold, 1 GiB warm) and cannot be lowered: when space runs short it reclaims Cargo caches through `scripts/cleanup_storage.py` and rebuilds, so a refusal means non-build data filled the disk.
- Rust-only feedback, same warm tree: `cargo build --locked --profile intel-debug -p spektrafilm-native --target x86_64-apple-darwin --target-dir target/macos-app`. A whole-workspace build into `target/debug` compiles a second tree and doubles disk use.
- Swift-only edits: `swift build --package-path macos --scratch-path target/macos-app/swift-x86_64-apple-macosx14.0 -c debug --triple x86_64-apple-macosx14.0`.

## Checks before a push

- Install the local push gate once per clone: `git config core.hooksPath .githooks`. `.githooks/pre-push` runs CI's first step (`cargo clippy` with `-D warnings`) on the crates the push touches, then `scripts/check_readme_screenshots.py`, `scripts/check_sidecar_size_limit.py` (sidecars carry mask PNGs, so their size cap must stay above them), `ruff check .` and `ruff format --check .` for Python (config in `ruff.toml`; install `uv tool install ruff==0.17.0`). Run `bash scripts/pre_push_gate.sh` by hand when no hook is installed. `NEGS_SKIP_PREPUSH=1` bypasses it.
- CI pins the same `1.99.1` toolchain this workstation builds with, but any other local Rust can disagree with CI in both directions. `rustup toolchain install 1.99.1 --component clippy` reproduces CI; the gate prefers that toolchain when present.
- A green app build proves compilation, not behaviour: it never lints a library target, which is how lint errors reached `main`. The gate covers lint; the user covers the screen.
- Read [`docs/macos-app-build.md`](docs/macos-app-build.md) before building or opening Negs; it owns build commands and the canonical app path. Its UI acceptance section is the user's to run; [`docs/native-macos-ui.md`](docs/native-macos-ui.md) is reference for what they look at.
- No XCTest or `swift test` in CI here, and no local XCTest run either. This workstation has Command Line Tools only, so the test target fails with `no such module 'XCTest'`; expected, not a blocker. Verify Swift through the app build; never report an XCTest run as missing or pending verification.

## Build and package

- Serialize local builds: one Cargo, SwiftPM or packaging build at a time, including from another terminal or agent.
- Reuse established outputs (`target/macos-app` for packaged app builds and SwiftPM scratch output under it); never create dated, per-feature or duplicate build directories. This Intel workstation uses `MACOS_ARCHS=x86_64` with the default `BUILD_TARGET_DIR=target/macos-app`.
- `MACOS_ARCHS=x86_64 rtk bash scripts/package_macos_app.sh` builds the optimized Intel package; the gate verifies feature strings, source revision, Intel architecture, signature and the single canonical app bundle. Local package builds keep caches unless `CLEAN_BUILD_CACHE=1` is set deliberately.
- Reclaim build-cache space only through `scripts/cleanup_storage.py`, never by hand with `rm` over `target/`. `scripts/run_cached_debug_app.sh` runs it itself when free space sits under its floor, and only then (it refuses concurrent builds first); an iteration that already has room leaves the caches warm. Never reclaim during a running build.
- Public CI and release builds stay reproducible without local files, external LUTs or developer credentials. Keep third-party assets out of source tarballs.
- Fork release publishing (debug-bundle assets, `gh` target, note requirements): [`docs/agents/fork-release.md`](docs/agents/fork-release.md).
- README captures and the capture manifest: [`docs/agents/readme-captures.md`](docs/agents/readme-captures.md).
