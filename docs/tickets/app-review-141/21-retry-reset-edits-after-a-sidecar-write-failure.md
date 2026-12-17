# 21 — Retry Reset Edits after a sidecar write failure

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 21

## What to build

Keep a reset pending until its write succeeds. A save retry must carry out the original reset and must retain the prior saved baseline during failure.

## Acceptance criteria

- [ ] Fail the sidecar write during Reset Edits and during a paste that clears edits. The previous on-disk look remains intact and the app reports unsaved work. Retry writes the reset. Reopening confirms the reset and the saved indicator agrees.
- [ ] Try a second failed retry before restoring access. The save state stays unsaved until the cleared edits actually reach disk.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
