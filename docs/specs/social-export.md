# Social export workspace

Status: implementation history. The Photos/Carousel shell is replaced by the
[linear export flow](linear-export-flow.md) (ADR-0005). The Carousel model,
one crop, renderer, store and export core decisions still apply.

Source design:
[`docs/social-export-design.md`](../social-export-design.md). Decisions:
[ADR-0001](../adr/0001-linux-only-desktop.md),
[ADR-0002](../adr/0002-one-photo-crop.md),
[ADR-0003](../adr/0003-port-carouselbot-native.md),
[ADR-0004](../adr/0004-two-mode-export.md). Language:
[`GLOSSARY.md`](../../GLOSSARY.md). Tickets:
[`docs/tickets/social-export/`](../tickets/social-export/README.md).

## Problem Statement

The Linux app exports photographs from an Export card. It cannot turn a Library
selection into an ordered social post. A photographer must leave the app to
build a carousel, crop the same photograph twice, or guess whether the preview
matches the files.

The social workspace does not exist. Named slide formats, one shared photo
crop, carousel projects, slide layers, exact 1080-wide previews, captions and
ordered slide export are absent. Carouselbot's local-first editor is the
behaviour reference, but its model is not in the native app.

The Linux-only cleanup is also incomplete. Dead macOS, Windows, GTK, web,
Android and vendor paths still confuse the build, the docs and CI. RAW
development is now FlashRaw, but old rawler claims remain in places. The first
delivery must close that cleanup before the workspace moves.

## Solution

Finish the Linux-only cleanup. Then open one full-window **Export workspace**
with two modes:

- **Photos** keeps the current exporter: Save Preview, one export, Export All,
  engine choice, edge and pixels, depth, colour space, quality, naming,
  preflight, journal and progress.
- **Carousel** adds the native social workspace: projects, named slide formats,
  one **Photo crop**, white or chosen backgrounds, the Carouselbot three-pane
  editor, text and image layers, TikTok safe areas, captions and ordered export.

The **Preview** is the **Export**. One renderer returns the RGBA8 slide at 1080
design width; the canvas shows a downscale of that exact bitmap. The photograph
keeps one saved crop for the editor and every export. The carousel never makes
a second crop of the developed photograph.

The work is native Rust and GPUI. It has no account, no network, no webview and
no MCP. Carouselbot is ported with attribution where its behaviour applies.

## User Stories

### Linux-only cleanup

1. As a Linux photographer, I want one build and run path, so that I know which app I am testing.
2. As a maintainer, I want no macOS, Windows, GTK, web, Android or vendored app paths, so that a fix cannot land in dead code.
3. As a maintainer, I want CI and docs to name Linux only, so that a green check matches the product.
4. As a photographer, I want FlashRaw to develop every RAW, so that one decoder defines the source colours.
5. As a maintainer, I want rawler to stay metadata-only, so that a second RAW developer cannot return by accident.
6. As a photographer, I want the cleanup to leave the film maths and export bytes unchanged, so that existing edits still work.
7. As a maintainer, I want the cleanup ticket to preserve unrelated local work, so that the owner's uncommitted change is not lost.

### Export workspace

8. As a photographer, I want Export to open a full-window workspace, so that the controls and the picture have room.
9. As a photographer, I want Photos to open by default when a photograph is open, so that the current export habit still works.
10. As a photographer, I want a Photos/Carousel switch, so that I can move between still export and a social post in one place.
11. As a photographer, I want the workspace to keep my mode and selection when I close it, so that reopening is quick.
12. As a Library user, I want a selection to open Photos for a batch or Carousel for a new set, so that the starting action follows my intent.
13. As a keyboard user, I want the mode switch and main actions bound to keys, so that I do not need the pointer.
14. As a photographer, I want the workspace to use the existing darkroom visual language, so that it feels like the same app.

### Photos mode

