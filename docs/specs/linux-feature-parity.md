# Linux parity with the macOS app

> **Superseded in part.** This spec predates ADR-0001 (Linux only) and the social export design (`docs/social-export-design.md`). The non-social slices stand. macOS and Windows are removed, not kept as references. The social planner slice is replaced by the Carouselbot-parity workspace in the [social export spec](social-export.md) and its [tickets](../tickets/social-export/README.md).

Spec for porting every user-facing macOS feature, including its custom UI, to
the Linux build (`app/`, GPUI). Written from the macOS sources under
`macos/Sources/NegsApp/`, the shared core under `crates/`, and the current
`app/src/` tree. No build ran for this document; every claim below is
source-derived.

## Problem Statement

The Linux build of Negs is not the app a macOS user has. It opens and develops a
photograph, but the workflows the fork was built for are absent:

- There is no Library workspace. No folder tree, facets, search, filter chips,
  mosaic, review page, statistics, inspector rail or selection bar. `app/src/`
  contains no workspace concept at all: the grid is a contact sheet over the
  open folder, not a library.
- There is no culling. `crates/negs-cull` exists but nothing on Linux can run
  an analysis, group duplicates or scenes, or show a verdict.
- There are no masks. The engine already accepts base64 mask layers and
  per-mask corrections, and the macOS app exposes subject/background/people
  selection, painting, refinement, overlay and per-mask exposure, temperature,
  tint and saturation. Linux has none of it, and no depth mask or repair.
- Saved edit versions, the social planner with its Instagram previews, export
  previews, crop composition guides, global reset defaults, auto straighten and
  the RAW white-balance picker do not exist on Linux.

So a Linux photographer cannot cull a shoot, rate and filter a library, mask a
subject, compare two versions, plan an Instagram post, or sample a neutral
patch. Sidecars already carry the data these features need
(`post.background_masks`, `variants`), which makes the gap purely surface: the
same files open on both platforms and mean different things.

## Solution

Make the Linux build reach behavioural and visual parity with the macOS app for
every user-facing feature, using the one shared GPUI UI. Concretely:

- Add a **Library** workspace beside Develop, with the macOS three-pane layout:
  sidebar folder tree and facets, justified mosaic or grid, inspector rail,
  filter chips, selection bar, search, import and new folder, statistics page
  and a full-stage review page. Marks stay in `.negs` sidecars; the root's
  cull analysis cache is reused.
- Add **culling** with the same analysis, thresholds, duplicate/scene grouping,
  verdicts, chips and keyboard as `MediaCull.swift`, using `crates/negs-cull`
  and the existing `spektrafilm-native` cull bridge.
- Add a **Masks** tab to the inspector: selection, brush paint/erase, refine,
  overlay, per-mask exposure/temperature/tint/saturation, depth masks
  (near/middle/far) and repair, each with explicit unavailable/downloading/
  failed states instead of a silently missing control.
- Add **saved edit versions** (two versions, wipe and three-up, resume, export
  the chosen version), **auto straighten**, the **RAW white-balance** neutral
  picker and temperature/tint wheel, **crop composition guides**, **global
  reset defaults**, an **export preview** pane, and the **social planner**
  window with Instagram feed and grid previews.
- Restyle every new surface in the existing darkroom language (`theme_gpui`,
  the print-on-sheet canvas, hand-drawn marks) so the Linux window reads as the
  same application, not a second one.

Export behaviour does not change: the film engine stays untouched and exports
stay byte-identical.

## User Stories

### Workspaces

1. As a photographer, I want a Library workspace and a Develop workspace reachable from one switcher, so that I can move between browsing and editing without a second window.
2. As a photographer, I want the switcher to show which workspace is active, so that I always know where I am.
3. As a photographer, I want choosing Develop from the Library to open the photograph I had selected, so that browsing leads straight to editing.
4. As a photographer, I want choosing Library from Develop to keep my edits and selection, so that switching is free.
5. As a keyboard user, I want the workspace switch bound to a key, so that I never need the pointer.
6. As a photographer, I want the last workspace restored at launch, so that the app opens where I left it.

### Library

