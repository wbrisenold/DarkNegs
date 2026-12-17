# 07 — Restrict Trash Redo to files actually restored by Undo

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 07

## What to build

Record successful restores individually and recheck file identity before another move. Leave replacement photographs, companions and sidecars in place. Explain incomplete restores.

## Acceptance criteria

- [ ] Trash a photo with its sidecar, put a different file at the original path, then Undo and Redo. Preserve the replacement and report the collision in both Library and Develop. Repeat with a partially restored group and a file modified after restore.
- [ ] Use disposable files. When every restore fails, Redo cannot trash anything. When only some succeed, Redo cannot touch the failed paths.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
