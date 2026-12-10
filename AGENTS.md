# Negs project guidance

## Top rule: build locally, then push

- On Linux, build the GPUI app locally first: `./bin/tpl build`, then open `app/target/release/Negs` and fix build errors. GitHub failures come after this local pass.
- Every change lands on `origin` `main` with a push. `upstream` stays read-only. Unpushed work is not done.
- CI remains the release gate for all platforms. Use it after the local build, not instead of it.

## Verification: local build first, CI second

- On Linux, `scripts/warm_app_build.sh` (through `./bin/tpl build`) is the first build gate. No raw local Cargo, SwiftPM or package builds. `scripts/package_macos_app.sh` refuses outside GitHub Actions. `scripts/run_cached_debug_app.sh` is a compatibility shim that opens the CI artifact.
- After the local build passes, push `main`; `.github/workflows/source-of-truth-macos.yml` lints, runs the regression gates, packages and verifies the Intel app. Open the verified macOS artifact with `rtk scripts/open_ci_app.sh [sha]`; on Linux, open `app/target/release/Negs`. Read failures with `gh run view <id> -R wbrisenold/DarkNegs --log-failed`.
- The user verifies the app: opens it, tries the change. Ask; wait for verdict.
- Say what each CI result proves. Behaviour stays unverified until the user tests it. A build, a passing test or a screenshot you took is not a UI pass.
- Never drive the app: no CUA Driver, no accessibility-tree reads or screenshots of the running app, no `osascript` or System Events, no synthetic clicks, drags or keystrokes. A check only UI automation could run stays unrun, reported as such.

## Targets and repository boundaries

- Only Negs checkout on macOS: `/Users/A1990/Downloads/negs-main-source-truth`; on this Linux host: `/home/ken/Work/DarkNegs`. Branch `main`, one Git worktree. `scripts/ensure_canonical_checkout.py` accepts the host's canonical root and holds the full rule: debug builds may carry local uncommitted changes; release packaging needs a clean pushed commit.
- Codebase-memory graph alias: `negs-source-truth`. Use the alias with graph tools, not the filesystem path.
- Two apps share this repo. The one the user runs is the GPUI app: source `app/`, binary `app/target/release/Negs`, built by `scripts/warm_app_build.sh`. `linux/` is a separate GTK4 port (`negs-linux`, `linux/build.sh`, `linux/run.sh`). A request about "the app" means `app/`; touch `linux/` only when the user names the GTK app.
- Workstation target: Intel macOS (`x86_64-apple-darwin`). Keep Intel build, preview and packaging paths working in native changes.
- `origin` is this fork (`wbrisenold/DarkNegs`); `upstream` stays `noahhaasis/negs`. Fork work goes to `origin`, never upstream `main`.
- Core image processing belongs in the Rust crates. SwiftUI owns macOS presentation and interaction. Preserve CLI, web and non-macOS builds unless a task narrows scope.
- Keep generated output (`target/`, `.build/`, `/dist/`), personal image assets and locally licensed LUTs out of Git. No user photos or local app bundles in commits.
- Issues and pull requests: [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).

## Steering files

- Build recipes belong in [`docs/macos-app-build.md`](docs/macos-app-build.md), not here or `CLAUDE.md`. Copied recipes go stale every time this repository checked: `--dev` packaging, `swift test` and worktree seeding all survived months after their gates rejected them.

## Always-on working skills

- Read a skill's `SKILL.md` in full before applying it; follow only what that file says. Unavailable: say so, don't claim it.
- Load Ponytail (`.agents/skills/ponytail/SKILL.md`) for the smallest possible change; Caveman (`.agents/skills/caveman/SKILL.md`) when the user asks for brevity or fewer tokens. Other tasks get plain prose and the complete fix.
- Editing agent guidance or skills: run `cclint` on the changed file (`~/.local/bin/cclint`; from source `go install github.com/dotcommander/cclint@latest`). Skills live in `.agents/skills/<name>/SKILL.md`, reference docs in `docs/agents/`, so both need an explicit type: `cclint --type skill <SKILL.md>` and `cclint --type context <doc.md>`. A bare `cclint` reaches only the root context file here. Its `--type agent` schema does not apply to `.agents/roles/`; those model-neutral prompts use `scripts/check-roles.py` and `./bin/tpl role check`.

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

## Library