7. As a photographer, I want to choose one root folder and have Negs scan it recursively, so that my whole archive is one library.
8. As a photographer, I want the root remembered between launches, so that I choose it once.
9. As a photographer, I want a sidebar listing every folder in the tree with photograph counts, so that I can jump to a shoot.
10. As a photographer, I want facet rows for camera, lens, film, paper, rating, flag, person and capture date, so that I can narrow without typing.
11. As a photographer, I want a search field that filters as I type, so that I can find a file quickly.
12. As a photographer, I want active filters shown as removable chips with a clear-all, so that I can see and undo what is narrowing the view.
13. As a photographer, I want a justified mosaic and a uniform grid, switchable, so that I can browse for feel or for detail.
14. As a photographer, I want a tile size control, so that I can trade density for legibility.
15. As a photographer, I want to rate, flag, and delete from the grid with the same keys as macOS, so that culling is muscle memory.
16. As a photographer, I want selection to survive rating and flagging, so that I can work through a set without losing my place.
17. As a photographer, I want shift-range and ctrl-toggle selection, so that I can act on many photographs at once.
18. As a photographer, I want a selection bar naming what is selected and what will happen, so that destructive actions are never a surprise.
19. As a photographer, I want an inspector rail for the selected photograph with preview, metadata and marks, so that I can judge without opening it.
20. As a photographer, I want to import photographs and their `.negs` sidecars into the tree by copying, so that originals elsewhere stay untouched.
21. As a photographer, I want to create a folder in the tree, so that I can file an import as I make it.
22. As a photographer, I want missing files remembered with their last rating and flag, so that an unplugged drive does not erase my culling work.
23. As a photographer, I want a full-stage review page with details rail, so that I can judge one frame large and step through the set.
24. As a photographer, I want a statistics page with counts by camera, lens, film, rating and date, so that I can see what my archive contains.
25. As a photographer, I want the library to show the same sidecar marks as macOS, so that the same folder looks the same on both systems.
26. As a photographer, I want deleting from the Library to move files to the freedesktop trash with a restorable path, so that a mistake is recoverable.
27. As a photographer, I want the library to survive a root change without carrying the previous root's marks into the new one, so that numbers stay honest.

### Culling

28. As a photographer, I want to analyse a folder in place, so that I get verdicts without moving files.
29. As a photographer, I want duplicate and scene grouping with adjustable thresholds, so that bursts collapse into one choice.
30. As a photographer, I want blur, exposure, closed-eye and subject-focus evidence per frame, so that I can see why a frame was flagged.
31. As a photographer, I want Pick Best per group, so that one keystroke keeps the strongest frame.
32. As a photographer, I want keep/delete/unmark to write Pick/Reject/none into sidecars, so that culling and Develop never disagree.
33. As a photographer, I want cull verdicts as filter chips, so that I can review only the rejected frames.
34. As a photographer, I want the analysis cached per photograph by path, size and modification date, so that reopening the library is instant and stale frames are re-analysed.
35. As a photographer, I want changing duplicate or scene thresholds to regroup without decoding again, so that exploration is cheap.
36. As a photographer, I want a progress and cancel path during analysis, so that a large folder is not a hang.

### Masks, depth and repair

37. As a photographer, I want to select the subject, background, a foreground object or people as a mask, so that local corrections are quick.
38. As a photographer, I want to paint and erase on the mask, so that the selection follows my intent.
39. As a photographer, I want an overlay toggle, so that I can see exactly what the mask covers.
40. As a photographer, I want per-mask exposure, temperature, tint and saturation, so that one area can be shaped without touching the rest.
41. As a photographer, I want several mask layers with individual visibility, so that I can build up a look.
42. As a photographer, I want a near/middle/far depth mask with a depth preview and range control, so that I can treat foreground and background differently.
43. As a photographer, I want to repair a masked area, so that an unwanted object can be removed without leaving Negs.
44. As a photographer, I want mask, depth and repair edits saved in the sidecar and re-rendered on reopen, so that the work is part of the photograph.
45. As a photographer, I want a clear message and a disabled control when a model is not installed, so that a missing model is not mistaken for a broken feature.
46. As a photographer, I want download progress, cancel and a retryable failure, so that a first use is understandable.
47. As a photographer, I want masks to never modify the original file, so that repair is non-destructive.

### Versions, compare and reset

