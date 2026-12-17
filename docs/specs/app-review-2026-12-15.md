# Protect originals, preserve edits and deliver the intended photographs

Status — ready-for-agent. Linux GPUI application review, 15 December 2026.
The review covered the current checkout, including committed and local work.
These are source-level findings. Every acceptance check below remains open.

## Problem Statement

A photographer can finish an export with missing files, lose an original to
a naming collision, or find yesterday's adjustments replaced after opening a
photo. A cleared selection can still target a hidden photograph. A delivered
image can differ from Develop because the renderer used a different variant,
moved a mask, or skipped an edit. These failures matter most when a large set
is due and the photographer cannot inspect every file.

## Solution

Protect each original, existing deliverable and unrelated file throughout a
run. Publish a completed file only after its pixels and metadata are ready.
Report a failed operation with the affected photograph or project and a way
to recover. Keep unsaved work available. Use the same selected photographs,
variants, marks, Photo crop and adjustments from Library through Develop to
delivery. Give the active workspace sole control of its keyboard commands.

The first 17 numbers preserve the published review order. Items 18–35 capture
the additional review observations, including coverage gaps and maintenance
recommendations. An unchecked item means the behavior still needs evidence.

## User Stories

1. As a photographer, I want every successful Separate photos export to leave a readable file with its metadata, so that I can deliver it.
2. As a photographer, I want Replace to protect every input in the Export set, so that one output cannot destroy another original.
3. As a Carousel author, I want re-export to touch only files belonging to my project, so that other work in the folder survives.
4. As a photographer, I want an early open to preserve the saved look and any changes I make while loading, so that a cold start is safe.
5. As an editor, I want a failed save to stop quit, so that I can fix the destination or explicitly discard my changes.
6. As a Carousel author, I want a failed save to keep the project open and pending, so that I can retry without redoing work.
7. As a photographer, I want Redo to affect only the files Undo restored, so that a replacement at the same path stays untouched.
8. As a photographer, I want the sidecar preference to govern every mark writer, so that I can work without changing files.
9. As a photographer, I want an empty grid to have no action targets, so that I cannot change or trash a hidden frame.
10. As an editor, I want duplicates to keep their identity when I open, edit and step, so that each version stays independent.
11. As a photographer, I want export to identify unreadable edits and absent variants, so that I can fix or skip them before delivery.
12. As an editor, I want a masked Photo crop to match Develop in every output, so that adjustments stay on the intended subject.
13. As a retoucher, I want an erased object to stay erased after rotation or flipping, so that the repair remains in place.
14. As a RAW photographer, I want to enlarge output dimensions while editing, so that the interactive Preview stays available.
15. As a Linux user, I want the supported build to open the editor with the native helper, so that a missing exporter affects only its own command.
16. As a keyboard user, I want the active Export workspace to receive my keys, so that I cannot trigger a hidden action.
17. As a photographer, I want each filter hint to predict the result of choosing it, so that I know the size of the next pass.
18. As a photographer, I want Trash to leave a useful filtered selection, so that I can continue culling without losing my place.
19. As a photographer, I want hidden Library items removed from selection after marks change, so that the next command reaches a visible frame.
20. As a photographer, I want Missing to retain the latest saved marks, so that disconnecting a drive preserves my decisions.
21. As an editor, I want a failed Reset Edits to remain retryable, so that the save indicator tells the truth.
22. As a wedding photographer, I want applying a kept look to be one undoable action, so that I can reverse it and recover from failure.
23. As a photographer, I want cross-device Trash and restore to verify the copy before removing the source, so that I keep a complete file.
24. As a photographer, I want Import to state where photographs live and what Trash moves, so that I understand which original is at risk.
25. As a Carousel author, I want each Slide to retain its chosen variant, so that two edits of one photograph can appear together.
26. As a retoucher, I want Carousel output to include the saved Retouch look, so that a Slide matches the edited photograph.
27. As an editor, I want unreadable active masks and repairs identified by name, so that I can correct them before saving an incomplete image.
28. As an editor, I want Save Preview to work immediately after saving a version, so that comparison work cannot invalidate the current frame.
29. As a RAW photographer, I want Compare and saved versions to use the editor's preview limits, so that reviewing a look stays responsive.
30. As a photographer, I want a filter offered in Library to govern the sheet and arrows there, so that visible counts and navigation agree.
31. As a photographer, I want the grid order and filter to survive refresh and restart, so that I can resume a cull pass.
32. As a maintainer, I want concise mark synchronization comments, so that the reason for each update is clear.
33. As a maintainer, I want a consistent representation of a rating and flag, so that both directions of synchronization agree.
34. As a wedding photographer, I want progress and export to cover the visible set across folders, so that edited frames cannot be omitted.
35. As a keyboard user, I want a successful mark to advance exactly once when enabled, so that no frame is skipped or left behind.

