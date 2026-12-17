# 02 — Protect every source from Replace collisions

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 02 · Critical

## What to build

Compare every proposed output against the complete Export set before writing and again on resume and publication. Treat equivalent paths as the same file.

## Acceptance criteria

- [ ] Export A.jpg and B.jpg into their own folder using JPEG, custom name B and Replace. Refuse the collision before any write. Repeat with reversed order, a symlink, a hard link and a resumed run. Both originals and sidecars remain byte-identical.
- [ ] Record hashes of all inputs, sidecars and previous outputs. A refused run leaves the destination directory unchanged.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
