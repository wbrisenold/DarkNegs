# 22 — Make Wedding Pass looks undoable and advance only on success

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 22

## What to build

Apply a kept look to its chosen photographs as one Library action. Show any failure and keep the pass on the affected frame until it can continue safely.

## Acceptance criteria

- [ ] Make a rating, apply a Wedding Pass look to a selection and undo once. Only the look reverts. Undo the rating separately and redo both in order. A failed paste reports the affected photo and cannot advance the pass as a success.
- [ ] Check the undo label and affected selection. A failed or empty operation cannot add a misleading successful look step.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
