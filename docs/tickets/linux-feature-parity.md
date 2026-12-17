# Ticket: port every macOS feature and UI surface to the Linux build

> **Superseded in part.** This ticket predates ADR-0001 (Linux only) and the social export design (`docs/social-export-design.md`). The non-social slices stand. macOS and Windows are removed, not kept as references. The social planner slice is replaced by the [social export spec](../specs/social-export.md) and its [tickets](social-export/README.md).

## Parent

Spec: [`docs/specs/linux-macos-feature-parity.md`](../specs/linux-macos-feature-parity.md)

## What to build

The Linux build of Negs does the work the macOS app does, in the same custom
darkroom UI: a Library workspace with folder tree, facets, search, filter chips,
mosaic/grid, inspector and selection bar; culling with grouping and verdicts; a
Masks tab with painting, per-mask corrections, depth masks and repair; saved
edit versions with wipe and three-up compare; crop composition guides and
border-aware ratios; global reset defaults; auto straighten; the RAW
white-balance neutral picker and wheel; an export preview; and the Carousel
workspace with named slide formats, one photo crop, text and image layers,
TikTok safe areas, and export in slide order.

The work is one shared GPUI UI plus the shared Rust core. The film engine,
stock defaults and the export byte contract do not change: exports stay
byte-identical, and the same sidecars open on both platforms.

Delivered as tracer-bullet slices, each verifiable on a running Linux window:

1. **Workspace shell and switcher.** Library and Develop as one model-owned
   workspace, with the switcher, key binding, session restore and the Library
   placeholder surface in the editor's visual language.
2. **Library browse.** One root folder persisted, recursive scan, folder tree
   with counts, facet rows, search, filter chips, mosaic and grid, tile size,
   multi-selection, inspector rail, selection bar, import with sidecars, new
   folder, missing-file memory, Review page, Statistics page, freedesktop trash
   for deletion.
   Blocked by 1.
3. **Culling.** In-place analysis with progress and cancel, blur/exposure/
   closed-eye/subject evidence, duplicate and scene grouping with adjustable
   thresholds, Pick Best, keep/delete/unmark into sidecars, verdict chips,
   path+size+mtime cache, regrouping without decoding.
   Blocked by 2.
4. **Versions, guides and reset defaults.** Two saved versions with wipe and
   three-up, resume and export the active version, persistence across
   relaunch; crop composition guides that never export; ratios that account
   for the border; global reset group policy and a saved baseline.
   Blocked by 1.
5. **Masks with painting.** Mask stack in the shared core, paint/erase/refine,
   overlay, per-mask exposure/temperature/tint/saturation, several layers with
   visibility, sidecar round trip, and a selection source abstraction whose
   Linux implementation may report "not installed" until the runtime decision
   is made.
   Blocked by 1.
6. **Depth and repair.** Near/middle/far depth masks with preview and range,
   and masked repair, both behind the model state machine: absent with a
   reason, downloading with progress and cancel, ready, failed with retry.
   Blocked by 5.
7. **Editor corrections and previews.** Auto straighten with a documented
   deviation where Vision's horizon detector has no Linux equivalent; the RAW
   white-balance neutral picker, camera presets and temperature/tint wheel; the
   export preview pane showing the finished frame.
   Blocked by 1.
8. **Social workspace.** Carousel library and editor, named slide formats, one
   photo crop, text and image layers, TikTok safe areas, Library selection as
   starting photos, export in slide order. See the
   [`docs/specs/social-export.md`](../specs/social-export.md) and
   [`docs/tickets/social-export/`](social-export/README.md). No templates or
   Instagram feed/grid previews.
   Blocked by 2 (for the selection hand-off).

## Acceptance criteria

- [ ] Every row of the spec's parity inventory has a working Linux entry point, with the same menu path and shortcut as macOS apart from `Ctrl` for `⌘`.
- [ ] Library marks, cull verdicts, mask stacks and saved versions round-trip through the existing `.negs` sidecar fields only; no second store or catalog is introduced, and macOS-written fixtures load unchanged.
- [ ] Culling produces the same grouping and verdicts as macOS for the same evidence at the same thresholds, and changing a grouping threshold regroups without decoding.
- [ ] Masked edits, depth masks and repairs persist, re-render on reopen, and never modify the original file.
- [ ] A missing or uninstalled model shows a disabled control with a stated reason, and a download shows progress, can be cancelled, and retries after failure.
- [ ] The export preview matches the export's crop, border and size, and full-resolution export remains byte-identical to the current build.
- [ ] `GPUI Linux` and `GPUI Arch` are green (`cargo check` plus the `app/` unit tests), and the shared-model tests cover library, cull, mask, version, guide and social workspace behaviour.
- [ ] The owner has opened the Linux build on real X11 and Wayland hardware and confirmed the Library, Develop, cull, masks and previews; the Carousel workspace follows `docs/social-export-design.md`. A green CI run is not this confirmation.

## Blocked by

None (can start immediately). Slices 2–8 are blocked as listed above.

## Notes

- Verification runs locally with `./bin/tpl build` and `./bin/tpl check`; behavior is verified in isolated headless Sway on the built app.
- The agent tests the running app locally in isolated headless Sway with `tidynest/headless-wayland-harness` for every UI check.
- Fork work goes to `origin` (`wbrisenold/DarkNegs`), never `upstream`, and not directly to `main`.
