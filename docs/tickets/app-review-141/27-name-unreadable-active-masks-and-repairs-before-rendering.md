# 27 — Name unreadable active masks and repairs before rendering

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 27

## What to build

Validate active masks and repairs before a render can be reused or saved. Identify the affected layer and leave the saved photo unchanged until correction.

## Acceptance criteria

- [ ] Test a corrupt active mask and a corrupt active repair PNG on a fresh render and a reused render. Name the layer before rendering or saving. A dormant layer without an adjustment may remain inactive. Preflight, Preview and final output agree.
- [ ] Cover both new and cached renders. A missing or corrupt active repair cannot produce a success message or an incomplete output.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
