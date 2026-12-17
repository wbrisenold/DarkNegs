# 28 — Keep Save Preview usable after saving an edit version

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 28

## What to build

Preserve the live photograph's retained render while version previews finish. Prevent late responses from selecting another version's pixels.

## Acceptance criteria

- [ ] Save a version after a settled render, let its Preview finish and immediately Save Preview. Repeat with two versions and a late response. The current photograph and render identity remain valid. No stale frame is saved.
- [ ] Verify the output against the current editor after changing a version independently. A stale result cannot change the photograph being saved.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