48. As a photographer, I want to save two versions of one photograph, so that I can try a different film without losing the first.
49. As a photographer, I want to wipe and three-up compare those versions, so that I can choose between them.
50. As a photographer, I want to resume editing either version, so that version two is not a dead end.
51. As a photographer, I want to export the selected version, so that the version I chose is the file I get.
52. As a photographer, I want the chosen version to survive relaunch, so that the sidecar is the single truth.
53. As a photographer, I want crop composition guides (thirds, golden, fifths, diagonals, centre), so that composition is easier.
54. As a photographer, I want guides never to appear in the export, so that the overlay stays an aid.
55. As a photographer, I want crop ratios that account for the selected border, so that the finished canvas is the ratio I chose.
56. As a photographer, I want to choose which parameter groups a global reset preserves, so that my habits survive a reset.
57. As a photographer, I want to save current values as a reset baseline, so that my normal starting point is one command away.

### Editor corrections and previews

58. As a photographer, I want auto straighten that proposes a small correction or plainly does nothing, so that a horizon is one click.
59. As a photographer, I want to sample a neutral patch for RAW white balance, so that a colour cast is removed by eye, on the image.
60. As a photographer, I want a temperature/tint wheel and camera-preset choices where the camera data exists, so that white balance matches my camera's preview.
61. As a photographer, I want an export preview pane showing the finished frame with border and crop, so that I know what the file will be.
62. As a photographer, I want the preview to match the export in crop, border and size, so that it is trustworthy.

### Social workspace

> Replaces the planner stories. The shell is the [linear export flow](linear-export-flow.md) (ADR-0005); the Carousel model and renderer follow Carouselbot, use one photo crop, and use TikTok safe areas instead of Instagram feed/grid previews.

63. As a photographer, I want one export workspace with a linear Photos → Output → Format → Review → Export flow, so that a single photograph and a carousel use the same path.
64. As a photographer, I want a saved Carousel picker, so that I can return to a set without a separate project library.
65. As a photographer, I want named slide formats and one crop, so that the preview and the file agree.
66. As a photographer, I want text and image layers, so that titles and logos are part of the slide.
67. As a photographer, I want TikTok safe areas, so that I can place text where the platform does not cover it.
68. As a photographer, I want the Library selection to become slides in order, so that culling flows into posting.
69. As a photographer, I want the set exported in slide order, so that I can upload it as it will appear.
70. As a photographer, I want the project to persist, so that I can return to it after a relaunch.

### Parity of feel

71. As a photographer, I want every new surface in the same darkroom theme as the editor, so that the app feels like one product.
72. As a photographer, I want the app to look right on X11 and on Wayland, so that my desktop choice is not a compromise.
73. As a photographer, I want my photographs' colours to be correct on a calibrated display, so that the library and previews are trustworthy.
74. As a photographer, I want the same sidecars to round-trip between macOS and Linux without loss, so that I can work on either machine.
75. As a photographer, I want the same menu paths and keyboard shortcuts as macOS, so that switching systems changes nothing about how I work.

## Implementation Decisions

### Where the work lives

- **One UI, one core.** Every surface is built in the shared GPUI app, never in `linux/` (the retiring GTK4 app). Durable state, calculations and serialization belong in the shared Rust core (`negs-app`, `negs-library`, `negs-cull`, `negs-marks`, `spektrafilm-*`); the GPUI layer owns presentation, hit testing and input translation only. This is the existing architecture and the reason "1:1" is reachable at all.
- **No engine change.** `spektrafilm-*`, `negs-libraw` and `vendor/` are untouched. Exports must remain byte-identical; the mask layer, ITCWB estimate, neutral-patch estimate, crop and border behaviour the port needs already exist there.
- **New shared modules** (names, not paths): a workspace model that owns which of Library/Develop is showing; a library browse model that wraps the existing library scan/filter/selection with the macOS facet, chip, search and statistics vocabulary; a cull session that wraps the existing cull maths and cache; a mask stack (layers, selection source, brush strokes, per-mask parameters) that serializes into the sidecar's existing post-mask fields; a version list over the sidecar's existing `variants`; a crop-guide geometry helper; a reset-defaults policy; a social workspace model with carousel projects, slides, text and image layers, and render requests.
- **Platform edges stay in the platform layer.** The Linux trash implementation already follows the freedesktop spec (`.trashinfo` with original path and date, removed on restore) and hidden sidecars are dot-prefixed; both were changed in this session and are the model for how the remaining edges (root-folder bookmark equivalent, folder watch, ICC) are handled.

### Interfaces and contracts