15. As a photographer, I want Save Preview to stay in Photos, so that I can save the current view without starting an export.
16. As a photographer, I want single export, Export All, Reference/Fast, edge and pixels, bit depth, colour space, quality and naming to stay together, so that the current result does not change.
17. As a photographer, I want preflight to run before a batch, so that a known bad file stops the run with a clear reason.
18. As a photographer, I want the batch journal and progress panel, so that I can see each file and resume after a failure.
19. As a photographer, I want Export LUT to stay in its menu, so that a utility is not buried in the workspace.
20. As a photographer, I want the old Export card and its batch modal gone as separate surfaces, so that there is one export place.
21. As a photographer, I want a cancel to stop after the current file and keep finished files, so that a run is never lost.
22. As a maintainer, I want the existing Photos jobs and tests to remain the source of truth, so that Photos mode is a move, not a rewrite.

### Carousel projects and formats

23. As a photographer, I want to start a Carousel project from my Library selection in order, so that the post follows the set I already chose.
24. As a photographer, I want a Carousel library with two-level folders, a cover, a name and the last change, so that I can find a saved project.
25. As a photographer, I want to create, open, rename, duplicate, move and delete projects, so that the library is usable.
26. As a photographer, I want to add photos from the Library or a file dialog, and add solid slides, so that I can build the set.
27. As a photographer, I want a numbered slide rail and drag reorder, so that the post order is exact.
28. As a photographer, I want the named slide formats, a project default and a per-slide override, so that each frame has the right shape.
29. As a photographer, I want Custom to accept a height from 180 to 3840 at 1080 wide, so that unusual frames still export.
30. As a photographer, I want "Use photo shape" to set a Custom ratio from the source, so that a full-bleed slide takes one action.
31. As a photographer, I want the format table to show exact pixels, so that the preview and the file agree.

### One crop

32. As a photographer, I want Ready or Crop on every photo slide, so that I know which slides still need a crop.
33. As a photographer, I want Crop to open the same crop tool with the slide format selected, so that I do not learn a second crop.
34. As a photographer, I want the crop panel to offer Cover, Post, Square, Portrait, Story, TikTok, Pin, Landscape and Link, so that social ratios are easy to choose.
35. As a photographer, I want the social ratios stored as the existing Custom crop, so that no new sidecar field or migration is needed.
36. As a photographer, I want a different crop shape to fit the whole crop and fill the rest with the slide background, so that nothing is cut twice.
37. As a photographer, I want the confirmation to say that "Crop for this slide" changes the photograph's crop in Develop and every export, so that the action has no surprise.
38. As a photographer, I want to change the slide background, so that a fitted crop looks deliberate.
39. As a photographer, I want image layers to keep their own frame, so that a logo or secondary image is not the developed photograph.

### Carousel editor

40. As a photographer, I want the Carouselbot three-pane shape: slide rail, canvas and inspector, so that the editor is familiar.
41. As a photographer, I want the five-step strip to guide me without hiding controls, so that it is help, not a wizard.
42. As a photographer, I want the inspector to show Format, Photo, Text, Layers and Post one at a time, so that the canvas stays large.
43. As a photographer, I want an empty project to show "Add photos" and nothing else, so that the first action is obvious.
44. As a photographer, I want a caption for the post, separate from slide text, so that the caption follows the set.
45. As a photographer, I want the TikTok safe-area preview on Story and TikTok, so that important text is not covered.
46. As a photographer, I want canvas zoom from 0.2 to 3, so that I can inspect a detail without changing the export.
47. As a photographer, I want undo and redo for 200 steps, so that experimenting is safe.
48. As a photographer, I want copy and paste for layers, so that a style is quick to repeat.

### Text and image layers

