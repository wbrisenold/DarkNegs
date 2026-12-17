# 04 — Preserve saved adjustments when the catalog arrives late

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 04 · Critical

## What to build

Treat catalog defaults as initialization. Reconcile only changes made by the photographer with the restored state. Defer editing if a safe merge is impossible.

## Acceptance criteria

- [ ] Open an edited photograph directly and through a folder with the catalog cache empty or stale. Delay the catalog. With no input, preserve the sidecar byte-for-byte. With an early edit, retain that change and the saved film, paper, crop, masks and other adjustments. Reopen in a fresh profile and verify the result.
- [ ] Exercise direct launch and folder launch with the native helper delayed. Verify a second launch reads the intended adjustments.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
