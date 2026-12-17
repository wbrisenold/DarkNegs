# Negs — agent instructions

`AGENTS.md` is the binding instruction file for this checkout. Read it in full
every session; nothing here overrides it. This file only says what lives where.

## What lives where

- `AGENTS.md` — build targets, gates, build recipes. Authoritative.
- `docs/agents/` — issue tracker, fork releases, README captures, audit,
  context, routing, roles, evals, security and the optional SDK adapter.
- `bin/tpl` — host-native commands; `docs/engineering/template-layer.md` explains them.
  `role`, `capabilities` and `eval` cover the agent layer.
- `.agents/roles/` — model-neutral role prompts. `.agents/custom-skills/` —
  audit, context, discovery and orchestration procedures.
- `docs/product.md`, `docs/architecture.md`, `docs/phases.md` — what Negs is.
- `docs/codebase/<crate>.md` — one page per crate, enforced by `make docs-gate`.
- `logs/progress.md` — plain-English changelog. `logs/daily/` — session logs.

## Hard limits

- No push to `upstream` (`noahhaasis/negs`). Every fork change goes to
  `origin` `main` with a push.
- No release publishing without a human present.
- UI changes are tested locally in isolated headless Sway with
  `tidynest/headless-wayland-harness`; GitHub CI does not run UI checks. See `AGENTS.md`.
- One local build at a time; only `scripts/warm_app_build.sh` may compile, and
  only on Linux checkouts. CI builds and packages the app.
- The only local Cargo command is `scripts/warm_app_build.sh`; `scripts/warm_build_gate.py` blocks the rest. Details in `AGENTS.md`.
- No user photos, licensed LUTs, or `web/sample` assets in commits.

## Agent skills

### Issue tracker

GitHub Issues on `wbrisenold/DarkNegs`, via `gh --repo wbrisenold/DarkNegs`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context (`GLOSSARY.md` and `docs/adr/` at the repo root, neither present yet). See `docs/agents/domain.md`.

### Agent intelligence

Audit every prompt with `docs/agents/audit.md` and
`.agents/custom-skills/audit/SKILL.md`. Long work checkpoints with
`scripts/checkpoint.sh`; routing is `docs/agents/routing.md`; roles are in
`.agents/roles/`. Use `./bin/tpl capabilities` before claiming subagents or
parallel work, and `./bin/tpl eval` for an isolated harness check.
