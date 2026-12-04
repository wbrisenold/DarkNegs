# Unattended operation — Negs rules

When `.claude/unattended` exists, the agent works one package per cycle without
asking. The human reviews asynchronously through `logs/progress.md`, PRs and
GitHub issues.

Runtime note: this repo is Freebuff-only, and the Freebuff CLI has no headless
mode, so `make agent-start` refuses (exit 2) and points at the supervised
`make agent-cycle`. What upstream must ship to unlock the loop, with acceptance
tests, is in [`freebuff-loop-blockers.md`](agents/freebuff-loop-blockers.md).
`tools/freebuff-headless` is a verified one-shot transport, not a safe loop.

Use `gh --repo wbrisenold/DarkNegs` (or `GH_REPO=wbrisenold/DarkNegs`): bare `gh`
resolves to upstream in this checkout.

## The loop

One cycle = one work package, then exit. The launcher restarts immediately when
the queue has work, otherwise sleeps.

### (A) PR feedback first

If an open PR has `agent-please-fix`, an `@agent` comment, or `CHANGES_REQUESTED`:
address the oldest one on its branch, run `make ci`, push, stop. Never force-push.

### (B) Otherwise take one `ready-for-agent` issue

1. Priority: `priority:high` → `med` → `low` → unlabelled; lowest number wins.
2. Add `in-progress`, comment the branch name.
3. Branch `agent/<n>-<slug>` from `main`.
4. Write `plans/<n>-<slug>.md`: problem, approach, files (≤5), out of scope, risks.
   If it needs >5 files or >1 crate, relabel `needs-decision` and stop.
5. Implement the smallest change that satisfies the issue; tests for changed logic.
6. Run `make ci`, capturing `plans/ci-<n>.log` and its exit code.
7. Open a PR against `origin`. Post the local CI tail as a PR comment.
8. Self-merge only when the captured exit code is 0 and the PR is mergeable and
   it touches no control file listed below.
9. Append to `logs/progress.md` and `logs/daily/YYYY-MM-DD.md`.

### (C) Empty queue is improvement mode

Never idle waiting for issues. Audit and ship one real improvement per cycle:
UI consistency (see `docs/native-macos-ui.md`), mismatched SwiftUI controls,
preview and export performance, stale docs, outdated Rust idioms and
dependencies, tests that assert nothing. Implement it end-to-end, run
`make ci`, open a PR against `origin`, then exit. File an issue only for what
you cannot safely decide or finish.

## Limits specific to this repo

- **Never** self-merge changes to `agent.config`, `agents/*.sh`,
  `scripts/launch-agent.sh`, `scripts/docs-gate.sh`, `Makefile`, `CLAUDE.md`,
  `.github/workflows/**`. Label `human-only-merge`.
- **Never** push to `upstream`. Releases are human-only (`docs/agents/fork-release.md`).
- **Never** drive or screenshot the app; report what was compiled and what the
  human should look at.
- **Serialise builds.** One Cargo, SwiftPM, or packaging build at a time. Use the
  warm tree (`target/macos-app`), never a new build directory.
- **Never** commit `web/sample/` photos, LUTs, `target/`, `dist/`, `.build/`.
- `make ci` is the merge gate. GitHub Actions on this fork is informational.

## When to stop and label `needs-decision`

Scope changes, new external dependencies, public API or CLI flag changes,
anything touching a control file, conflicting PRs on the same module, or a CI
failure whose root cause repeats after two attempts.

## Progress entry

```
## YYYY-MM-DD — <plain summary>

**What it does:** ...
**How:** ...
**Why:** ...
**Status:** Merged / PR open / Blocked
**PR:** #N
```
