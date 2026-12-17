# Social export design

Status: design history. The Photos/Carousel switch and the Carouselbot three-pane editor are replaced by the linear export flow (ADR-0005). The model, one crop, renderer, project store and export core remain. Implementation history: [social-export](specs/social-export.md); tickets: [social-export](tickets/social-export/README.md). ADR-0001 (Linux only), ADR-0002 (one photo crop), ADR-0003 (Carouselbot port) and ADR-0005 (linear export flow) are the decisions.

## Goal

One export workspace turns photographs from the Library into an ordered social post. The preview is the export. The photo has one crop, and the editor and the export both use it. The workspace runs in the GPUI app at `app/`, with the model and renderer in shared Rust. It needs no account, no network, and no webview.

## One workspace, two modes

The Export command opens a full-window workspace with a Photos/Carousel switch.

**Photos** is the existing exporter. It keeps Save Preview, single export, batch export, the Reference/Fast engine, edge and pixels, PNG/TIFF depth, colour space, quality, naming, preflight, the batch journal, and the progress panel. The current `ExportCard` body becomes this mode. The old card is removed as a separate overlay, not as a job. LUT export stays in the menu; its code moves out of the card module. The jobs move like this:

| Current job | New home |
|---|---|
| `Job::Preview` (Save Preview) | Photos mode, Save Preview |
| `Job::Export` (one photograph) | Photos mode, Export |
| `Job::Batch` | Photos mode, Export All |
| Batch progress | A floating panel over either mode (`batch_view`); never a surface |
| Export LUT | Menu, unchanged |
| Preflight | Photos and Carousel, before start |

**Carousel** is the new social workspace. It has two states: the Carousel library and the Carousel editor. The library lists saved **Carousel projects** in two-level folders with a cover, name, and last change. The editor has the Carouselbot three-pane shape: numbered slide rail on the left, canvas in the centre, inspector on the right. A thin five-step strip on top is a guide, not a wizard; it points to the next action but never hides the bot's controls.

1. **Photos.** Add from the Library selection or a file dialog. The selection becomes slides in order.
2. **Format.** Choose the project format. A slide may override it.
3. **Crop.** Each slide shows Ready or Crop. Crop opens the one photo crop with the slide format selected.
4. **Text.** Add text and image layers. Optional.
5. **Export.** Choose the folder and press Export.

The inspector has the bot's sections: Format, Photo, Text, Layers, Post. One section is open at a time. The empty project shows "Add photos" and nothing else.

## Slide formats

All slide formats are 1080 pixels wide. The height follows the aspect.

| Name | Aspect | Pixels | Use |
|---|---|---:|---|
| Cover | 16:9 | 1080 × 608 | Landscape cover |
| Post | 4:5 | 1080 × 1350 | Instagram feed |
| Square | 1:1 | 1080 × 1080 | Square post |
| Portrait | 3:4 | 1080 × 1440 | Instagram grid |
| Story | 9:16 | 1080 × 1920 | Stories |
| TikTok | 9:16 | 1080 × 1920 | TikTok, with safe areas |
| Pin | 2:3 | 1080 × 1620 | Pinterest |
| Landscape | 4:3 | 1080 × 810 | Classic landscape |
| Link | 1.91:1 | 1080 × 565 | Link preview |
| Custom | W:H | 1080 × round(1080 × H / W) | Any frame, height 180–3840 |

A new project starts at **Post 4:5**. A new photo slide uses the project format; "Use photo shape" sets a Custom ratio from the source in one click. A slide may use a different format from its project. Changing a slide format never changes the photo crop.

**Format ownership.** `SlideFormat` is the app's one table. `SocialCanvas` in `spektrafilm-io` remains only for legacy engine presets (Square, Portrait, Story, fitted whole with a margin). The app's workspace does not call it. A test asserts the three shared aspects match, and no new format is added to both.

## One crop

The **Photo crop** is the only crop of the developed photograph. It is saved in the `.negs` sidecar. The export fits the whole crop into the slide format:

