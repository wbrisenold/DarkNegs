# 06 — Keep a Carousel project open when a pending save fails

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 06

## What to build

Use the background save behavior tracked in #135. Make every exit respect its result. Preserve the latest pending revision and allow the user to retry without losing work.

## Acceptance criteria

- [ ] Fail a timed save and an immediate flush during project close, workspace close, project switch and quit. Keep the current project and pending changes. Retry and reopen the latest revision. A late background save cannot replace a newer edit. Coordinate with #135.
- [ ] A failed project switch leaves the current project selected. A second failure remains visible and a later successful retry clears it.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