- A **SelectionSource** abstraction supplies segmentation masks. On macOS it is Vision. On Linux the source must be a local, on-device model or an explicit "not installed" result; no photograph leaves the machine. The mask *container*, painting, overlay, per-mask parameters and sidecar round trip are built and tested first, so segmentation can be swapped or initially absent without reworking the feature. Choosing and packaging that runtime is the one hardware/vendor decision this spec leaves open; it must be made before masks can be called complete on Linux.
- **Depth and repair** follow the same pattern: provider trait plus a model state machine (absent, downloading with progress and cancel, ready, failed with a retryable message). Controls exist and are disabled with an explanatory reason before the runtime is present; they must not silently disappear.
- **Library marks** go through the existing `SidecarPatch` queue and mirror into the library model. No second store, no catalog database, no migration. The library's cull cache is keyed by path, size and modification date, exactly as on macOS, and grouping regroups from stored values without decoding.
- **Versions** use the sidecar's `variants` array, with the active version identified in the session. Export renders the active version's edits; nothing about the export path changes.
- **Workspace state** is part of the session, not a second preference: a single enum on the shared model, mirrored by the switcher so state is never duplicated.
- **Menus and keys** follow `MainMenu.swift`: the same command titles, the same plain-key bindings for rating/flag, and the same enable/disable and tick rules per workspace. Where macOS uses `⌘`, Linux uses `Ctrl`; where macOS has a system menu bar, Linux keeps the in-window one.
- **Look** is restyled from the SwiftUI sources: Lumina-style library three-pane geometry, the ink/hairline control vocabulary, hand-drawn marks, the print-on-sheet canvas and the eight viewer sheets. No new design language is invented.

### Sequencing

Deliver in vertical slices, each demoable on a running Linux window: workspace shell and switcher; library browse (root, tree, facets, search, chips, grid, inspector, selection); culling on top of that browse; versions and crop guides (editor-side, no new model runtime); masks with painting and per-mask parameters on a manually painted selection; depth and repair behind the provider state machine; social planner; then parity polish (auto straighten, RAW WB picker, export preview, reset defaults, statistics and review pages if not already covered).

## Testing Decisions

A good test here checks externally observable behaviour: what a command does to the shared model and the sidecar, and what geometry a layout helper returns. It does not assert private fields, snapshot a widget tree, or pin a colour constant.

- **Highest seam: the shared app model.** One seam, used by all three platforms, exercised with a real helper where the macOS suite does the same. Prior art: the existing lifecycle/session tests in `negs-app` drive open, edit, save, undo, export and reopen through the model; new library, cull, mask, version and social workspace behaviour is tested the same way, with fixture folders and sidecars rather than live UI.
- **Pure helpers tested directly.** Cull grouping and verdict maths in `negs-cull`; crop-guide geometry, ratio-with-border maths, reset-defaults selection, planner layout and Instagram crop maths as pure functions with unit tests. Prior art: the app's existing layout tests (grid/strip/print/crop geometry) and the cull crate's threshold tests.
- **Sidecar round trip as a contract test.** A mask stack, a version pair and a cull mark set are written, reread and compared; macOS-written fixtures must load on Linux and Linux-written fixtures must load on macOS byte-for-byte where the schema allows.
- **Guided tours for the human check, not assertions.** The app's existing bench tours drive the real UI for screenshots taken by a person; they are not a UI pass on their own.
- **What CI can and cannot prove.** The `GPUI Linux` and `GPUI Arch` gates run `cargo check` and the `app/` unit tests; a green run proves compilation and the unit-level contracts. Behaviour and appearance on a real Linux desktop are verified by the owner opening the app; nothing in this spec may be reported as verified on the strength of a build. Driving or screenshotting the running app is not available to the agent, so any check only UI automation could perform stays unrun and is reported as such.

## Out of Scope

- Any change to the film model's maths, stock defaults, border rendering maths or the export byte contract. Removing the macOS and Windows platform branches is allowed; the maths does not change.
- Keeping `macos/` or the SwiftUI app. ADR-0001 removes the macOS and Windows app trees.
- Windows parity work. Windows is removed.
- Retiring `linux/` (the GTK4 app) — it is a separate Linux port and stays until a task names it.
- Hosting, uploading to Instagram, or any network service: the carousel renders files locally.
- Distribution work (Flatpak/AppImage, updates), which the distro package manager owns.
- Accessibility parity for GPUI, which has no automation tree in this version.

## Further Notes

