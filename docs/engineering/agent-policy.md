# Agent policy

Default engineering policy for every agent session, subagent and Ralph
iteration in this repository. Read it after `AGENTS.md`, before the first
change. `AGENTS.md` still owns builds, packaging, forks and UI verification.

## Ponytail: the smallest complete change

Read `.agents/skills/ponytail/SKILL.md` in full (MIT,
<https://github.com/DietrichGebert/ponytail>, pinned in `skills-lock.json`).
This repo copy is the pinned one for this layer; the global path named earlier
in `AGENTS.md` is the always-on install.
Read the code the change touches, then take the first option that fully works:
skip what nobody asked for, reuse this codebase, the standard library, a
platform feature or an installed dependency, then write the minimum.

Finish every caller and fixture. Never cut validation, error handling that
prevents data loss, security, accessibility or calibration real hardware
needs. Non-trivial logic leaves one small test. A deliberate limit gets a
`shortcut: <limit>, <when to upgrade>` comment. Report what you skipped in one
or two lines.

## Caveman: terse, exact reporting

Read `.agents/skills/caveman/SKILL.md` in full, pinned in `skills-lock.json`
(source `Radzievskyi/caveman-codex`). The repo copy wins over the global path in
`AGENTS.md` for this layer.
Replies and progress lines answer first, without ceremony. Keep every fact.
Never drop `not`, `never`, `no`, `only` or `except`, and never change code,
commands, paths, numbers, units, API names or error strings. Commit messages,
comments and docs follow their own standards. Stop on "stop caveman" or
"normal mode".

## RTK: compact command output

RTK is a CLI proxy that compresses command output before the agent reads it
(Apache-2.0 core, BUSL-1.1 engine, <https://github.com/rtk-ai/rtk>). It is not
vendored; `scripts/rtk.sh` installs it when missing.

- Install at session start: `./bin/tpl bootstrap` or `scripts/rtk.sh ensure`.
  The official installer verifies the SHA-256 checksum and archive paths.
- If another program named `rtk` is on PATH, the script refuses to replace it
  and exits 3. Report it; do not force an install.
- If the install fails, say so once and run raw commands. Never block work.
- Use: prefix noisy commands (`rtk git diff`, `rtk gh run view`), or install
  the harness hook with `scripts/rtk.sh hook` (or name a harness). The harness
  restarts before the hook runs; until then use the prefix.
- Never hide a failure, warning or stack trace. Rerun with
  `rtk bypass <command>` when compacted output is unclear. Quote exact errors
  and paths in reports.

## This repository's limits still win

- CI builds, tests and packages the app. Locally, only
  `scripts/warm_app_build.sh` (and `./bin/tpl build`) may compile the GPUI app.
  Do not run Cargo, SwiftPM, packaging or release builds.
- A green CI app build proves compilation, not behaviour. The user verifies the
  screen. Never drive, screenshot or read the running app's accessibility tree.
- Never push to `upstream`, and never publish a release without a human.
- One canonical checkout; keep `target/macos-app` warm; reclaim space only
  through `scripts/cleanup_storage.py`.

## Order of precedence

1. `AGENTS.md` and the user's explicit instruction.
2. Safety: data loss, secrets, security, accessibility.
3. `./bin/tpl check` and CI.
4. This policy.

## Ralph

`scripts/ralph.sh` writes this policy into every iteration prompt, installs
RTK before the first iteration, and never pushes or merges. The hook comes
from a person, not the loop.

## Session checklist

1. Read `AGENTS.md`, then this file.
2. Read `.agents/skills/ponytail/SKILL.md` and
   `.agents/skills/caveman/SKILL.md` in full.
3. Run `./bin/tpl bootstrap` or `scripts/rtk.sh ensure`.
4. Work under all three without weakening verification.
