# Negs — agent instructions

`AGENTS.md` is the binding instruction file for this checkout. Read it in full
every session; nothing here overrides it. This file only says what lives where.

## What lives where

- `AGENTS.md` — build targets, gates, build recipes. Authoritative.
- `docs/agents/` — issue tracker, fork releases, README captures.
- `bin/tpl` — host-native commands; `docs/engineering/template-layer.md` explains them.
- `docs/product.md`, `docs/architecture.md`, `docs/phases.md` — what Negs is.
- `docs/codebase/<crate>.md` — one page per crate, enforced by `make docs-gate`.
- `logs/progress.md` — plain-English changelog. `logs/daily/` — session logs.

## Hard limits

- No push to `upstream` (`noahhaasis/negs`) and no direct push to `main`.
- No release publishing without a human present.
- No driving or screenshotting the macOS app; the human verifies visuals.
- One build at a time; keep `target/macos-app` warm.
- The only local Cargo command is `scripts/warm_app_build.sh`; `scripts/warm_build_gate.py` blocks the rest. Details in `AGENTS.md`.
- No user photos, licensed LUTs, or `web/sample` assets in commits.

## Agent skills

### Issue tracker

GitHub Issues on `wbrisenold/DarkNegs`, via `gh --repo wbrisenold/DarkNegs`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context (`GLOSSARY.md` and `docs/adr/` at the repo root, neither present yet). See `docs/agents/domain.md`.
