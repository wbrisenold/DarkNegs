# Negs — agent instructions

`AGENTS.md` is the binding instruction file for this checkout. Read it in full
every session; nothing here overrides it. This file only adds the unattended
contract on top of it.

## Unattended mode

Check for `.claude/unattended`. If present, read `docs/unattended-rules.md` and
follow it: one work package per cycle, branch from `main`, PR to `origin`
(`wbrisenold/DarkNegs`), never upstream. If absent, the human is present.

## What lives where

- `AGENTS.md` — build targets, gates, build recipes. Authoritative.
- `agent.config` — runtime, caps, and the cycle prompt.
- `docs/agents/` — issue tracker, fork releases, README captures.
- `docs/product.md`, `docs/architecture.md`, `docs/phases.md` — what Negs is.
- `docs/codebase/<crate>.md` — one page per crate, enforced by `make docs-gate`.
- `logs/progress.md` — plain-English changelog. `logs/daily/` — session logs.

## Hard limits

- No push to `upstream` (`noahhaasis/negs`) and no direct push to `main`.
- No release publishing from an unattended cycle.
- No driving or screenshotting the macOS app; the human verifies visuals.
- One build at a time; keep `target/macos-app` warm.
- No user photos, licensed LUTs, or `web/sample` assets in commits.