- Same shape: the crop fills the frame.
- Different shape: the crop is centred and fitted; the slide background fills the rest. The default background is white, editable per slide.
- A "Crop for this slide" button opens the same crop tool with the slide format as a Custom ratio.

The action changes the photograph's saved crop in Develop and in every other export, because there is one crop. The confirmation says so. The crop panel adds a Social group: Cover, Post, Square, Portrait, Story, TikTok, Pin, Landscape, Link. Each sets the existing Custom ratio, so no new sidecar field is needed and old sidecars load unchanged.

Image layers are not the developed photograph. They are assets placed on the slide, so they keep their own frame and crop, like a logo. This is the only second crop, and it belongs to the layer.

## Model and storage

A **Carousel project** is a folder under the app's data directory, `XDG_DATA_HOME` or `~/.local/share`, in `negs/carousels/<id>/`:

- `project.json`: the model, with `schema: 1`.
- `assets/`: content-addressed image files and imported fonts.
- `preview.png`: the cached cover.

Saves are atomic: write `project.json.tmp`, copy the old file to `project.json.bak`, then rename. A corrupt main file loads the backup and says so. The model saves after a 400 ms debounce and on quit. `revision` increases on each save.

The project stores `name`, `folderPath`, `createdAt`, `updatedAt`, `revision`, `format`, `caption`, and ordered `slides`. A slide stores `id`, optional `format`, `name`, a `source`, `background`, and `layers`:

- `Photo { path, size, modified }`: a Library photograph. The project does not copy it, because the export must use the current `.negs` edits and **Photo crop**. A missing file shows Relink.
- `Solid { color }`: a solid slide, no placeholder file.
- `Video { path, duration }`: phase 2.

A text layer stores text, font id or family, weight, size in design pixels, colour, alignment, rotation, opacity, style (`plain`, `outline`, `boxed`), outline width, box shape (`lines`, `full`), box background, line height, and letter spacing. Geometry is normalised to the 1080-wide canvas. Text is laid out at 1080 design width, never at the preview size.

An image layer stores asset id, frame `x`, `y`, `width`, `height`, rotation, opacity, `z`, and a crop rectangle inside the asset. A missing or unreadable asset shows on the slide preview and blocks export, so the preview never promises a slide the export cannot write.

Fonts: bundled TikTok Sans (SIL OFL) is always present. An imported font file is copied into `assets/fonts/` and belongs to the project. A system font is chosen by family from fontconfig and stored as a reference; if it is missing on reopen, the project shows "Font missing" and blocks export. The same shaper lays out both preview and export: `rustybuzz` for shaping and `ab_glyph` for outlines. No second layout path exists.

## Preview and render

One renderer returns RGBA8 at 1080 design width for a slide. The preview downscales that exact bitmap with Lanczos. It does not lay out text or place layers again. This is the rule that makes the preview trustworthy.

A `SocialSession` in `negs-app` owns the open project, the selected slide, the development queue, the render cache, and the cancel token. The GPUI layer reads snapshots; it does not keep a second copy.

The photo is developed by the existing engine path with the current edits and **Photo crop**, then cached per slide at the target pixels. Moving a layer or changing a colour re-composes the cache. Changing the crop or an edit invalidates it. A worker develops one photo at a time, waits for a pending brightness match, and can be cancelled. The session keeps the selected slide and its neighbours at full size, and the rest as 270 px thumbnails in a bounded LRU; it does not hold every slide at 1080.

The canvas zoom is 0.2–3× and moves the displayed bitmap, never the export. The TikTok/Story safe-area overlay draws on top of the preview and is never part of the rendered bitmap.

## Export

The carousel reuses the Photos choices where they apply: `OutputFormat`, `ExportEngine`, quality, bit depth, colour space, and `Existing`. `Choices` and `batch::Options` are the source; the carousel adds a slide list, not a second choices struct. The default is PNG, 1080 wide, sRGB, no location metadata, Keep both. A smaller source is upscaled with Lanczos and the delivered pixels are shown before export. The export bar shows Folder, Format, and Export; "More" opens quality, colour space, bit depth, and the existing-file policy. Photos mode keeps all of its current controls visible.

