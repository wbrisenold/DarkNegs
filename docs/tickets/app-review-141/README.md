# Application review tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Draft for [GitHub #141](https://github.com/wbrisenold/DarkNegs/issues/141) · [Local specification](../../specs/app-review-2026-12-15.md)

These 33 proposals cover all 35 review items. Numbers refer to the specification. Ticket 20 includes the comment and mark representation checks in 32 and 33. The publication decision is pending.

Start with the four critical issues. The order below expresses priority only where indicated. A dependency means that the ticket needs an earlier result to meet its acceptance criteria.

| Review items | Proposed ticket | Blocked by |
|---|---|---|
| 01 | [Keep completed Separate photos exports and their metadata](01-keep-completed-separate-photos-exports-and-their-metadata.md) | None |
| 02 | [Protect every source from Replace collisions](02-protect-every-source-from-replace-collisions.md) | None |
| 03 | [Protect unrelated files during Carousel re-export](03-protect-unrelated-files-during-carousel-re-export.md) | None |
| 04 | [Preserve saved adjustments when the catalog arrives late](04-preserve-saved-adjustments-when-the-catalog-arrives-late.md) | None |
| 05 | [Keep the editor open when saving during quit fails](05-keep-the-editor-open-when-saving-during-quit-fails.md) | None |
| 06 | [Keep a Carousel project open when a pending save fails](06-keep-a-carousel-project-open-when-a-pending-save-fails.md) | None |
| 07 | [Restrict Trash Redo to files actually restored by Undo](07-restrict-trash-redo-to-files-actually-restored-by-undo.md) | None |
| 08 | [Respect the sidecar preference for every rating and flag action](08-respect-the-sidecar-preference-for-every-rating-and-flag-action.md) | None |
| 09 | [Prevent empty grids from targeting hidden photographs](09-prevent-empty-grids-from-targeting-hidden-photographs.md) | None |
| 10 | [Open and step through the selected duplicate](10-open-and-step-through-the-selected-duplicate.md) | None |
| 11 | [Identify unreadable edits and missing variants before export](11-identify-unreadable-edits-and-missing-variants-before-export.md) | None |
| 12 | [Apply masks before the Photo crop on every save path](12-apply-masks-before-the-photo-crop-on-every-save-path.md) | None |
| 13 | [Keep erase repairs on target after flipping and rotation](13-keep-erase-repairs-on-target-after-flipping-and-rotation.md) | None |
| 14 | [Keep enlarged RAW previews within the decoded buffer](14-keep-enlarged-raw-previews-within-the-decoded-buffer.md) | None |
| 15 | [Allow Develop to start without optional export tools](15-allow-develop-to-start-without-optional-export-tools.md) | None |
| 16 | [Route keys to the visible Export workspace](16-route-keys-to-the-visible-export-workspace.md) | None |
| 17 | [Show the resulting count for each filter command](17-show-the-resulting-count-for-each-filter-command.md) | None |
| 18 | [Keep a valid filtered selection after Trash](18-keep-a-valid-filtered-selection-after-trash.md) | None |
| 19 | [Remove hidden photographs from the active Library selection](19-remove-hidden-photographs-from-the-active-library-selection.md) | None |
| 20, 32, 33 | [Keep the latest persisted marks when photographs go offline](20-keep-the-latest-persisted-marks-when-photographs-go-offline.md) | None |
| 21 | [Retry Reset Edits after a sidecar write failure](21-retry-reset-edits-after-a-sidecar-write-failure.md) | None |
| 22 | [Make Wedding Pass looks undoable and advance only on success](22-make-wedding-pass-looks-undoable-and-advance-only-on-success.md) | None |
| 23 | [Verify cross-device Trash and restore before unlinking](23-verify-cross-device-trash-and-restore-before-unlinking.md) | None |
| 24 | [Explain referenced originals at Import and Trash](24-explain-referenced-originals-at-import-and-trash.md) | None |
| 25 | [Preserve each Slide's selected variant across Carousel saves](25-preserve-each-slide-s-selected-variant-across-carousel-saves.md) | [11 — Identify unreadable edits and missing variants before export](11-identify-unreadable-edits-and-missing-variants-before-export.md) |
| 26 | [Include saved Retouch adjustments in Carousel output](26-include-saved-retouch-adjustments-in-carousel-output.md) | None |
| 27 | [Name unreadable active masks and repairs before rendering](27-name-unreadable-active-masks-and-repairs-before-rendering.md) | None |
| 28 | [Keep Save Preview usable after saving an edit version](28-keep-save-preview-usable-after-saving-an-edit-version.md) | None |
| 29 | [Apply Develop's RAW preview limits to Compare and versions](29-apply-develop-s-raw-preview-limits-to-compare-and-versions.md) | None |
| 30 | [Keep Library filter controls consistent with the visible sheet](30-keep-library-filter-controls-consistent-with-the-visible-sheet.md) | None |
| 31 | [Verify the filtered cull pass across refresh and restart](31-verify-the-filtered-cull-pass-across-refresh-and-restart.md) | None |
| 34 | [Include every visible folder in Wedding Pass delivery](34-include-every-visible-folder-in-wedding-pass-delivery.md) | [01 — Keep completed Separate photos exports and their metadata](01-keep-completed-separate-photos-exports-and-their-metadata.md) |
| 35 | [Advance once after a successful mark](35-advance-once-after-a-successful-mark.md) | None |
