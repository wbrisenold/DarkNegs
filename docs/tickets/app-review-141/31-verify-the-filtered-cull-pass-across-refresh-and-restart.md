# 31 — Verify the filtered cull pass across refresh and restart

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 31

## What to build

Exercise the real grid and saved preferences through an entire cull pass. Restore the same filter and order in a fresh application model.

## Acceptance criteria

- [ ] Mark 40 of 60 frames before filtering. Verify exactly those 40 in grid order. Unmark 10 and verify the remaining 30 without a rescan. Refresh, reopen the saved preferences in a fresh model and verify the filter, order and arrow traversal. Owner checks the visible highlight, menu counts and return from Develop.
- [ ] Use an isolated profile and real persistence. Record the owner's 100-frame keyboard cull separately from the headless result.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
