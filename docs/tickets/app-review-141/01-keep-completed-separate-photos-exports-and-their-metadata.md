# 01 — Keep completed Separate photos exports and their metadata

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 01 · Critical

## What to build

Reserve unique temporary files beside the destination. Publish each file once its pixels and metadata are complete. Clean up only temporary files owned by the run. Preserve an earlier destination through cancellation or failure and make resume agree with what was delivered.

## Acceptance criteria

- [ ] Export three small photographs with different looks, two rated and one unrated. Read all three files, compare each with its own single export and inspect the ratings. Repeat with Replace, Skip and Add a Number. Cancel or fail rendering and metadata writing. The old destination survives a failed replacement. Resume skips only files actually delivered. Confirm a Lightroom handoff receives every readable 16-bit TIFF.
- [ ] Check destination contents and the recovery journal after a simulated interruption between encoding and publication.
- [ ] Place unrelated files at candidate Retouch and social export temporary names. Verify their bytes survive success, failure and cancellation.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