The **Export set** writes into one folder, in slide order:

- `01-<project>-<slide>.png` (JPEG and TIFF keep the existing encoders and settings). A single-slide export writes only that slide, with the same number it has in the set: no captions and no stale-file cleanup.
- `01-...mp4` for a video slide in phase 2 (H.264 + AAC).
- `captions.txt`: one block per post, on the cover's number.

Names are sanitised with a port of Carouselbot's `safeFilename`: lower case, `a-z0-9-`, fall back to `slide`, 40 characters, and `-2` on a collision. The number is at least two digits and grows with the slide count. A re-export removes older numbered files with the same prefix, so a shorter carousel leaves no stale slides. Files are written to a temporary name and renamed.

The export runs the existing `export_preflight` on every source photo (looks and masks), then develops and writes each slide. It reuses the batch journal and progress model; the item list is slides, not photographs. Cancel stops after the current slide and keeps finished files. Each slide shows its status, seconds, and failure reason; the final line gives the count. "Show in Files" opens the folder.

Refusals, in the words of the existing model:

| State | Message |
|---|---|
| No slides | Add a photo or a solid slide. |
| Missing photo | Relink `<file>` before export. |
| Missing image asset | The slide's logo or image is gone: add it again before export. |
| Missing font | Install or import `<font>` before export. |
| Video backend missing (phase 2) | Video support is not installed. |
| Export or save running | Wait for the current export to finish. |
| Folder not writable | The folder is not writable. Choose another. |
| Crop shape differs | Warning, not a refusal: export will show the background. |

Save Preview stays in Photos mode; it is not an export. The old Export card, its batch card, and the "Export N Photographs" modal are removed as separate surfaces. Their jobs live in Photos mode.

## Carouselbot parity

Carouselbot is the behaviour reference. The source column names the module or test to port.

| Carouselbot feature | Source | In Negs |
|---|---|---|
| Local projects, autosave, revision | `src/editor-projects.mjs`, `project-store.mjs`, `test/editor-projects.test.mjs` | First slice |
| Two-level folders, `/Client/Account` | `src/editor-model.mjs` (`normalizeFolderPath`), `test/editor-model.test.mjs` | First slice |
| Dashboard covers | `src/editor-output.mjs` | First slice |
| Create, rename, duplicate, move, delete project | `src/editor-projects.mjs` | First slice |
| Add photo; source aspect | `src/editor-actions.mjs`, `editor-model.mjs` | First slice: project format, plus "Use photo shape" |
| Per-slide format, project default, custom 180–3840 | `src/editor-model.mjs` (`ASPECT_RATIO_PRESETS`) | First slice |
| Crop, pan, zoom the base photo | `src/editor-model.mjs` (`getImageLayout`) | Replaced by ADR-0002: one photo crop, no pan or zoom |
| Solid-colour slides | `src/editor-actions.mjs`, `slide-background.mjs` | First slice |
| Project asset library | `src/editor-actions.mjs` | First slice |
| Text: font, weight, size, colour, alignment | `src/editor-model.mjs`, `slide-renderer.mjs` | First slice |
| Outlines | `src/slide-renderer.mjs`, `test/editor-model.test.mjs` | First slice |
| Boxed text, full and per-line backgrounds | `src/slide-renderer.mjs`, `test/editor-model.test.mjs` | First slice |
| Image layers: move, resize, crop, rotate, z-order | `src/layer-interactions.mjs`, `slide-renderer.mjs` | First slice |
| Bundled TikTok Sans | `assets/TikTokSans.ttf`, OFL | First slice |
| Installed local fonts | `src/project-fonts.mjs` | First slice: import + system family |
| TikTok placement preview | `src/editor-view.mjs` | First slice |
| 1080-wide PNG at each slide's aspect | `src/slide-renderer.mjs`, `editor-output.mjs` | First slice |
| Export all in slide order | `src/editor-output.mjs` | First slice |
| Single-slide export | `src/editor-output.mjs` (`exportActiveSlide`) | First slice |
| Canvas zoom 0.2–3 | `src/editor-model.mjs` | First slice |
| PNG, JPEG, WebP, GIF, SVG, AVIF import | `src/editor-model.mjs` (`isImageFile`) | First slice; extra decoders for WebP/GIF/AVIF, `resvg` for SVG |
| Undo and redo, 200 steps | `src/editor-state.mjs` | First slice |
| Copy and paste layers | `src/layer-interactions.mjs`, `editor-model.mjs` | First slice |
| Keyboard shortcuts | `src/editor-ui.mjs` | First slice |
| Video slides, MP4 with audio, looping clips | `src/video-export.mjs`, `video-media.mjs` | Phase 2; target included |
| Video preview, playback, scrub | `src/video-playback.mjs` | Phase 2 |
| Video sample (demo) | `src/video-sample.mjs` | Phase 2, optional |
| Browser IndexedDB, MCP, AI agent, cloud share, domain migration | — | Not ported |

