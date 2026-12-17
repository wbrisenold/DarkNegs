# 23 — Verify cross-device Trash and restore before unlinking

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 23

## What to build

Keep the source until the destination is complete and durably synchronized in both directions. Report which moves failed and retain enough information to recover.

## Acceptance criteria

- [ ] Simulate a cross-device move, short copy, destination reopen failure and synchronization failure on Trash and restore. Preserve the source on every failure. Remove it only after a complete verified copy and successful synchronization. Report partial failures.
- [ ] Use fault injection with disposable fixtures. Compare contents after a successful round trip and verify that failed moves keep a complete source.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