49. As a photographer, I want text with font, weight, size, colour, alignment, rotation and opacity, so that the slide reads well.
50. As a photographer, I want plain, outline and boxed text, with full or per-line boxes, so that the text fits the design.
51. As a photographer, I want text laid out at 1080 design width, so that the preview and the export break lines at the same word.
52. As a photographer, I want bundled TikTok Sans and my own imported font files, so that the design can use the intended face.
53. As a photographer, I want a system font chosen by family, so that I can use an installed face.
54. As a photographer, I want a missing font to stop export with a clear message, so that a silent fallback cannot change the design.
55. As a photographer, I want image layers with frame, crop, rotation, opacity and z-order, so that I can place an asset exactly.

### Projects and assets

56. As a photographer, I want a project to save after a short delay and on quit, so that I do not think about saving.
57. As a photographer, I want atomic project saves and a backup, so that a crash cannot destroy the carousel.
58. As a photographer, I want a corrupt main file to load the backup and say so, so that I can recover.
59. As a photographer, I want duplicate to make new IDs and copy assets, so that two projects can diverge safely.
60. As a photographer, I want a project asset library, so that one logo or font is reused without repeated imports.
61. As a photographer, I want a missing photo to show Relink and block export, so that a silent wrong file is impossible.
62. As a photographer, I want an imported image to support PNG, JPEG, WebP, GIF, SVG and AVIF where the local decoder supports it, so that common assets work.

### Export

63. As a photographer, I want the Carousel to reuse the Photos encoding choices, so that quality and colour mean the same thing in both modes.
64. As a photographer, I want the default Carousel export to be PNG, 1080 wide, sRGB, no location metadata and Keep both, so that a first export is safe.
65. As a photographer, I want one folder for the Export set, so that the post is one deliverable.
66. As a photographer, I want files in slide order as `01-<project>-<slide>.png`, with at least two digits and clean names, so that the sort is correct.
67. As a photographer, I want `captions.txt` with one block per post on the cover number, so that the caption travels with the images.
68. As a photographer, I want a re-export to remove stale higher-numbered files with the same prefix, so that a shorter carousel leaves no old slides.
69. As a photographer, I want single-slide export, so that I can fix one slide without writing the set again.
70. As a photographer, I want preflight, progress, cancel and per-slide failure reasons, so that a large set is controllable.
71. As a photographer, I want the export bar to show Folder, Format and Export, with More for quality, colour, depth and existing files, so that the common path is short.
72. As a photographer, I want a smaller source to upscale with Lanczos and to see the delivered pixels, so that I know the result.
73. As a photographer, I want a crop-shape mismatch to warn but not refuse, so that a fitted slide can use the background.

### Video and verification

74. As a photographer, I want video slides with preview, scrub and MP4 with audio in phase 2, so that the carousel can match Carouselbot.
75. As a photographer, I want a missing video backend to say "Video support is not installed", so that the failure is clear.
76. As the owner, I want to open the Linux build, add a Library selection, crop one photograph, reorder two slides, add text and export, so that I can verify the real workflow.
77. As a maintainer, I want local isolated headless Sway UI testing on every app change, so that a build is never called a screen pass and GitHub CI stays free of UI checks.

## Implementation Decisions

### Linux-only baseline

- The desktop target is Linux only. The cleanup started in the previous change:
  macOS, Windows, GTK `linux/`, web, Android, wasm crates and `vendor/` are
  removed. Ticket 01 finishes the leftover dead platform branches, docs, ADRs
  and CI names.
- FlashRaw develops every RAW. rawler is retained only for TIFF/EXIF metadata.
  Every saved decoder name maps to FlashRaw; there is no second decoder.
- The cleanup does not change the film maths or export bytes. Existing `.negs`
  sidecars load without a migration. Unrelated local changes stay untouched.
- `./bin/tpl build` and `./bin/tpl check` are the implementation gate. A green
  build proves compilation, not screen behaviour.

### One workspace and two modes

- The Export command opens a full-window **Export workspace**. It is not a
  modal or a second window.
