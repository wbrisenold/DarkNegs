## Problem Statement

Negs stores an inpaint result on the selected mask layer. Running another removal against that same layer replaces its prior patch. RapidOne exposes each object removal as an individually numbered pin that can be undone without discarding other removals. Negs' selection, repair and edit history should preserve each completed repair as an independent non-destructive operation.

## Solution

Represent each object removal as its own numbered repair entry with its own mask, patch and status. Let users select, toggle, remove and undo entries independently. Reuse the existing local LaMa and optional remote provider paths and render/export composition; keep the original photo untouched.

## User Stories

1. As a photo editor, I want to remove more than one object from a photo, so that I can clean a scene in one editing session.
2. As a photo editor, I want each removal to appear as its own numbered pin, so that I can identify which repair I am reviewing.
3. As a photo editor, I want to undo, disable or delete one pin, so that the other repairs remain intact.
4. As a photo editor, I want each repair to retain its own selection mask and generated patch, so that later edits do not overwrite earlier work.
5. As a photo editor, I want unfinished or failed repairs to remain distinguishable from completed ones, so that I do not mistake a failed operation for a successful edit.
6. As a photo editor, I want repairs to remain non-destructive and participate in the existing preview, export and undo history, so that reopening or exporting preserves the same result.
7. As an Intel Mac user, I want only the selected repair to be processed and preview work to remain asynchronous, so that adding one pin does not rerun unrelated repairs unnecessarily.
8. As a photo editor, I want edit documents created before this change to render as before, so that the repair-history change is backward compatible.

## Implementation Decisions

- Treat one repair as one persistent edit record, with stable identity, display order, selection mask, generated patch, bounds, color-space metadata and enabled state.
- Keep repair selection/painting separate from repair execution. A new removal creates a new entry; it never overwrites a completed entry.
- Reuse existing LaMa and optional OpenAI inpainting providers. Keep provider selection, error reporting and user data handling consistent with current behavior.
- Compose repair entries deterministically in their displayed order in preview and export. Disabling or removing one entry recomposes the remaining entries only.
- Integrate each create/delete/toggle operation with existing undo/redo and sidecar persistence. Read old single-patch fields as a legacy repair entry and preserve old edit files.
- Keep UI controls in the existing repair/mask workflow. Provide a visible number, status and select/enable/remove action per repair without redesigning the editor.
- Keep processing bounded to the selected region where supported, avoid rerunning unrelated model inference, and preserve the Intel RAW preview/export contracts.

## Testing Decisions

- Use one externally observable repair workflow seam: create two independent repairs, then undo or delete one and verify the other remains visible in preview and export; re-enable/redo the first and verify its result returns.
- Cover legacy single-patch edit loading and deterministic ordering through public render behavior.
- Prior art includes `post.background_masks` rendering tests, inpaint patch sampling tests, `EditorModel` undo lifecycle tests, and selection workflow tests.
- Build and launch the Intel app for visible pin/status/interaction validation; source wiring alone is not acceptance evidence.

## Out of Scope

- New generative models, replacing LaMa, changing object-selection quality, or adding a general Photoshop-style layer system.
- Batch removal across multiple photos, cloud synchronization of image pixels, or destructive edits to original files.
- Broad redesign of all masks or unrelated portrait-retouch groups.

## Further Notes

RapidOne reference: https://github.com/crispin81/RapidOne. The feature inspiration is its individually numbered removal pins; this implementation remains native to Negs and does not copy RapidOne code (AGPL-3.0).
