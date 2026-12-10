# Template layer

This repository carries the host-native engineering layer from
`agent-engineering-template`, adapted to Negs. It does not replace the
app-specific instructions in `AGENTS.md`.

## What was adopted

| Template piece | Here |
| --- | --- |
| One command interface | `./bin/tpl` |
| Default policy: RTK, Ponytail, Caveman | `docs/engineering/agent-policy.md` |
| Audit, context and routing | `docs/agents/audit.md`, `context-management.md`, `routing.md` |
| Model-neutral roles | `.agents/roles/`, `scripts/agent-role.sh`, `scripts/check-roles.py` |
| Repository skills | `.agents/custom-skills/` (audit, context, discovery, orchestration) |
| Capability probe | `scripts/agent-capabilities.sh`, `./bin/tpl capabilities` |
| Agent evals | `scripts/agent-eval.sh`, `evals/`, `./bin/tpl eval` |
| Security and SDK contract | `docs/agents/security.md`, `docs/agents/sdk-adapter.md` |
| Structural quality gate | `scripts/validate.sh`, run by `./bin/tpl check` |
| Environment audit and status | `scripts/doctor.sh`, `scripts/status.sh` |
| RTK install and hook | `scripts/rtk.sh ensure`, `scripts/rtk.sh hook` |
| Bounded autonomous loop | `scripts/ralph.sh`, `docs/automation/ralph.md` |
| YAML handoff, ledger and code map | `scripts/handoff.sh`, `scripts/ledger.sh`, `scripts/code-map.sh` |
| Optional TUI helper | `scripts/tmux-agent.sh` |
| Policy skills | `.agents/skills/ponytail`, `.agents/skills/caveman` |
| Fast CI gate | `.github/workflows/template-checks.yml` |

## Command map

| Command | Runs |
| --- | --- |
| `./bin/tpl bootstrap` | `scripts/rtk.sh ensure` |
| `./bin/tpl build` | `scripts/warm_app_build.sh` on Linux checkouts; refused on macOS |
| `./bin/tpl run` / `open` | `rtk scripts/open_ci_app.sh` (or the script without RTK) |
| `./bin/tpl test` | `scripts/check_stats.sh` on macOS; says not run elsewhere |
| `./bin/tpl lint` / `format` | Reports that CI runs them; exits 0 |
| `./bin/tpl role` | List, show or check `.agents/roles/` |
| `./bin/tpl capabilities` | Report Native, Portable or Minimum and declared tools |
| `./bin/tpl eval` | Run an isolated eval scenario with any agent command |
| `./bin/tpl handoff` | Write, resume, show or check `docs/automation/handoff.yaml` |
| `./bin/tpl ledger` | Append or read `docs/automation/ledger.md` |
| `./bin/tpl map` | Print a token-lean structural map of tracked files |
| `./bin/tpl check` | `scripts/validate.sh` |
| `./bin/tpl clean` | `scripts/cleanup_storage.py --build-caches` (report only) |
| `./bin/tpl status` | `scripts/status.sh` |
| `./bin/tpl doctor` | `scripts/doctor.sh` |
| `./bin/tpl build-clean` / `build-release` | Refused; CI builds and packages |

## Deliberate deviations

- **No local app build in the gate.** The template builds a smoke program and
  runs `BUILD_CMD`. Negs builds only through the warm app script on Linux and
  packages only in CI, so `./bin/tpl check` is structural. A green check says
  nothing about the app. The macOS workflow owns the app build; the user
  verifies the screen.
- **CI-only lint and tests.** `ruff`, `clippy` and the Swift statistics tests
  run on the macOS runner. `./bin/tpl test` runs the statistics check only on
  macOS and otherwise reports it as not run.
- **Existing app docs stay canonical.** `AGENTS.md`, `docs/macos-app-build.md`,
  `docs/agents/` and `docs/codebase/` keep their app rules. The new agent docs
  add the audit, context, routing, role and eval layer; they do not restate
  build recipes.
- **Partial skill set.** Only the policy skills are installed (`Ponytail`,
  `Caveman`); the other template skills stay in the user's global install. The
  four repository-specific skills are local because they define this layer's
  workflow.
- **No self-contained project commands.** The template's
  `config/project.env` is replaced by the fixed `bin/tpl` map, because the
  warm-build and CI-only rules must not be configurable away.
- **`scripts/validate.sh` checks structure, not the app.** C01-C27 cover this
  layer. App behaviour belongs to `.github/workflows/source-of-truth-macos.yml`.
- **Borrowed continuity ideas stay local.** YAML handoff, resume, ledger and the
  structural map adapt Continuous-Claude-v3 (MIT) without its hooks, daemon,
  Docker or PostgreSQL. No code is vendored.
- **Ralph stays local.** It commits on `main` and closes the issue after the
  gate; a person pushes. It writes a local checkpoint before each iteration,
  stages tracked edits and new source files, never new photos or LUTs, and
  never builds or packages the app.
- **SDK is optional.** `docs/agents/sdk-adapter.md` maps the Codebuff SDK to the
  role pack. The SDK is not installed, imported or run by this layer.

## Verification

`docs/engineering/validation.md` lists each requirement with the check that
proves it. The fast workflow runs the same gate on Ubuntu, so local and remote
agree on this layer.