- One root folder tree, recursively read. There are no albums, projects, smart collections or catalog database: `MediaLibrary.swift` owns the root bookmark, listing, filters, selection, folder creation, import and cull results. **Import Photos** copies files and `.negs` sidecars into the tree; originals stay put. `docs/library.md` is the behaviour reference.
- Ratings and flags live only in each photograph's `.negs` sidecar. `MediaLibrary.setFlag`/`setRating` queue the same `SidecarPatch` the editor uses, then mirror the values into `FolderPhotoLibrary`; Develop mirrors its own changes back. Never add a second store or a migration catalog.
- The Library is a three-pane Lumina-style surface: sidebar facets, justified mosaic or grid, inspector, filter chips, selection bar and keyboard. The root persists and a cached analysis is reused; selection does not.
- Missing files are remembered paths under the root, not catalog rows; their last rating and flag stay in the root's known-mark table. Choosing another root starts separate known tables. A root's scan never moves, copies or imports a photograph.

## Culling

- The Library's cull surface is OpenPhotoCull 1:1 (`zwoodard/OpenPhotoCull@8824c83`, MIT): same thresholds, verdicts, grouping, chips and keyboard. `crates/negs-cull` holds the pure maths; `spektrafilm-native` bridges `cull_analyze`, `cull_regroup`, `cull_cluster`; Vision stays in `CullAnalyzer.swift`; no second model.
- `MediaCull.swift` drives frames through `CullFrameAnalyzer`, writes `CullAnalysis` into `MediaLibrary`, and stores the cache in `MediaCull.json`, keyed by path, size and modification date. Ratings and flags stay in the `.negs` sidecars: keep → picked, delete → rejected, unmark → none. Never add a cull-only mark store.
- Grouping uses stored timestamp + dHash only, so duplicate/scene threshold changes regroup without decoding; blur/exposure thresholds refilter instantly.
- Port map and deviations: [`docs/codebase/negs-cull.md`](docs/codebase/negs-cull.md). Keep the deliberate deviations listed there.

## Preview performance contract

- Interactive RAW previews at or below 38% of source dimensions. `EditorModel.rawPreviewScale(requested:)` is the single clamp: requested quality may be lower, never higher. Full-resolution export stays separate from the interactive preview path.
- Expensive full-frame exposure metering stays on the reduced-area meter path; don't restore a full-resolution wide-kernel blur for the meter. Keep preview work async and coalesced, and reuse cached decoded data, so slider changes never block the main thread.
- Performance is regression-gated. `.github/workflows/release.yml` runs the 12 MP meter test with a 500 ms ceiling and the interactive preview-quality check on the `x86_64-apple-darwin` path; keep both there.
- The workflow runs those checks on the `x86_64-apple-darwin` path. Do not reproduce them locally.
- Report timings with host, build mode, image dimensions, preview scale, and whether the number is engine-only or end-to-end. CI is one host, not a general performance promise; verify user-visible RAW behaviour apart from tests.

## Build workflow

- Local artifact trees are disposable. Reclaim them with `python3 scripts/cleanup_storage.py --build-caches --apply` after stopping downloads; this removes `target/macos-app`, `target/x86_64-apple-darwin` and `target/debug`, preserving `target/release` and `dist/`.
- Linux: `./bin/tpl build` builds `app/target/release/Negs`; open that binary. macOS: `rtk scripts/open_ci_app.sh [sha]` waits for the CI run, downloads `negs-macos-intel-<sha>` into `dist/ci`, verifies the revision and `x86_64` slice, then opens it.
- Do not run raw `cargo build`, `scripts/package_macos_app.sh`, or the old debug builder. `swift build` is a compile check only; do not package or launch a local macOS build.
- `.githooks/pre-push` is a no-op locally. Build locally first; if CI fails after that, fix on `main` and push again.

## Local warm build gate

- This is the first build step on Linux, before any GitHub failure work. Linux checkouts build the GPUI app through `scripts/warm_app_build.sh` only: release app binary plus `spektrafilm-native`, nothing else. It skips whichever binary is newer than its sources, so a warm tree costs one check. `--check` reports staleness without building.
- `scripts/warm_build_gate.py` is a PreToolUse hook that blocks every other `cargo build`, `check`, `clippy`, `test`, `run`, `bench`, `fix`, `doc`, `install` and `package`, and passes all other commands. Registered as a standing tool rule, so it holds in every session.
- Never widen the warm build: no `--all-targets`, no examples, benchmarks, debug profile or extra packages. CI covers those. macOS packaging stays CI-only.

