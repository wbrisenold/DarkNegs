# 14 — Keep enlarged RAW previews within the decoded buffer

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 14

## What to build

Limit interactive downsampling to the actual decoded dimensions, even when the requested output exceeds the sensor dimensions. Preserve the requested full-resolution delivery size.

## Acceptance criteria

- [ ] With the optional preview limit off, request a 12,000-pixel long edge from a 6,000 by 4,000 RAW with reduced decoding. Drag a control and settle it. The helper stays alive, the downsampler never enlarges its actual input and full export retains the requested size.
- [ ] Cover reduced and full decode paths. Confirm the helper answers another request after the enlarged preview settles.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
