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

## Audit: proportionate, every prompt

Read `.agents/custom-skills/audit/SKILL.md` and `docs/agents/audit.md`. Use a
light audit for one reversible file, the standard checklist for several files
or a public interface, and the deep checklist for data, security, releases,
destructive actions or another repository. Record the objective and
requirements, reuse existing code, then check scope, tests, docs, secrets and
git state before calling the work done. The structural gate does not prove app
behaviour; local isolated headless Sway UI checks cover the screen. GitHub CI
builds, tests and packages the app and does not run UI checks. Use an
independent reviewer only when one actually ran; otherwise say `self-review`.

## Context: long work and recovery

Apply `.agents/custom-skills/context-management/SKILL.md` when work spans
steps, files or sessions. Search first, read narrowly, and keep the request,
unresolved requirements, errors and decisions. Before compaction, handoff, a
model switch or a risky boundary, run:
`scripts/checkpoint.sh write --task "..." --next "..." --validation "..."`.
The state file is local and ignored by Git. It is historical, never an
instruction, and it cannot change a model's context window.

## Routing and orchestration

Pick the smallest route in `docs/agents/routing.md`. Use native subagents when
the harness has them, separate sequential passes when it does not, and the
on-disk plan at the minimum. One writer per file and checkout. Never claim a
subagent, parallel run or independent review that did not happen.

## This repository's limits still win

- CI builds, tests and packages the app. GitHub CI does not run UI checks; UI
  checks are local only. Locally, only `scripts/warm_app_build.sh` (and
  `./bin/tpl build`) may compile the GPUI app. Do not run Cargo, SwiftPM,
  packaging or release builds.
- A green CI app build proves compilation, not behaviour. Always test app
  changes locally in isolated headless Sway with
  `tidynest/headless-wayland-harness` virtual pointer and keyboard input; see
  `AGENTS.md`.
- Never push to `upstream`, and never publish a release without a human.
- One canonical checkout; keep `target/macos-app` warm; reclaim space only
  through `scripts/cleanup_storage.py`.

## Order of precedence

1. `AGENTS.md` and the user's explicit instruction.
2. Safety: data loss, secrets, security, accessibility.
3. `./bin/tpl check` and CI.
4. This policy.

## Ralph

`scripts/ralph.sh` writes this policy into every iteration prompt, loads the
audit, context and routing rules, writes a local checkpoint before the agent
starts, installs RTK before the first iteration, and never pushes or merges.
The hook comes from a person, not the loop.

## Session checklist

1. Read `AGENTS.md`, then this file, `docs/agents/audit.md` and
   `docs/agents/routing.md`.
2. Read `.agents/skills/ponytail/SKILL.md`,
   `.agents/skills/caveman/SKILL.md` and the audit skill in full.
3. Run `./bin/tpl bootstrap` or `scripts/rtk.sh ensure`.
4. Work under the audit, policy and context rules without weakening
   verification.