- **Photos** is the existing exporter. **Carousel** is the new social
  workspace. A single switch changes mode; the workspace model owns the active
  mode, the open Carousel project, the selected Slide and the return surface.
- When a photograph is open and no Carousel is active, Export opens Photos. A
  Library selection can open Photos for a batch or Carousel for a new set.
- Photos keeps the existing `Job`, `Choices`, `batch::Options`, `Journal`,
  `export_preflight` and `batch_view` contracts. The workspace binds them; it
  does not reimplement them. `Job::Preview`, `Job::Export` and `Job::Batch`
  move into Photos; batch progress is a floating panel over either mode.
- The old Export card, its batch card and the "Export N Photographs" modal are
  removed as separate surfaces. Export LUT stays in the menu and moves out of
  the card module.
- Photos controls stay visible. Carousel uses the short export bar with More.

### Slide formats and one crop

- `SlideFormat` is the app's one format table. It returns Cover 1080×608, Post
  1080×1350, Square 1080×1080, Portrait 1080×1440, Story 1080×1920, TikTok
  1080×1920, Pin 1080×1620, Landscape 1080×810, Link 1080×565 and Custom
  1080×round(1080×H/W), with H from 180 to 3840.
- A new project starts at Post. A new photo Slide uses the project format. A
  Slide may override the project format. "Use photo shape" writes Custom from
  the source ratio.
- Changing a Slide format never changes the Photo crop.
- `SocialCanvas` in `spektrafilm-io` remains only for the engine's legacy
  CLI/web presets. The app does not call it. Three shared aspects (1:1, 4:5,
  9:16) have a test that keeps the tables aligned; no new format is added to
  both.
- The **Photo crop** is one crop rectangle and straighten angle in the `.negs`
  sidecar. Develop and every export use it. The carousel fits the whole crop
  into the Slide: same shape fills; another shape is centred with the slide
  background. No base-photo pan or zoom is added.
- The crop panel gains a Social group. Each option sets the existing Custom
  ratio, so no new sidecar field is added. "Crop for this slide" changes the
  saved crop in Develop and every other export; the confirmation states this.
- Image layers keep their own frame and crop. That is the only second crop, and
  it belongs to the asset, not the photograph.

### Project model and storage

- A **Carousel project** is a folder under `XDG_DATA_HOME` or
  `~/.local/share`, in `negs/carousels/<id>/`: `project.json`, `assets/` and
  `preview.png`.
- The project stores `schema: 1`, `name`, `folderPath`, `createdAt`,
  `updatedAt`, `revision`, `format`, `caption` and ordered `slides`.
- A Slide stores `id`, optional `format`, `name`, a `source`, `background` and
  `layers`. A source is `Photo { path, size, modified }`, `Solid { color }`, or
  `Video { path, duration }` in phase 2. A Photo is a reference, not a copy, so
  the export sees the current `.negs` edits and Photo crop.
- A text layer stores its text, font id or family, weight, size in design
  pixels, colour, alignment, rotation, opacity, style (`plain`, `outline`,
  `boxed`), outline width, box shape (`lines`, `full`), box background, line
  height and letter spacing. Geometry is normalised to 1080 design width.
- An image layer stores asset id, frame x/y/width/height, rotation, opacity,
  z-order and a crop rectangle inside the asset. Use the existing image decoders;
  add WebP/GIF/AVIF support only where the current decoder lacks it, and use
  `resvg` for SVG. No browser or network decoder.
- Bundled TikTok Sans (SIL OFL) is always present. An imported font file is
  copied into the project's `assets/fonts/`; a system font is a family
  reference. A missing family blocks export with "Font missing". One shaper
  (`rustybuzz` shaping, `ab_glyph` outlines) lays out preview and export.
- Saves are atomic: write a unique hidden temporary file, copy the readable
  old file to `project.json.bak`, then rename. A corrupt main file loads the
  backup and says so. Save after a 400 ms debounce and on quit; `revision`
  increases on each save.