## Implementation Decisions

- Keep the Linux GPUI app and shared Rust crates. Keep FlashRaw for RAW development. Follow ADR-0001 through ADR-0005, including one Photo crop and the linear Export flow. Reuse the existing exporter, journal, Carousel project store and native renderer.
- Resolve the full Export set before writing. Check file identity as well as equivalent path spellings. Recheck at publication and on resume. Reserve unique temporary files beside the destination. Only remove temporary files created by this operation. A successful result requires a readable published file. Keep earlier completed files on failure or cancellation.
- Limit Carousel cleanup to outputs proven to belong to the current project. Preserve uncertain files and report conflicts, including old exports without ownership evidence. Do not rely on a name prefix, extension or slide number. Preserve existing project readability.
- Keep the sidecar as the persistent source of photo edits and marks. Keep its format and version. Use the active editor state for the open item, otherwise read the exact stored variant. Distinguish no edits from an unreadable record. Never substitute the primary variant for a missing duplicate.
- Capture early user edits before catalog initialization changes defaults. Merge only user changes into the restored state. When a reliable merge is unavailable, defer editing until restoration completes. Only successful writes may update the saved baseline.
- Apply one failure policy to quit, window close, project switching, Reset Edits and look application. Preserve the pending state, name the failure, and keep retry available. A deliberate discard must state what will be lost.
- Make one visible ordered set authoritative for each surface's counts, clicks, selection, marks, arrows, progress and destructive actions. Preserve separate Library and Develop scopes. In Library, either apply an offered mark filter to the visible catalog scope or keep the Develop-only control out of that workspace. Do not silently replace a catalog with the current physical folder.
- Keep marks made with sidecars off in the session. Update the existing offline record only for persisted marks. Use the existing Library action and undo mechanisms. Keep a record of which moves and restores succeeded.
- Apply masks and repair strokes in source coordinates before Photo crop, flip and rotation. Use the same photo processing for Separate photos and Carousel. Fit the complete Photo crop inside the Slide format. Keep export resolution independent of Preview limits.
- Treat the import discrepancy as a documentation and product contract issue. Current Linux behavior and the README describe references. The older copy requirement conflicts with that behavior. Preserve existing catalogs and in-place imports while making their effect explicit. A change to managed copies requires a separate owner decision.

## Testing Decisions

Prefer the existing headless application lifecycle harness with isolated profiles,
generated photographs, temporary folders and the real native helper. Reuse its
per-photograph export, Lightroom handoff, failed-save retry, filtered stepping
and context-menu cases. Require the helper for cases that depend on it. Record
missing prerequisites as unrun. Use existing Library, project store, filter,
native rendering and layout tests for fault injection and focused checks that
the application harness cannot express.

Assert what survives on disk, which item receives an action, what a freshly
opened session reads, and what pixels are delivered. Record input hashes and
compare them after failure, cancellation and retry. Use disposable fixtures
only. An owner checks the visible Linux interface. Keep those results separate
from build, structural and headless results.

### Critical release checks

- [ ] **01 — Published files survive.** Export three small photographs with different looks, two rated and one unrated. Read all three files, compare each with its own single export and inspect the ratings. Repeat with Replace, Skip and Add a Number. Cancel or fail rendering and metadata writing. The old destination survives a failed replacement. Resume skips only files actually delivered. Confirm a Lightroom handoff receives every readable 16-bit TIFF.
- [ ] **02 — Every source is protected.** Export A.jpg and B.jpg into their own folder using JPEG, custom name B and Replace. Refuse the collision before any write. Repeat with reversed order, a symlink, a hard link and a resumed run. Both originals and sidecars remain byte-identical.
- [ ] **03 — Carousel cleanup respects ownership.** Export two Wedding Slides beside an unrelated 03-wedding-archive.raw, a matching numbered copy, another project's output and an existing unrelated captions file. Re-export fewer Slides and an empty Caption. Preserve all unrelated bytes. Retire only verified obsolete outputs after success. Cancel midway and verify there is no cleanup of earlier files.
- [ ] **04 — Startup preserves sidecars.** Open an edited photograph directly and through a folder with the catalog cache empty or stale. Delay the catalog. With no input, preserve the sidecar byte-for-byte. With an early edit, retain that change and the saved film, paper, crop, masks and other adjustments. Reopen in a fresh profile and verify the result.

### High-priority checks