## Deltas from the historical planner implementation

The earlier planner implementation is reference material, not the feature list. These are not carried:

- Collage templates and cells. Carouselbot has none, and a cell would need a second photo crop. A second photo can be an image layer.
- Post groups, join/split, a profile handle, gaps, padding, and corner radius. Carouselbot has projects and slides, not Instagram post groups.
- Gradient, glow, and shadow text. Carouselbot has plain, outline, and boxed text.
- Instagram feed and grid previews. Carouselbot has the TikTok safe-area preview. The feed/grid previews are not in this design.
- The five-step strip is an addition for guidance. The Carouselbot dashboard and three-pane editor remain the structure.

## Linux-only cleanup

The cleanup is the first ticket. It is partly landed and goes further than this
design's first draft:

- macOS, Windows, GTK `linux/`, web, Android, wasm crates and `vendor/` are removed.
- FlashRaw develops every RAW; rawler is TIFF/EXIF metadata only.
- Dead first-party platform branches, docs, ADR-0001 and CI names are cleaned.
- Film maths and export bytes do not change. Unrelated local work is preserved.

See [the social export spec](specs/social-export.md) for the current baseline
and the cleanup ticket.

## Delivery

1. **Cleanup.** Linux-only first-party app and engine branches. The Linux build passes; the film maths is unchanged.
2. **Photos mode.** Move the card's jobs and controls into the workspace. Keep the current export behaviour and tests.
3. **Carousel core.** Format table, project model, atomic store, one-crop composition, 1080 renderer, PNG/JPEG/TIFF export, `captions.txt`, tests.
4. **Carousel editor.** Library, slide rail, exact preview, guide, inspector, export bar. Remove the old card surface.
5. **Layers.** Text and image layers, imported and system fonts, styles, history, clipboard, TikTok safe areas, canvas zoom.
6. **Library.** Folders, duplicate, asset library, missing-file relink.
7. **Video.** Decode, preview, scrub, MP4 with audio. Use a local Linux media backend, not a webview. Prefer pure-Rust decoders and encoders; if codec coverage is not enough, use FFmpeg or GStreamer as a system library. This ticket chooses.
8. **Verification.** The agent checks the build locally in isolated headless Sway with `tidynest/headless-wayland-harness`: adds a Library selection, crops one photo to a format, reorders two slides, adds text, exports, and compares the preview with the files. GitHub CI does not run UI checks.

## Tests

- The format table returns the exact pixels, including Custom bounds.
- A 3:2 crop in a 4:5 frame is centred with background; a 4:5 crop fills the frame.
- A text line breaks at the same word at 1080 and at preview scale, because both use one render.
- Layer z-order, clipping, opacity and per-line backgrounds match the reference geometry.
- A re-export writes `01`, `02`, … in slide order and removes stale higher numbers.
- A project save and load round-trips; duplicate gives new IDs; a corrupt main file loads the backup.
- A missing font and a missing photo refuse the export with their messages.
- The full-size bitmap the preview displays equals the exported bitmap before encoding.
- `SlideFormat` and the legacy `SocialCanvas` agree on 1:1, 4:5, and 9:16.
- The Photos mode keeps the current single and batch export results, including preflight and the journal.
