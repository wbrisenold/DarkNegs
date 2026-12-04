# 0001 — Fork work stays on origin, upstream stays read-only

## Context

Negs is a public fork of `noahhaasis/negs`. Fork releases, culling work and the
Relight port are not upstream's direction, and an accidental push to upstream
`main` would publish unreviewed work to the original project.

## Decision

`origin` is `wbrisenold/DarkNegs`; all fork commits, branches and releases go
there. `upstream` remains `noahhaasis/negs` and is only fetched for comparison.
Release packaging requires a clean pushed commit on `main`.

## Consequences

- Unattended cycles open PRs against `origin` only.
- Upstream comparisons are read-only checkouts or fetched files, never pushes.
- Release publishing stays a human action.