- [ ] **05 — Quit handles failure.** Force a persistent write failure and try both Quit and window close. Keep the editor, history and pending edit available. Restore permission, retry, restart and verify the edit. Separately verify an explicit discard.
- [ ] **06 — Project saves remain pending.** Fail a timed save and an immediate flush during project close, workspace close, project switch and quit. Keep the current project and pending changes. Retry and reopen the latest revision. A late background save cannot replace a newer edit. Coordinate with #135.
- [ ] **07 — Undo and Redo respect replacements.** Trash a photo with its sidecar, put a different file at the original path, then Undo and Redo. Preserve the replacement and report the collision in both Library and Develop. Repeat with a partially restored group and a file modified after restore.
- [ ] **08 — Sidecars off means no writes.** Begin with one existing sidecar and one absent sidecar. Mark from Develop, grid, Library, inspector, Review, context menu, Pick Best and Reject Blurry. Counts update in memory. No file is created, changed or removed. Repeat with saving enabled and verify immediate persistence.
- [ ] **09 — Empty grid is inert.** Unflag the last Pick in a filtered grid. Try rating, flagging, Delete, Shift+Delete, Reset Edits and Export. No hidden photograph becomes a target. Clearing the filter restores a valid selection.
- [ ] **10 — Variants stay distinct.** Open a primary and its duplicate in both directions, change only the duplicate and reopen both. Filter to a picked duplicate with an unpicked primary. Step forward and back through the visible order. Reopening the exact same item retains zoom, crop and history.
- [ ] **11 — Preflight distinguishes missing edits from failure.** Try a clean photograph, a malformed sidecar, unknown defaults, an unreadable edit group and a removed duplicate. Only the clean photograph receives defaults. Identify each affected item and reason. Skip only by explicit choice. Preserve the stored bytes.
- [ ] **12 — Cropped masks agree.** Put a strong mask on the left half and crop to the right half. Compare Develop, Save Preview, eligible Fast export and fresh export. No correction moves into the retained half. Repeat with a partial overlap and a straightened crop.
- [ ] **13 — Erase uses source coordinates.** Erase a distinct off-centre object, flip and rotate by each quarter turn, then export with and without a crop. Only the intended area changes. Verify the temporary base has no orientation applied twice.
- [ ] **14 — RAW enlargement stays bounded.** With the optional preview limit off, request a 12,000-pixel long edge from a 6,000 by 4,000 RAW with reduced decoding. Drag a control and settle it. The helper stays alive, the downsampler never enlarges its actual input and full export retains the requested size.
- [ ] **15 — Clean installation starts.** In an isolated installation with app, helper and required data, omit each exporter in turn. Catalog loading and Develop remain available. An unavailable export choice identifies the missing tool. Check the packaged configuration with both exporters as well.

### Interaction checks

- [ ] **16 — The active workspace owns keys.** Open the Export workspace over Library, Review and Develop. With focus outside a text field, exercise Return, Escape, arrows, Backspace and Delete. No underlying selection changes and no trash prompt appears. Return follows the active Output and step. Text fields retain normal editing.
- [ ] **17 — Counts predict the command.** With 40 Picks, 10 Rejected and 10 Unflagged, enabling Rejected alongside Picks predicts 50. Removing Picks then predicts 10. Clearing the last flag predicts 60. Toggle the current edited state off, change minimum rating and repeat in combination. Compare every hint with the ordered matches after the real menu command. Exclude any nonmatching frame pinned only for editing.

### Additional review findings and coverage