## Checks before a push

- Build the Linux GPUI app first: `./bin/tpl build`, then `./bin/tpl check`. Push `main` to `origin` after both pass; CI then runs the README screenshot check, Python lint and format, Rust clippy, regression tests and the Intel package gate.
- A green local build or CI app build proves compilation and packaging, not behaviour. The user covers the screen.
- Read [`docs/macos-app-build.md`](docs/macos-app-build.md) before opening Negs; it owns the CI artifact path. Its UI acceptance section is the user's to run; [`docs/native-macos-ui.md`](docs/native-macos-ui.md) is reference for what they look at.
- No XCTest here; this workstation has Command Line Tools only. `scripts/check_stats.sh` runs the Swift Testing statistics and Library file-operation checks locally; CI runs no `swift test`. Never report an XCTest run as missing or pending verification.

## Build and package

- Linux builds the GPUI app locally through `./bin/tpl build`. CI builds and packages the Intel macOS app; local macOS package builds are refused. Public CI and release builds stay reproducible without local files, external LUTs or developer credentials.
- Reclaim build-cache space only through `scripts/cleanup_storage.py`, never by hand with `rm` over `target/`. Never reclaim during a running download.
- Fork release publishing (debug-bundle assets, `gh` target, note requirements): [`docs/agents/fork-release.md`](docs/agents/fork-release.md).
- README captures and the capture manifest: [`docs/agents/readme-captures.md`](docs/agents/readme-captures.md).

## Template layer

This checkout also carries the host-native engineering layer from
`agent-engineering-template`. It does not override the rules above.

- Commands: `./bin/tpl` (`build` on Linux checkouts only, `run`, `check`,
  `handoff`, `ledger`, `map`, `doctor`, `status`, `clean`, `role`,
  `capabilities`, `eval`). The map and its deviations from the template are in
  `docs/engineering/template-layer.md`.
- Default policy: `docs/engineering/agent-policy.md` (RTK, Ponytail, Caveman).
  Run `./bin/tpl bootstrap` or `scripts/rtk.sh ensure` at session start.
- Audit every prompt: read `docs/agents/audit.md` and
  `.agents/custom-skills/audit/SKILL.md`. Scale a light, standard or deep audit
  to the risk. Independent review is claimed only when a fresh reviewer ran;
  otherwise say `self-review`.
- Long work: read `docs/agents/context-management.md` and
  `.agents/custom-skills/context-management/SKILL.md`. Use
  `scripts/checkpoint.sh write --task "..." --next "..."` before a handoff,
  compaction or risky boundary. For a fresh session use `./bin/tpl handoff
  write`, then `./bin/tpl handoff resume`; add `./bin/tpl ledger append` at a
  session boundary. `state.md`, `handoff.yaml` and `ledger.md` are local and
  ignored. `./bin/tpl map [path]` gives a structural outline before reading.
- Routing: start with the audit, then follow `docs/agents/routing.md` to the
  smallest route. Use native subagents when present, sequential passes when
  not. Never claim a subagent or parallel run that did not happen.
- Roles: `.agents/roles/` holds nine model-neutral prompts. Use
  `./bin/tpl role list`, `role show <name>` and `role check`. No role names a
  model or provider. The app stays outside the role pack.
- Capabilities and evals: `./bin/tpl capabilities` reports Native, Portable or
  Minimum; set `AGENT_SUBAGENTS=1` only when true. `./bin/tpl eval` runs any
  agent command against an isolated fixture; CI tests the runner with a stub.
- Security: `.agents/roles/` and `.agents/custom-skills/` are Markdown only.
  Read `docs/agents/security.md` before loading an agent, MCP server or SDK.
  The optional Codebuff SDK contract is `docs/agents/sdk-adapter.md`; it is not
  installed or required.
- Structural gate: `./bin/tpl check` runs `scripts/validate.sh`. It proves the
  layer's structure, not the app; the macOS CI workflow still builds and
  packages.
- Autonomous work: `scripts/ralph.sh`, one `ready-for-agent` issue per
  iteration, progress in `docs/automation/progress.md`. Its prompt loads the
  audit, context and routing rules and writes a local checkpoint. It never
  pushes.
- Verification status: `docs/engineering/validation.md`.
