# 08 — Respect the sidecar preference for every rating and flag action

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 08

## What to build

Route keyboard, menu, inspector and culling verdicts through the same persistence decision. Keep visible counts and the session's selections current with saving disabled.

## Acceptance criteria

- [ ] Begin with one existing sidecar and one absent sidecar. Mark from Develop, grid, Library, inspector, Review, context menu, Pick Best and Reject Blurry. Counts update in memory. No file is created, changed or removed. Repeat with saving enabled and verify immediate persistence.
- [ ] Check sidecar existence and bytes, including Undo and Redo. Reopen after re-enabling saving and confirm only persisted marks return.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
