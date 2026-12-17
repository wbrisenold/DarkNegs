# 18 — Keep a valid filtered selection after Trash

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 18

## What to build

Choose the surviving neighbour from the removed grid item's position. Carry the selection through Delete, Undo and partial failure independently of the photograph open in Develop.

## Acceptance criteria

- [ ] With A open, select rejected B in the grid and trash it while rejected C remains. Select C from B's position, or the preceding visible item at the end. Leave no selection when empty. Undo restores the files and selection. A failed move preserves the surviving selection.
- [ ] Cover a middle frame, the last visible frame and the only match. A removed item cannot remain the target of the next command.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