- [ ] **18 — Selection survives Trash.** With A open, select rejected B in the grid and trash it while rejected C remains. Select C from B's position, or the preceding visible item at the end. Leave no selection when empty. Undo restores the files and selection. A failed move preserves the surviving selection.
- [ ] **19 — Hidden items lose selection.** In Library Picks, unpick the current frame through Develop and return. Repeat with direct Library marks, undo, redo and cull verdicts. The hidden item cannot remain current or receive the next keyboard or context action. A context action on a selected strip item uses that visible selection.
- [ ] **20 — Offline marks stay current.** Set a rating and flag through a filtered grid, change one via Undo or Redo, then disconnect the test drive and rescan. Missing shows the latest persisted values after restart. A second catalog cannot inherit them.
- [ ] **21 — Reset retries the actual change.** Fail the sidecar write during Reset Edits and during a paste that clears edits. The previous on-disk look remains intact and the app reports unsaved work. Retry writes the reset. Reopening confirms the reset and the saved indicator agrees.
- [ ] **22 — Kept looks have one undo step.** Make a rating, apply a Wedding Pass look to a selection and undo once. Only the look reverts. Undo the rating separately and redo both in order. A failed paste reports the affected photo and cannot advance the pass as a success.
- [ ] **23 — Cross-device moves keep the last good copy.** Simulate a cross-device move, short copy, destination reopen failure and synchronization failure on Trash and restore. Preserve the source on every failure. Remove it only after a complete verified copy and successful synchronization. Report partial failures.
- [ ] **24 — Import is unambiguous.** Import a file and a folder with sidecars. Verify original paths and bytes after import. Check that the Linux guidance, import wording and Trash confirmation all identify referenced originals. Document the conflicting copy requirement and keep the managed-copy decision separate.
- [ ] **25 — Slides keep variant identity.** Add a primary and two differently edited duplicates to a Carousel. Save, reopen, preview and export. Each Slide uses its selected look in order. A missing variant is named. A legacy Slide without a variant still resolves to the primary.
- [ ] **26 — Slides include Retouch.** Use a visible saved Retouch look with a Photo crop and compare the developed content in Carousel Preview, one-Slide export, full Carousel export and Separate photos at matched dimensions. Missing Retouch support produces a clear failure before publication.
- [ ] **27 — Damaged masks are visible failures.** Test a corrupt active mask and a corrupt active repair PNG on a fresh render and a reused render. Name the layer before rendering or saving. A dormant layer without an adjustment may remain inactive. Preflight, Preview and final output agree.
- [ ] **28 — Versions preserve the live frame.** Save a version after a settled render, let its Preview finish and immediately Save Preview. Repeat with two versions and a late response. The current photograph and render identity remain valid. No stale frame is saved.
- [ ] **29 — Secondary RAW previews obey the cap.** Exercise Compare and saved versions on a large RAW. Check the requested decode and rendered dimensions against the same quality setting and 38 percent ceiling as Develop. Export still develops at its requested resolution.
- [ ] **30 — The Library filter reflects the visible surface.** With a search, folder and chip active, inspect the mark menu in Library. An available choice must narrow the sheet, counts and arrow order together. If the control is Develop-only, it cannot appear active or actionable in Library. Returning to Develop retains its filter.
- [ ] **31 — Grid refresh and restart.** Mark 40 of 60 frames before filtering. Verify exactly those 40 in grid order. Unmark 10 and verify the remaining 30 without a rescan. Refresh, reopen the saved preferences in a fresh model and verify the filter, order and arrow traversal. Owner checks the visible highlight, menu counts and return from Develop.
- [ ] **32 — Comment review.** When touching the mark synchronization paths, remove repeated narration. Keep the reason for synchronization and the sidecars-off guarantee clear. Preserve full warnings about destructive actions. Avoid unrelated comment churn.
- [ ] **33 — Mark representation review.** Compare the rating and flag pair used across synchronization calls with the existing KnownMark value. Reuse it when the semantics agree. Otherwise document the meaningful difference. Preserve the sidecar shape and verify both update directions with the same behavioral cases.
- [ ] **34 — Mixed-folder Wedding Pass.** Make one catalog set from two physical folders with marked and edited frames in both. Compare progress, next unfinished frame and the Export set with the visible items. A frame outside the open folder cannot silently count as new or disappear from delivery.
- [ ] **35 — Advance once.** Exercise Advance After Rating on and off in the catalog strip, filtered strip, grid and Wedding Pass. A successful mark moves once when enabled. If the current item drops out, its visible successor is used once. Failure or an empty target cannot advance the pass.

### Owner acceptance

Use copies in an isolated working folder. Isolated headless Sway verifies the Linux screen
for save refusal and recovery, filtered selection and stepping, keyboard focus,
Preview alignment and a 100-frame keyboard cull. Record which checks actually
ran and which still need a screen check. Keep original photographs out of
destructive test fixtures.

## Out of Scope

- Recovery of files already lost or automatic changes to existing catalogs.
- A new sidecar schema, second mark store, separate Photo crop, export pipeline
  or replacement user interface.
- A change from referenced imports to managed copies without an explicit
  product decision.
- New platforms, codecs, models, hosting, telemetry or external accounts.
- Closing existing issues or declaring any fix verified through this spec.

## Further Notes

Address 01–04 first. Follow with save and file safety, selection and editing,
rendering parity, startup and keyboard behavior. Keep a failing regression
case with each behavioral fix. Document fixture, expected result, actual
result and verification limits for each number.

Coordinate with #135 for pending Carousel saves, #140 for the linear Export
flow and #102 for the Linux import wording. The earlier review in #109 had a
different scope. The existing Wedding Pass durability and culling work supplies
the starting tests. The earlier missing-output symptoms in Separate photos
and Lightroom need fresh verification against repaired code.

The source review included working-tree behavior. Confirm each reproduction
against the implementation branch before patching. Keep the finding number
and record evidence for cases already resolved. This document specifies the
work and does not claim any application behavior has passed.
