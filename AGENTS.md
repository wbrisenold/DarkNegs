# Negs project guidance

## Project target

- Linux GPUI desktop in `app/` is the only supported application. Shared behavior
  belongs in the Rust crates. The app builds as `app/target/dev-fast/Negs` for local production verification.
- FlashRaw develops every RAW. rawler is TIFF/EXIF metadata-only. Preserve the
  existing sidecar shape and export behavior unless a task changes them.
- Social export decisions live in `docs/social-export-design.md`, the spec and
  `docs/tickets/social-export/`.

## Verification

- `./bin/tpl build` and `./bin/tpl check` are the local gates named by project
  tasks. CI targets Linux. Do not push unless the user asks.
- UI testing is local only. GitHub CI builds, tests and packages the app; it
  does not run UI checks. Do not add UI checks to GitHub workflows.
- Always test app changes in an isolated headless Sway session with
  [`tidynest/headless-wayland-harness`](https://github.com/tidynest/headless-wayland-harness)
  and its virtual pointer and keyboard input. Launch the built Linux app inside
  the harness and test the changed screen: drive clicks, keys and drags, take
  screenshots, and check the expected result. This is `hgui` verification:
  reproducible Wayland display, clean temporary profile/cache, writable export
  folder, and controlled environment. Record commands and results in ticket or
  audit.
- Also run host verification for app/export changes. This is separate from
  `hgui`: launch same fresh `app/target/dev-fast/Negs`, same
  `target/dev-fast/spektrafilm`, same WGPU environment, same real RAW input,
  writable export folder, and fresh profile; run from host desktop only after
  isolated gate passes. Drive host app with CUA/Desktop Commander input and
  screenshots, not blind process launch. Record host display, launcher/path,
  environment, exact error or output, and timing. Never treat host pass as
  replacement for hgui pass; never treat hgui pass as proof host
  launcher/display works.
- Local host CUA uses `ydotool` for pointer input, `wtype` for keyboard input,
  and `grim` for screenshots. Run [`scripts/host_ui_gate.sh`](scripts/host_ui_gate.sh)
  after installing these tools and granting `ydotool` access to `/dev/uinput`.
  Host gate failure from missing input permission is unverified, not a pass.
- Host and hgui must use same production binaries and worker path. Fix code or
  launch environment so host matches hgui; do not add host-only fallback,
  alternate renderer, or bridge that changes export settings. Host tests must
  not use user profile or overwrite user photos.
- `scripts/Negs-GPU-Test` may set `SPEKTRAFILM_F32_CLI` to
  `scripts/negs-export-bridge`. This bridge only normalizes input path and
  worker environment; it does not change Negs export arguments or use hgui as
  an exporter. Progress and open-folder state remain owned by Negs.
- Use local RAW fixture folder `~/Pictures/PIC Imports` for app and export harness
  tests when available. Select real camera RAW (CR3, CR2, NEF, ARW or DNG); do not
  substitute `docs/card.jpg` for RAW behavior. Never copy user RAW files into Git.
- For every visible UI update, capture fresh README-quality screenshots from the
  isolated harness and keep them with the README assets when they document the
  current UI. Never capture README screenshots from host desktop.
- Say what each CI result proves. A build or a passing test is not a UI pass;
  the isolated Sway screen check is. If the harness cannot run, say why and
  report the UI check as unverified.

## Repository boundaries

- Work in the current checkout and preserve unrelated working-tree changes.
- `origin` is this fork (`wbrisenold/DarkNegs`); `upstream` stays `noahhaasis/negs`. Fork work goes to `origin`, never upstream `main`.
- Core image processing belongs in the Rust crates; GPUI owns presentation and interaction.
- Keep generated output (`target/`, `app/target/`, `/dist/`), personal image assets and locally licensed LUTs out of Git. No user photos or local app bundles in commits.
- Issues and pull requests: [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).

## Steering files

- Linux build workflow lives in [`docs/development.md`](docs/development.md). Keep this file focused on durable agent rules.

## Always-on working skills

- Read a skill's `SKILL.md` in full before applying it; follow only what that file says. Unavailable: say so, don't claim it.
- Load Ponytail (`.agents/skills/ponytail/SKILL.md`) for every coding task: smallest complete change, caller/test coverage, and explicit skipped checks. Load Caveman (`.agents/skills/caveman/SKILL.md`) for every agent response; keep communication terse while preserving technical substance.
- Use swarm subagents for broad audits and independent investigations. Keep subagent work read-only unless write scopes are disjoint; serialize source edits and builds.
- Editing agent guidance or skills: run `cclint` on the changed file (`~/.local/bin/cclint`; from source `go install github.com/dotcommander/cclint@latest`). Skills live in `.agents/skills/<name>/SKILL.md`, reference docs in `docs/agents/`, so both need an explicit type: `cclint --type skill <SKILL.md>` and `cclint --type context <doc.md>`. A bare `cclint` reaches only the root context file here. Its `--type agent` schema does not apply to `.agents/roles/`; those model-neutral prompts use `scripts/check-roles.py` and `./bin/tpl role check`.
- Rust changes also pass BeautifulRust gate: `cargo clippy --all-targets --all-features -- -D warnings`, through serialized build policy.

## Code comments

- Write every new or edited comment terse, in the caveman register: drop articles (`a`, `an`, `the`), filler and hedging, let fragments stand. Covers `//`, `///` and `//!` alike.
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
- Protected: `target/`, `app/target/`, `dist/`, fixtures, licensed assets, user files. Record remaining candidates and why they stay.

## Library

- Read [`docs/library.md`](docs/library.md) for Library behaviour. Keep ratings and flags in `.negs` sidecars; do not add a second catalog or mark store.
- Keep Library data and interaction in the Rust crates and GPUI app. Preserve originals during import and keep selection separate from persistent photo facts.

## Culling

- The cull surface follows OpenPhotoCull 1:1 (`zwoodard/OpenPhotoCull@8824c83`, MIT): same thresholds, verdicts, grouping, chips and keyboard. `crates/negs-cull` owns the pure maths; `spektrafilm-native` bridges the analysis commands; no second model.
- Keep cull analysis keyed by source path, size and modification date. Ratings and flags stay in `.negs` sidecars: keep → picked, delete → rejected, unmark → none. Never add a cull-only mark store.
- Grouping uses stored timestamp + dHash only, so duplicate/scene threshold changes regroup without decoding; blur/exposure thresholds refilter instantly.
- Port map and deviations: [`docs/codebase/negs-cull.md`](docs/codebase/negs-cull.md). Keep the deliberate deviations listed there.

## Preview performance contract

- Interactive RAW previews stay at or below 38% of source dimensions. Keep full-resolution export separate from interactive preview.
- Expensive full-frame exposure metering stays on the reduced-area meter path; don't restore a full-resolution wide-kernel blur for the meter. Keep preview work async and coalesced, and reuse cached decoded data, so slider changes never block the main thread.
- Performance changes must retain the focused regression checks defined by the Linux CI workflows.
- Report timings with host, build mode, image dimensions, preview scale, and whether the number is engine-only or end-to-end. CI is one host, not a general performance promise; verify user-visible RAW behaviour apart from tests.

### Preview pipeline contract

- Open path may show placeholder or reduced preview immediately; it must not wait
  for settled/full-resolution develop before showing usable image.
- Quick/interative frame is display-ready only. Save Preview, thumbnail filing and
  Fast export require non-interactive export-resolution frame.
- Keep one reduced source decode per open photograph. Reuse it across edits,
  quick/settled renders and film thumbnails; never decode source for each slider.
- Developed-preview cache entries are keyed by source identity and edit state;
  changing one photograph must not evict another photograph's valid frame.
- Full-resolution develop stays export/zoom work. Do not make editor readiness
  depend on it.
- `tests/preview_pipeline.sh` is hard gate for these invariants. Update gate and
  focused tests together when changing render lifecycle.
- `tests/edit_persistence.sh` is hard gate for edit restoration. Every inspector
  edit must survive photo changes and reopen; update gate and focused tests
  together when changing restore or sidecar paths.
- Export owns separate full-resolution work and sibling staging. Encode metadata
  into staging, then atomically replace destination; never write partial export
  directly to final path. Fast export reuses only export-resolution frame with
  matching state, colour space and output settings.

## Build workflow

- Builds are strictly serialized. `.cargo/config.toml` sets `jobs = 1`, and
  `scripts/warm_app_build.sh` takes a non-blocking lock. Never start a second
  Cargo build, check, test or package command while one is running; a lock
  refusal is a regression-gate failure, not a reason to bypass the guard.
- `python3 scripts/check_build_policy.py` is a hard regression gate for this
  rule and must pass before build-policy changes are accepted.

- **Before every build**: read `docs/agents/build-issues.md` to see the current known issues and state.

- Local artifact trees are disposable. Reclaim them with
  `python3 scripts/cleanup_storage.py --build-caches --apply` after stopping
  downloads; review the dry-run output first.
- Build the Linux app with `./bin/tpl build`, then test
  `app/target/dev-fast/Negs` in the isolated headless Sway harness for every app
  change.
- Canonical user launch is `./bin/negs`; it supplies repo root, bridge, GPU
  environment and profile. Never use raw `app/target/dev-fast/Negs` as user
  launcher; that artifact needs launch context supplied by `bin/negs`.
- `.githooks/pre-push` is a no-op locally. Build locally first; if CI fails after that, fix on `main` and push again.

## Local warm build gate

- This is the first build step on Linux, before any GitHub failure work. Linux checkouts build the GPUI app through `scripts/warm_app_build.sh` only: `dev-fast` app binary, `spektrafilm-native`, and Fast exporter `spektrafilm`, nothing else. These are production-verification binaries. It skips whichever binary is newer than its sources, so a warm tree costs one check. `--check` reports staleness without building.
- `scripts/warm_build_gate.py` is a PreToolUse hook that blocks every other `cargo build`, `check`, `clippy`, `test`, `run`, `bench`, `fix`, `doc`, `install` and `package`, and passes all other commands. Registered as a standing tool rule, so it holds in every session.
- Keep the warm build limited to its configured packages and `dev-fast` profile.

## Checks before a push

- Build the Linux GPUI app first: `./bin/tpl build`, then `./bin/tpl check`. Push `main` to `origin` after both pass; CI then runs Python lint and format, Rust clippy, regression tests and the Intel package gate. CI does not run UI checks.
- A green local build or CI app build proves compilation and packaging, not behaviour. The isolated Sway screen check covers the screen.
- `./bin/tpl ui-check` is hard UI gate for app changes. It must pass in isolated Sway before handoff; host-desktop checks do not count.
- Read [`docs/development.md`](docs/development.md) for the Linux build path and local UI test setup. UI testing is local only and mandatory; a build is not a screen pass.
- Run only focused checks required by the task or repository instructions.

## Build and package

- Linux CI builds the GPUI application. Keep builds reproducible without local
  files, personal photographs or locally licensed LUTs.
- Reclaim build-cache space only through `scripts/cleanup_storage.py`, never by hand with `rm` over `target/`. Never reclaim during a running download.
- Keep README images aligned with the Linux app.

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
- Structural gate: `./bin/tpl check` runs `scripts/validate.sh`. It checks
  repository structure; it does not prove app behavior.
- Autonomous work: `scripts/ralph.sh`, one `ready-for-agent` issue per
  iteration, progress in `docs/automation/progress.md`. Its prompt loads the
  audit, context and routing rules and writes a local checkpoint. It never
  pushes.
- Verification status: `docs/engineering/validation.md`.