- Assets are content-addressed, so duplicate copies assets safely. Missing
  photos show Relink. A project's asset library is part of the project, not a
  second global catalog.

### Preview and render

- One renderer returns RGBA8 at 1080 design width for a Slide. The canvas
  downscales that exact bitmap with Lanczos; it does not lay out text or place
  layers again.
- `SocialSession` in `negs-app` owns the open project, selected Slide,
  development queue, render cache and cancel token. GPUI reads snapshots and
  keeps no second model.
- The photograph is developed by the existing engine path with current edits
  and Photo crop, then cached per Slide at the target pixels. Changing a layer
  re-composes; changing the crop or an edit invalidates. One worker develops
  one photo at a time, waits for a pending brightness match and can be
  cancelled.
- The session keeps the selected Slide and its neighbours at full size; the
  rest are 270 px thumbnails in a bounded LRU. It does not hold every Slide at
  1080.
- Canvas zoom 0.2–3× moves the displayed bitmap, never the export. The
  TikTok/Story safe-area overlay draws on top of the preview and is never in
  the rendered bitmap.

### Export

- Carousel reuses the Photos `Choices` and `batch::Options`: `OutputFormat`,
  `ExportEngine`, quality, bit depth, colour space and `Existing`. There is no
  second choices struct.
- Default: PNG, 1080 wide, sRGB, no location metadata, Keep both. A smaller
  source is upscaled with Lanczos; the delivered pixels are shown before
  export.
- The Export set writes into one folder in Slide order:
  `01-<project>-<slide>.png`, with JPEG/TIFF using the existing encoders; video
  uses `01-...mp4` in phase 2. `captions.txt` has one block per post on the
  cover number.
- Names use a port of Carouselbot's `safeFilename`: lower case, `a-z0-9-`, fall
  back to `slide`, 40 characters. The number has at least two digits and grows
  with the set. A re-export replaces its own canonical files instead of making
  `-2` copies, and removes older higher-numbered files and old `-2` copies
  with the same prefix. Files use a temporary name and rename.
- Preflight runs on every source photo (looks and masks). The batch journal and
  progress model are reused; items are Slides. Cancel stops after the current
  Slide and keeps finished files. "Show in Files" opens the folder.
- Single-slide export writes only the chosen Slide, with its place number
  from the set. It writes no `captions.txt` and removes no stale files.
- Refusals: no Slides; missing photo with Relink; missing image asset (name the
  Slide and asset); missing font; missing video backend; export or save already
  running; folder not writable. A crop-shape mismatch is a warning, not a
  refusal.
- Save Preview stays in Photos. It is not an export.
- Carousel chooses `OutputFormat` from the existing encoders; a full-resolution
  Photos export is never downgraded by the social path.

### Carouselbot parity

- Port the Carouselbot behavior in the design's parity table: local projects,
  two-level folders, covers, create/rename/duplicate/move/delete, per-slide
  formats, solid slides, text styles, image layers, bundled and imported fonts,
  TikTok preview, 1080-wide PNG, all/single export, zoom, 200-step history,
  layer clipboard, keyboard and video in phase 2.
- Do not port the browser store, MCP companion, AI control, Cloudflare deploy,
  domain migration, web share, collage templates, post groups, gradient/glow/
  shadow text, Instagram feed or grid previews.
- Carouselbot's crop/pan/zoom of the base photo is replaced by the one Photo
  crop. Image layers keep their frame.
- Video is phase 2. Prefer pure-Rust codecs; if coverage is insufficient, use a
  local FFmpeg or GStreamer system library. The video ticket records the
  decision, licence and packaging; no webview.

### Sequencing and seams

- Delivery order: Linux-only cleanup; Photos mode; Carousel model, formats and
  store; one-crop renderer and export core; project library; editor shell;
  text layers; image layers; editor tools; export run; assets and relink;
  owner verification of the still workflow; video and its own check.
