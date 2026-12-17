# 15 — Allow Develop to start without optional export tools

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 15

## What to build

Load the catalog and editor when the native helper and data are present. Resolve optional exporters only when their capability is required and name the unavailable tool clearly.

## Acceptance criteria

- [ ] In an isolated installation with app, helper and required data, omit each exporter in turn. Catalog loading and Develop remain available. An unavailable export choice identifies the missing tool. Check the packaged configuration with both exporters as well.
- [ ] Use an isolated installation with no fallback to checkout binaries. Verify Fast and Reference availability independently.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
