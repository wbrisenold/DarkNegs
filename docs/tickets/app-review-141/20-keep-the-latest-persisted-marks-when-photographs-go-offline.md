# 20 — Keep the latest persisted marks when photographs go offline

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 20, 32, 33

## What to build

Keep the existing per-catalog record current after changes from either Library or Develop, including Undo and Redo. Preserve the distinction between session-only and saved marks. Review the shared mark representation and clarify the synchronization comments while touching these paths.

## Acceptance criteria

- [ ] Set a rating and flag through a filtered grid, change one via Undo or Redo, then disconnect the test drive and rescan. Missing shows the latest persisted values after restart. A second catalog cannot inherit them.
- [ ] When touching the mark synchronization paths, remove repeated narration. Keep the reason for synchronization and the sidecars-off guarantee clear. Preserve full warnings about destructive actions. Avoid unrelated comment churn.
- [ ] Compare the rating and flag pair used across synchronization calls with the existing KnownMark value. Reuse it when the semantics agree. Otherwise document the meaningful difference. Preserve the sidecar shape and verify both update directions with the same behavioral cases.
- [ ] A failed or disabled write cannot replace the last persisted offline value. Check both directions of synchronization without creating a second mark store.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
