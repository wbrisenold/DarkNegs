# Template layer

This repository now carries the host-native engineering layer from
`agent-engineering-template`, adapted to Negs. It does not replace the
app-specific instructions in `AGENTS.md`.

## What was adopted

| Template piece | Here |
| --- | --- |
| One command interface | `./bin/tpl` |
| Default policy: RTK, Ponytail, Caveman | `docs/engineering/agent-policy.md` |
| Structural quality gate | `scripts/validate.sh`, run by `./bin/tpl check` |
| Environment audit | `scripts/doctor.sh`, `./bin/tpl doctor` |
| Status screen | `scripts/status.sh`, `./bin/tpl status` |
| RTK install and hook | `scripts/rtk.sh ensure`, `scripts/rtk.sh hook` |
| Bounded autonomous loop | `scripts/ralph.sh`, `docs/automation/ralph.md` |
| Policy skills | `.agents/skills/ponytail`, `.agents/skills/caveman` |
| Fast CI gate | `.github/workflows/template-checks.yml` |

## Command map

| Command | Runs |
| --- | --- |
| `./bin/tpl bootstrap` | `scripts/rtk.sh ensure` |
| `./bin/tpl build` | `scripts/warm_app_build.sh` (Linux checkouts only) |
| `./bin/tpl run` / `open` | `rtk scripts/open_ci_app.sh` (or the script without RTK) |
| `./bin/tpl test` | `scripts/check_stats.sh` on macOS; says not run elsewhere |
| `./bin/tpl lint` / `format` | Reports that CI runs them; exits 0 |
| `./bin/tpl check` | `scripts/validate.sh` |
| `./bin/tpl clean` | `scripts/cleanup_storage.py --build-caches` (report only) |
| `./bin/tpl status` | `scripts/status.sh` |
| `./bin/tpl doctor` | `scripts/doctor.sh` |
| `./bin/tpl build-clean` / `build-release` | Refused; CI builds and packages |

## Deliberate deviations

- **No local app build in the gate.** The template builds a smoke program and
  runs `BUILD_CMD`. Negs builds only through the warm app script on Linux and
  packages only in CI, so `./bin/tpl check` is structural. A green check says
  nothing about the app.
- **CI-only lint and tests.** `ruff`, `clippy` and the Swift statistics tests
  run on the macOS runner. `./bin/tpl test` runs the statistics check only on
  macOS and otherwise reports it as not run.
- **Existing docs stay canonical.** `docs/macos-app-build.md`,
  `docs/agents/`, `docs/codebase/` and `AGENTS.md` keep their rules. The new
  docs add the agent policy and the mapping; they do not restate build recipes.
- **No self-contained project commands.** The template's
  `config/project.env` is replaced by the fixed `bin/tpl` map, because the
  warm-build and CI-only rules must not be configurable away.
- **`scripts/validate.sh` checks structure, not the app.** C01-C13 cover this
  layer. App behaviour belongs to `.github/workflows/source-of-truth-macos.yml`.
- **Ralph stays local.** It commits on `main` and closes the issue after the
  gate; a person pushes. The loop never builds or packages the app.

## Verification

`docs/engineering/validation.md` lists each requirement with the check that
proves it. The fast workflow runs the same gate on Ubuntu, so local and remote
agree on this layer.
