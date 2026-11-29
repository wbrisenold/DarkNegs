## Problem Statement

Negs can generate a people segmentation mask for the active photo, but users must move photo by photo to create it. RapidOne offers a folder-wide People Mask action. Portrait batches therefore require repetitive setup before a photographer can apply the existing per-photo adjustments.

## Solution

Add one Library action for the current folder's eligible photos that generates a non-destructive people mask for each photo using Negs' existing on-device segmentation path. Show progress and allow cancellation. Keep each photo's mask/edit state independent; do not copy one photo's mask to another.

## User Stories

1. As a portrait photographer, I want to generate people masks for the current folder in one action, so that I can prepare a shoot without opening every photo.
2. As a photographer, I want each mask generated from its own photo, so that pose and framing differences are respected.
3. As a photographer, I want existing masks and edits preserved, so that the batch action adds only the requested people mask.
4. As a photographer, I want visible progress and a cancel action, so that I can stop a long run and keep completed work.
5. As a photographer, I want photos without a detected person and individual failures reported, so that partial batches remain understandable and useful.
6. As an Intel Mac user, I want bounded low-concurrency inference that does not block the UI, so that a large folder does not overwhelm memory or responsiveness.
7. As a photographer, I want generated masks saved with the corresponding photo's non-destructive edit state, so that they remain available when I reopen it.
8. As a photographer, I want to undo or remove generated masks, so that an incorrect segmentation does not become permanent.

## Implementation Decisions

- Reuse the existing local `BackgroundMask.Selection.people` behavior and the current sidecar/edit-state format; do not add another person-segmentation model.
- Add batch orchestration at the Library/workflow level, using the current folder's eligible photos and a stable snapshot of that set at operation start.
- Process with bounded concurrency appropriate for the Intel Mac. Keep work cancellable and report completed, skipped/no-person and failed counts.
- Append one independent mask to each successful photo without replacing its other masks or adjustments. Avoid copying the active photo's mask geometry to neighboring photos.
- Persist per-photo results through the existing non-destructive edit path. Keep originals untouched and ensure rerunning the action does not create duplicate people masks.
- Keep the operation local to macOS/Vision and leave CLI, web and non-macOS behavior unchanged.

## Testing Decisions

- Use one Library workflow seam with a small folder of representative photos and the real people-segmentation path. Verify per-photo masks are persisted independently, existing edits are preserved, rerun avoids duplicates, cancellation preserves completed results, and failures are reported without losing successful work.
- Assert externally observable folder/edit state, progress and cancellation behavior rather than internal worker counts.
- Prior art is the existing Library workflow tests, `PhotoLibrary` batch/cull operations, and the single-photo background-mask flow.
- Validate visible progress and cancellation in the Intel app separately from unit/workflow coverage; report whether real-image segmentation was exercised.

## Out of Scope

- Assigning a stable identity to the same person across photos, individual face/part masks, or retouching settings.
- Applying exposure/contrast edits automatically or learning a photographer's style.
- Replacing the current Vision segmentation model or adding cloud inference.
- Scanning the entire library when the user asked for the current folder.

## Further Notes

RapidOne reference: https://github.com/crispin81/RapidOne. Negs already has per-photo people segmentation; this spec adds the folder workflow, not a new segmentation algorithm.
