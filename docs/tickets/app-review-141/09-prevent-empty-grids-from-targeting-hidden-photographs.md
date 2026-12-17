# 09 — Prevent empty grids from targeting hidden photographs

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 09

## What to build

Give an empty filtered grid no implicit targets. Keep the open photograph available in Develop without using it as a fallback for a hidden selection.

## Acceptance criteria

- [ ] Unflag the last Pick in a filtered grid. Try rating, flagging, Delete, Shift+Delete, Reset Edits and Export. No hidden photograph becomes a target. Clearing the filter restores a valid selection.
- [ ] Verify both keyboard and menu actions leave original bytes, sidecars and Trash unchanged while the grid is empty.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
