# 25 — Preserve each Slide's selected variant across Carousel saves

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 25

## What to build

Retain the variant when creating and reopening Slides and when resolving their source for Preview and export. Use exact variant lookup and keep legacy projects readable.

## Acceptance criteria

- [ ] Add a primary and two differently edited duplicates to a Carousel. Save, reopen, preview and export. Each Slide uses its selected look in order. A missing variant is named. A legacy Slide without a variant still resolves to the primary.
- [ ] Compare distinct looks from a single source without collapsing Slides that share a path. Removing one variant cannot silently substitute the primary.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

[11 — Identify unreadable edits and missing variants before export](11-identify-unreadable-edits-and-missing-variants-before-export.md)