### Parity inventory (source-derived, before implementation)

| Area | macOS source of truth | Linux today | Slice |
|---|---|---|---|
| Library workspace, sidebar, facets, chips, search, mosaic/grid, inspector, selection bar, import, new folder, review page, statistics | `LibraryWorkspaceView`, `LibrarySidebarView`, `LibraryBrowser`, `LibraryGrid`, `LibraryFilterBar`, `LibraryToolbar`, `LibraryInspectorPanel`, `LibraryReviewPage`, `LibraryDetails`, `LibraryImporter`, `LibraryAddActions`, `LibraryStats*`, `MediaLibrary`, `PhotoBrowser` | Partial. Workspace, tree, sets, search, chips, mosaic/grid, inspector, selection bar, import, new folder, Review and Statistics are present; the camera, lens and date facets are Statistics scopes, not sidebar facet rows | 1, 2 |
| Culling analysis, grouping, thresholds, chips, Pick Best, cache | `MediaCull`, `CullAnalyzer`, `CullTypes`, `CullSettingsSheet`; maths in `negs-cull` | Present. In-place analysis, grouping, thresholds, verdict chips, Pick Best and the path+size+mtime cache | 3 |
| Masks: selection, paint/erase, refine, overlay, per-mask corrections | `BackgroundMask`, `MaskPainting`, inspector Masks tab; engine `post.background_masks`, `skin_subject_mask_png_base64` | Partial. Brush, subject, background and depth selection, paint/erase, overlay, layers and per-mask corrections; no refine brush | 5 |
| Depth masks (near/middle/far, preview, range, download) | `DepthMask` | Partial. Near/middle/far masks and the mask overlay; fixed bands, no range control or depth preview; models are installed by hand, so no download, progress or retry | 6 |
| Repair (LaMa inpainting) | `LaMaInpainting` | Partial. Heal and Clone store a nearby-source patch; no LaMa inpainting | 6 |
| Saved edit versions, wipe/three-up, export a version | `NegsApp`, `EditorModel`, preview selector; sidecar `variants` | Present. Two saved versions, wipe and three-up compare, resume editing, and the active edits render on export | 4 |
| Crop composition guides, border-aware ratios | `Crop` | Partial. Aspect presets and thirds, golden, fifths, diagonal and centre guides, drawn on screen only; ratios are still set before the border | 4 |
| Global reset defaults | inspector Reset popover | Present. Per-slider and per-tab reset, an 11-group keep policy and a saved baseline, kept in the app preferences | 4 |
| Auto straighten | `AutoStraighten` (Vision horizon + pure edge vote) | Present. The portable edge vote proposes a level correction; macOS's Vision horizon step has no Linux equivalent, so the vote is the documented deviation | 7 |
| RAW white balance neutral picker, wheel, camera presets | inspector Color section; engine `estimate_neutral_white_balance`, `estimate_itcwb`, camera presets | Partial. White-balance choice with custom temperature and tint; no image neutral picker, wheel or camera presets | 7 |
| Export preview pane | `ExportPreview` | Absent. The export card saves the current preview; it does not show the finished frame | 7 |
| Social workspace: carousel projects, named slide formats, one photo crop, text/image layers, TikTok safe areas, export | Carouselbot (MIT), with `SocialPlan` and `SocialRenderer` as reference; `docs/social-export-design.md` | Absent | 8 |
| Editor, film/paper tray, presets, print on sheet, crop, compare, negative, batch, settings, menus, marks, scopes | already shared GPUI surfaces | Present | — |

**Slice status:** 1–3 done on this branch; 4 implemented apart from border-aware ratios; 5–6 implemented with the gaps above (refine, range/download, LaMa); 7 partial (export preview); 8 absent. Statuses are source-derived on branch `library-workspace-shell`; no UI pass was run.

### Evidence limits

- This inventory is source-derived. Nothing here was run: this checkout builds only on GitHub Actions, and a build proves compilation, not behaviour.
- Where macOS behaviour depends on Vision, Core ML or Core Image, parity requires a deliberate substitute. Auto straighten and mask selection are the two places where "the same feature" may mean "the same user-visible result from different maths"; each must ship with its deviation documented rather than implied.
- The export workspace's shell is settled by ADR-0005: one linear flow, not the old two-mode shell. The Carousel model and renderer follow Carouselbot, not the macOS planner's templates and Instagram previews.
