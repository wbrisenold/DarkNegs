# App audit — 2026-12-04 (after removing the walk-away loop)

First pass of the redone audit, run right after the unattended loop was removed in
`0c62b0b5`. It checks the surfaces a removal leaves behind and starts the area list.

## What was checked and found clean

- `make help` lists only the remaining targets: help, test, lint, format, ci, docs-gate, clean.
- Every shell script parses (`bash -n`) and `ruff check scripts tools` passes.
- `cclint --type context` passes on `AGENTS.md` and `CLAUDE.md`.
- No instruction file or Makefile target still names the removed launcher, headless driver or
  launchd host (`agent-start`, `agent-cycle`, `agent-headless`, `agent-stop`, `agent-logs`).

## Findings

1. **Cost script's cap is silently gone.** `scripts/agent-cost.sh` still sources
   `agent.config` behind a `[ -f ]` guard and reads `AGENT_MAX_DAILY_USD`; the file no longer
   exists, so `under-cap` has no cap and reports against a value nothing sets.
2. **PR review guidance points at a removed file.** `.claude/commands/review-prs.md` refers
   three times to `docs/unattended-rules.md`, including the commands to run and post local
   checks.
3. **`STATUS.md` still advertises the loop.** Its table row says "Unattended agent loop —
   Freebuff-only, blocked upstream; supervised cycle works", but neither the loop nor the
   supervised cycle exists now.

## Not findings (historical, left alone)

- `plans/*.md` and `plans/pr-73-body.md` mention the removed driver; they are records of
  past changes, not live guidance.
- `docs/iphone-leica-bounded-regression-handoff.md` uses "unattended" in its own bounded-batch
  sense, unrelated to the removed loop.

## Areas still to audit

Core conversion and pipeline; film edge, tiling and tiled export; IO, metadata and CLI; web
workspace and native helper; SwiftUI library and editor; docs, guidance, tests and fixtures.
