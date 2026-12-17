# 12 — Apply masks before the Photo crop on every save path

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 12

## What to build

Keep mask coordinates tied to the source when saving the retained Preview or running a fresh export. Use the same single Photo crop and adjustment order as Develop.

## Acceptance criteria

- [ ] Put a strong mask on the left half and crop to the right half. Compare Develop, Save Preview, eligible Fast export and fresh export. No correction moves into the retained half. Repeat with a partial overlap and a straightened crop.
- [ ] Compare affected and unaffected regions on a deterministic fixture at matched dimensions. Cover the retained frame and a fresh render separately.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
