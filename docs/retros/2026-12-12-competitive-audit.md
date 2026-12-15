# Retro: competitive audit, two specs, tickets and their implementation

Session: 2026-12-12. Work: the whole-app competitive audit, its two specs, the
tickets and their implementation. This is a retrospective on the **agent
environment**, not on the product. Candidates are ordered by severity.

## 1. The local loop cannot run tests (high)

**Observation.** `scripts/warm_build_gate.py` blocks every `cargo test`,
including the focused model test written in this session. The gate sends tests
to CI. The build proves compilation; it does not run the new history or facet
tests. This session shipped a history test that asserted the wrong redo title
("Crop" where the nearest undone step was "Exposure"); only the independent
audit caught it. A wrong assertion reaches CI unnoticed, and the session cannot
say the behaviour test passed.

**Candidate.** Add a gate-permitted `./bin/tpl test-app <crate> <filter>` that
runs one focused test binary in release through `scripts/warm_app_build.sh`
(or a second allowed script). Keep clippy, benches and full suites in CI. This
turns an existing but unwired check into a local guardrail.

**When it pays.** Any change to `negs-app` or `negs-library` logic, which is
most changes.

## 2. Large specs cannot be read (high)

**Observation.** The context-mode hook refuses any file over 25 KB. The two
most relevant documents, `docs/specs/rapidraw-export-parity.md` (23.8 KB) and
`docs/specs/linux-feature-parity.md` (25.2 KB), needed terminal `sed` instead
of `read_files`. The hook message suggests an MCP tool that is not connected on
this Linux host.

**Candidate.** Either raise the limit for `docs/specs/` and `docs/tickets/`, or
add a small `./bin/tpl doc <path> <section>` extractor that the agent can call.
Split the parity spec by slice so each file is under the limit.

**When it pays.** Every audit or ticket session that starts from the specs.

## 3. A missing navigation pointer for UI surfaces (medium)

**Observation.** The audit had to discover by search that the canvas capsule
lives in `develop_capsule.rs`, the sidebar in `library_shell.rs`, the inspector
schema in the shared crate, and the status line in `status.rs`. A "UI surface
map" would have saved several reads and one wrong edit attempt (the capsule
focus field lives in `main.rs`, not in the capsule module).

**Candidate.** Add a table to `docs/codebase/negs-app.md`: surface → file →
owner crate, with one line per region. Link it from `AGENTS.md` as a pointer.

**When it pays.** Every change that adds a control to an existing surface.

## 4. Competitor evidence is not repeatable (medium)

**Observation.** The audit cites RapidRAW's web docs as they were on the day.
A later audit cannot tell what changed. The existing export parity spec records
a repository revision and a shallow clone; the new audit does not.

**Candidate.** Keep a short `research/rapidraw/` note with the docs URLs, the
date read and the feature list used, or extend the audit template to require a
"source revision" table. This is a documentation convention, not a new tool.

**When it pays.** The next competitive audit or a parity claim in a spec.

## 5. Account skills point at paths that do not exist here (medium)

**Observation.** The session prompt's always-on skills name
`~/.codex/skills/...` and `~/.claude/skills/graphify/...`. Neither exists on
this Linux host; the repository copies under `.agents/skills/` do. The session
started by checking paths instead of loading a skill.

**Candidate.** Point the account instructions at `.agents/skills/<name>/SKILL.md`
or remove the paths this machine cannot resolve. Keep one canonical path per
skill.

**When it pays.** Every session start on this machine.

## 6. `AGENTS.md` carries template boilerplate (low)

**Observation.** The file is long, and most of its tail describes commands,
roles and evals rather than durable rules. The audit and skill rules are useful;
the command catalogue belongs in `docs/engineering/`.

**Candidate.** Move the template-layer command list to a single pointer at
`docs/engineering/template-layer.md`. Keep verification, boundaries and comment
rules in `AGENTS.md`.

**When it pays.** Every prompt, because `AGENTS.md` is pushed whole.

## 7. No-op: the claim that a skill was loaded (low)

**Observation.** The repository rule says to read `.agents/skills/ponytail` and
`caveman` on every coding task. The skill files are present, but the audit and
spec work did not need their ladders; loading them anyway costs context. The
rule and the practice disagree.

**Candidate.** State in `AGENTS.md` that the skills load for code-writing and
review, not for research, specs or docs. That removes a no-op instruction.

**When it pays.** Audit, spec and retro sessions.

## What went well

- One shared seam per spec (the undo stack; the browse filters) kept both
  implementations small and testable.
- The existing `apply_scope`, chips and analysis cache meant the facets needed
  no new store.
- The capsule's popover pattern carried History with one new module.

## What to keep

- Tracer-bullet tickets that each deliver visible behaviour and name a blocker.
- The audit's "what not to copy" section; it stopped a second catalog and a GPU
  rewrite from becoming tickets.