- The highest test seam is `SocialSession` plus the renderer. Format geometry,
  one-crop fitting, project storage, filenames and renderer output are pure
  functions below that seam. The Photos mode keeps the existing export model
  as its seam. No widget-tree seam is added.
- The workspace is one GPUI surface. Shared Rust owns durable state and
  rendering; GPUI owns presentation, hit testing and input translation only.

## Testing Decisions

A good test checks an externally observable contract: the format pixels, the
fit geometry, the renderer bitmap, the project file round trip, the export
names, or the existing export result. It does not assert private fields,
snapshot a widget tree, or pin a colour constant.

- **Format and crop maths.** Unit-test every named Slide format, Custom bounds,
  a 3:2 crop in a 4:5 frame, a 4:5 crop filling a 4:5 frame, and the three
  shared aspects against the legacy `SocialCanvas`.
- **One renderer.** Render a Slide at 1080 design width; downscale for the
  preview; assert the preview bitmap is the rendered bitmap downscaled, not a
  second layout. Test a line break at 1080 and at preview scale.
- **Project store.** Round-trip schema 1; duplicate gives new IDs; atomic save
  writes tmp, backup and rename; a corrupt main loads backup; a missing photo
  and font block export with the stated messages.
- **Export files.** Assert slide order, at least two digits, sanitised names,
  `captions.txt`, stale-number removal, single-slide export and temporary
  rename. Test PNG, JPEG and TIFF through the existing encoders.
- **Photos regression.** Keep the current single and batch export tests,
  preflight, journal and byte results. Moving the card into Photos must not
  change them.
- **Sidecars.** A social crop is the existing Custom crop; old sidecars load
  unchanged. No second crop field and no migration catalog.
- **Session.** The selected Slide and neighbours stay cached; cancel stops
  after the current photo; changing crop or edits invalidates the cache.
- **Prior art.** Use the existing `negs-app` lifecycle/session tests, export
  model tests, `spektrafilm-io` geometry and save tests, and the
  `linux-feature-parity` test style. No new test harness.
- **Limits.** CI can prove compilation and these model contracts. UI checks are
  local only and use isolated headless Sway with
  `tidynest/headless-wayland-harness` virtual pointer and keyboard input. A
  build is not a UI pass.

## Out of Scope

- macOS, Windows, GTK `linux/`, web, Android, wasm crates and `vendor/`.
- Any new network, account, cloud share, MCP or AI agent control.
- Instagram feed/grid previews, collage templates, post groups, join/split, a
  profile handle, gaps, padding, corner radius, gradient/glow/shadow text, or a
  second photo crop.
- Replacing the full-resolution Photos exporter with the social renderer.
- Video in the first still-photo slices. Video is a phase 2 ticket after the
  still editor and export work.
- Changes to the film model maths, stock defaults, border maths or the current
  export byte contract.
- Distribution, Flatpak/AppImage, updates and accessibility automation.
- GitHub publication of the tickets is not part of this spec; the ticket files
  are local until the owner asks to publish them.

## Further Notes

- The design's old cleanup list said to keep GTK, wasm, Android and `vendor/`.
  The actual Linux-only change went further. ADR-0001 is amended: those trees
  are removed; FlashRaw develops every RAW; rawler is metadata-only. Ticket 01
  finishes the remaining branches, docs and CI names.
- The design's macOS planner deltas stand: Carouselbot, not the old planner, is
  the feature reference.
- Carouselbot is MIT. Keep its attribution in `THIRD_PARTY_NOTICES.md`.
- The video backend is the one open technical choice. It is not needed for the
  Photos or still-Carousel slices.
- The owner has an unrelated local change in the app canvas. Do not include it
  in the cleanup or workspace tickets.
- Ticket index and blocking edges: [`docs/tickets/social-export/`](../tickets/social-export/README.md).
