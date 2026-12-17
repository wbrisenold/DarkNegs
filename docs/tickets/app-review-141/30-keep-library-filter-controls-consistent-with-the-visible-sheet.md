# 30 — Keep Library filter controls consistent with the visible sheet

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 30

## What to build

An offered mark filter must operate on the visible Library scope alongside search, chips and folder selection. Keep any Develop-only command unavailable in Library until it actually governs that surface.

## Acceptance criteria

- [ ] With a search, folder and chip active, inspect the mark menu in Library. An available choice must narrow the sheet, counts and arrow order together. If the control is Develop-only, it cannot appear active or actionable in Library. Returning to Develop retains its filter.
- [ ] Verify clicks, keyboard stepping and counts agree on the same items. Existing Library filters and the stored Develop filter survive workspace changes.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
