# 13 — Keep erase repairs on target after flipping and rotation

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 13

## What to build

Rebuild erase patches from an unrotated, unflipped and uncropped source. Apply the selected orientation and Photo crop once when finishing the photograph.

## Acceptance criteria

- [ ] Erase a distinct off-centre object, flip and rotate by each quarter turn, then export with and without a crop. Only the intended area changes. Verify the temporary base has no orientation applied twice.
- [ ] Compare the repaired region and a distant control region on an asymmetric fixture. Preserve the original source and saved strokes.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
