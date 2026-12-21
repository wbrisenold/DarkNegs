# DarkNegs

DarkNegs is a Linux desktop photo editor. It develops camera RAW files with
[FlashRaw](https://github.com/ybouane/flashraw), then renders them through a
spectral film, print and scan model. Edits live beside your photographs. The app
runs on your machine: it has no account, no cloud service and no telemetry.

The application builds as `Negs` from [`app/`](app/). Linux is the only supported
desktop target. The macOS, Windows, Android and web apps are gone from this
fork. See [ADR-0001](docs/adr/0001-linux-only-desktop.md).

## What DarkNegs adds

On top of the shared Negs film engine and editor, this fork adds:

| Addition | What it does | Gallery |
| --- | --- | --- |
| Folder Library and culling | Recursive folder library, search, filter chips, mosaic/grid, selection bar, Review page, Statistics page, in-place OpenPhotoCull analysis, duplicate and scene grouping, Pick Best, cull thresholds | [Library and culling](#library-and-culling) |
| Editable masks | Brush, Subject, Background, Sky, depth near/middle/far, Select object, Heal, Clone and Erase with mask layers, feather, expand, range and per-mask adjustments | [Masks and retouch](#masks-and-retouch) |
| Retouch panel | Paused while native processing is rebuilt; legacy sidecar values removed | [Masks and retouch](#masks-and-retouch) |
| Colour shapers | Skin Shaper, Elastic Colour, Hue Shaper and Split Tone controls | [Film, print and colour](#film-print-and-colour) |
| Output looks and Film Expand | AgX · Blender Base and AgX · Referent Hue output looks; Expand black point, white point and colour mode | [Film, print and colour](#film-print-and-colour) |
| Saved versions and compare | Two saved versions per photograph, wipe and three-up compare, resume editing a version, export the active version | [Finishing](#finishing-crop-versions-history-presets) |
| Crop guides and global reset | Rule-of-thirds, golden, fifths, diagonal and centre guides; Auto Find Level; global reset keep groups and saved baseline | [Finishing](#finishing-crop-versions-history-presets) |
| Photo diagnostic scopes | Clipping, false colour, saturation, skin and neutral overlays; ten BHS U2 views with Rec.709, DaVinci WG and ACEScct interpretation | [Film, print and colour](#film-print-and-colour) |
| Export Studio and Save Preview | Shared grouped format renderer, nine social frame tiles, exact finished-frame preview, batch progress and completion, Save Preview | [Export Studio and Save Preview](#export-studio-and-save-preview) |

## Gallery

Photo wall of the built Linux app (`app/target/release/Negs`), captured in an
isolated headless Sway session with the repository sample photographs. Click a
tile to open the full-size image. The capture record is in
[docs/audit/2026-12-18-readme-gallery-refresh.md](docs/audit/2026-12-18-readme-gallery-refresh.md).

[Jump to Library](#library-and-culling) · [Film, print and colour](#film-print-and-colour) · [Masks and retouch](#masks-and-retouch) · [Finishing](#finishing-crop-versions-history-presets) · [Export Studio](#export-studio-and-save-preview) · [Settings](#settings)

### Library and culling

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/readme/library-mosaic.jpg"><img src="docs/screenshots/readme/library-mosaic.jpg" width="255" alt="Library workspace with rated, picked, rejected and unrated photographs, cull verdicts and inspector"></a> | <a href="docs/screenshots/readme/library-review.jpg"><img src="docs/screenshots/readme/library-review.jpg" width="255" alt="Review page with a full-stage photograph, details, Develop action and filmstrip"></a> | <a href="docs/screenshots/readme/library-statistics.jpg"><img src="docs/screenshots/readme/library-statistics.jpg" width="255" alt="Statistics page with photograph counts, shooting calendar and culling keep rate"></a> |
| **Library workspace**<br>Rated, picked, rejected and unrated frames with cull verdicts and inspector | **Review page**<br>Full-stage frame, details, Develop action and filmstrip | **Statistics**<br>Library counts, shooting calendar and culling keep rate |
| <a href="docs/screenshots/readme/library-analyze.jpg"><img src="docs/screenshots/readme/library-analyze.jpg" width="255" alt="Analyze menu with selected, new and all analysis, grouping, blur rejection and cull settings"></a> | <a href="docs/screenshots/readme/library-cull-settings.jpg"><img src="docs/screenshots/readme/library-cull-settings.jpg" width="255" alt="Cull Settings strip with blur, exposure, duplicate distance and scene window thresholds"></a> | <a href="docs/screenshots/readme/library-selection.jpg"><img src="docs/screenshots/readme/library-selection.jpg" width="255" alt="Library selection bar with rating, flag and trash actions for selected photographs"></a> |
| **Analyze menu**<br>Analyze selected, new or all; regroup duplicates and scenes; reject blurry frames; Cull Settings | **Cull Settings**<br>Blur, exposure, duplicate distance and scene-window thresholds | **Selection bar**<br>Multi-select actions for rating, flags and trash |

### Film, print and colour

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/readme/develop-light.jpg"><img src="docs/screenshots/readme/develop-light.jpg" width="255" alt="Light tab with brightness, tone, AgX Look, detail, silver retention and Film Expand controls"></a> | <a href="docs/screenshots/readme/develop-colour.jpg"><img src="docs/screenshots/readme/develop-colour.jpg" width="255" alt="Colour tab with Color Boost, Saturation, Skin Shaper and Elastic Colour controls"></a> | <a href="docs/screenshots/readme/develop-output-look.jpg"><img src="docs/screenshots/readme/develop-output-look.jpg" width="255" alt="Output look menu with Original Tone, AgX Blender Base and AgX Referent Hue over Morning Coast sample"></a> |
| **Light tab**<br>Brightness, tone with AgX Look, detail, silver retention and Film Expand | **Colour tab**<br>Color Boost, Saturation, Skin Shaper and Elastic Colour | **Output Transform**<br>Original Tone, AgX · Blender Base and AgX · Referent Hue |
| <a href="docs/screenshots/readme/develop-white-balance.jpg"><img src="docs/screenshots/readme/develop-white-balance.jpg" width="255" alt="Light tab explains white balance is available for camera RAW files and already baked into RGB files"></a> | | |
| **RAW White Balance**<br>Camera RAW-only correction; RGB files retain embedded white balance | | |
| <a href="docs/screenshots/readme/develop-u2-gamut.png"><img src="docs/screenshots/readme/develop-u2-gamut.png" width="255" alt="U2 Gamut Warning view with yellow near-gamut pixels on monochrome developed photograph"></a> | | |
| **U2 Gamut Warning**<br>Yellow marks near-gamut colors; magenta marks negative converted channels | | |
| <a href="docs/screenshots/readme/develop-film.jpg"><img src="docs/screenshots/readme/develop-film.jpg" width="255" alt="Film tab with film exposure, format, curves, grain, halation, DIR couplers and print controls"></a> | <a href="docs/screenshots/readme/develop-film-stocks.jpg"><img src="docs/screenshots/readme/develop-film-stocks.jpg" width="255" alt="Film stock menu listing Kodak, Fujifilm, CineStill, Harman, Lomography and Agfa stocks"></a> | <a href="docs/screenshots/readme/develop-paper-stocks.jpg"><img src="docs/screenshots/readme/develop-paper-stocks.jpg" width="255" alt="Paper stock menu listing colour papers, motion picture print films and black-and-white papers"></a> |
| **Film tab**<br>Film exposure, format, curves, grain, halation, DIR couplers and print controls | **Film stocks**<br>Kodak, Fujifilm, CineStill, Harman, Lomography, Agfa and more | **Paper stocks**<br>Colour papers, motion picture print films and black-and-white papers |

### Masks and retouch

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/readme/masks-panel.jpg"><img src="docs/screenshots/readme/masks-panel.jpg" width="255" alt="Masks panel with New brush, Subject, Background, Sky, People and Depth near, mid and far controls"></a> | <a href="docs/screenshots/readme/masks-sky.jpg"><img src="docs/screenshots/readme/masks-sky.jpg" width="255" alt="Sky mask orange overlay on Morning Coast with sky mask layer and actions"></a> | <a href="docs/screenshots/readme/masks-edge-range.jpg"><img src="docs/screenshots/readme/masks-edge-range.jpg" width="255" alt="Mask edge and range controls with feather, expand, luminance and hue range and per-mask adjustments"></a> |
| **Mask sources**<br>New brush, Subject, Background, Sky, People and Depth near/middle/far | **Sky mask**<br>Sky estimate overlay with mask layers and per-layer actions | **Edge, range and adjustments**<br>Feather, expand, luminance and hue range, exposure, temperature, tint and saturation |
| <a href="docs/screenshots/readme/masks-object-brush-repair.jpg"><img src="docs/screenshots/readme/masks-object-brush-repair.jpg" width="255" alt="Mask Select object, Brush add and erase, Overlay and Repair Erase, Heal and Clone controls"></a> | <a href="docs/screenshots/readme/develop-retouch.jpg"><img src="docs/screenshots/readme/develop-retouch.jpg" width="255" alt="Retouch tab paused while native processing is rebuilt"></a> | |
| **Select object, brush and repair**<br>Select object prompt controls (SAM 2.1), brush add/erase, overlay opacity and Repair controls | **Retouch tab**<br>Paused; legacy Retouch values removed from photo sidecars | |

### Finishing: crop, versions, history, presets

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/readme/develop-crop.jpg"><img src="docs/screenshots/readme/develop-crop.jpg" width="255" alt="Crop screen with rule of thirds guide, aspect ratios, straighten with Auto Find Level and flip"></a> | <a href="docs/screenshots/readme/compare-menu.jpg"><img src="docs/screenshots/readme/compare-menu.jpg" width="255" alt="Compare menu with Before vs Current, Version 1 vs Version 2, three-up and apply version actions"></a> | <a href="docs/screenshots/readme/compare-versions.jpg"><img src="docs/screenshots/readme/compare-versions.jpg" width="255" alt="Wipe compare between Version 1 Kodak Gold 200 and Version 2 Kodak Ektar 100"></a> |
| **Crop**<br>Rule-of-thirds, golden, fifths, diagonal and centre guides; straighten with Auto Find Level; flip | **Compare and versions**<br>Before vs Current, Version 1 vs Version 2, three-up, save and apply versions | **Version wipe**<br>Version 1 (Kodak Gold 200) against Version 2 (Kodak Ektar 100) |
| <a href="docs/screenshots/readme/develop-history.jpg"><img src="docs/screenshots/readme/develop-history.jpg" width="255" alt="History popover with named edit steps, Original and Add Mask, current marker and jump hint"></a> | <a href="docs/screenshots/readme/develop-presets.jpg"><img src="docs/screenshots/readme/develop-presets.jpg" width="255" alt="Presets pane with a saved Kodak Ektar 100 film, paper and Lab preset card"></a> | <a href="docs/screenshots/readme/develop-export-tab.jpg"><img src="docs/screenshots/readme/develop-export-tab.jpg" width="255" alt="Inspector Export tab with image size and border style tiles Solid, Film, Keyline and 35mm"></a> |
| **History**<br>Named steps, current marker and jump to a step | **Presets**<br>Saved film, paper and Lab settings as a reusable card | **Image size and border**<br>Solid, Film, Keyline and 35mm border styles; 3:4 social extension |

### Export Studio and Save Preview

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/readme/export-photos.jpg"><img src="docs/screenshots/readme/export-photos.jpg" width="255" alt="Export Studio Photos step with export queue and exact-frame preview"></a> | <a href="docs/screenshots/readme/export-format.jpg"><img src="docs/screenshots/readme/export-format.jpg" width="255" alt="Export Studio Format step with PNG, JPEG and TIFF, Fast GPU and Reference engines, social frames, resize, bit depth and colour space"></a> | <a href="docs/screenshots/readme/export-social-square.jpg"><img src="docs/screenshots/readme/export-social-square.jpg" width="255" alt="Export Studio Format with Square social frame selected and square preview"></a> |
| **Photos step**<br>Export queue with the current photograph and exact-frame preview | **Format step**<br>PNG, JPEG and TIFF; engine; nine social frame tiles; resize, bit depth, colour space, naming and collision rule | **Social frame**<br>Square selected: preview crops to fill; social formats write 8-bit sRGB |
| <a href="docs/screenshots/readme/export-destination.jpg"><img src="docs/screenshots/readme/export-destination.jpg" width="255" alt="Export destination step with folder path, output file list and Export button"></a> | <a href="docs/screenshots/readme/export-done.jpg"><img src="docs/screenshots/readme/export-done.jpg" width="255" alt="Shared export progress dialog showing one Morning Coast photograph exported in 2.0 seconds"></a> | <a href="docs/screenshots/readme/save-preview.jpg"><img src="docs/screenshots/readme/save-preview.jpg" width="255" alt="Save Preview card with exact frame preview, folder, file name and grouped format controls"></a> |
| **Destination**<br>Folder, output file list and batch export | **Done**<br>Shared progress card with per-file and total timings | **Save Preview**<br>Same grouped format renderer with preview, folder, file name and Save |

### Settings

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/readme/settings-photographs.jpg"><img src="docs/screenshots/readme/settings-photographs.jpg" width="230" alt="Settings Photographs page with film sets, keep paper, RAW and JPEG pairing and sidecars"></a> | <a href="docs/screenshots/readme/settings-defaults.jpg"><img src="docs/screenshots/readme/settings-defaults.jpg" width="230" alt="Settings Defaults page with new-photo film, paper, film format, spectral upsampling and output tone"></a> | <a href="docs/screenshots/readme/settings-speed.jpg"><img src="docs/screenshots/readme/settings-speed.jpg" width="230" alt="Settings Speed page with preview quality, previews, 12 MP limit, fast grain and low-memory export"></a> |
| **Photographs**<br>Fotufilm and Negs-built film sets, keep paper, RAW+JPEG pairing and sidecars | **Defaults**<br>New-photo film, paper, format, spectral upsampling, output tone and brightness matching | **Speed**<br>Preview quality, film/paper previews, 12 MP limit, fast grain and low-memory export |
| <a href="docs/screenshots/readme/settings-upkeep.jpg"><img src="docs/screenshots/readme/settings-upkeep.jpg" width="230" alt="Settings Upkeep page with updates, thumbnail cache and app data controls"></a> | <a href="docs/screenshots/readme/settings-ai-models.jpg"><img src="docs/screenshots/readme/settings-ai-models.jpg" width="230" alt="Settings AI Models page with pinned ONNX downloads for SAM 2.1 and BEN3 models"></a> | |
| **Upkeep**<br>Thumbnail cache and app data controls | **AI Models**<br>Pinned ONNX downloads for SAM 2.1 and BEN3 with SHA-256 checks and licences | |

## Status

Library, culling, Develop, masks and Photos export are present. Retouch is
paused; its legacy sidecar values are removed. Carousel export is in progress. The canonical state
table, kept current from the source, is [STATUS.md](STATUS.md).

The state is source-derived. UI checks run locally in isolated headless Sway; a
build or a test is not a screen pass. The gallery above records one such pass.

### Known gaps

- **Carousel.** The project library, slide formats, the shared photograph crop,
  slides, captions, reordering, image layers, a slide canvas, and all-slide and
  single-slide export exist. A missing image asset stops the export by name.
  The export has no progress, cancel or folder chooser yet. The text-layer
  editor, TikTok safe areas and video slides are not wired. See the
  [tickets](docs/tickets/social-export/README.md).
- **Masks.** Subject, Background, Sky, depth, paint, Heal, Clone and Erase are
  present. Erase needs the optional Retouch engine. It stores its strokes, so
  Export reruns the fill at export size and a small object stays sharp; if the
  engine is gone, Export says so. Subject finds the main person or object with
  an installed segmentation model; a group gives the main subject. Sky is an
  estimate from colour and place: a warm sunset or a white wall can need the
  brush, and it needs no model. Settings › AI Models downloads pinned SAM 2.1
  and BEN3 ONNX weights with SHA-256 checks; Depth Anything and compatible
  segmentation models can also be placed by hand. Select object uses the
  optional SAM 2.1 point, path or box prompt weights; Subject and Background
  use the BEN3 matte. There is no refine brush for a model mask, and depth is
  near, middle and far with no range control and no depth preview. Heal and
  Clone use a nearby-source patch; there is no LaMa inpainting. See
  [ONNX models](docs/onnx-models.md) and the
  [parity notes](docs/specs/linux-feature-parity.md).
- **White balance.** RAW controls include As Shot, Daylight, Tungsten, Flash,
  CAT16, neutral picking, exact Kelvin/tint entry, and WB copy/paste. Camera
  maker-specific preset lists are not exposed. RGB files keep embedded white
  balance and show an explanation in place of RAW controls.
- **Colour density.** The engine carries the fork's cone-space ME deSatch
  density operator ([ME deSatch notice](docs/me-desatch-notice.md)); the Linux
  inspector does not expose its sliders yet.
- **Crop.** Ratios are set before the border, so a crop ratio does not account
  for the selected border.

## Build and run

Build the app and its native image engine:

```sh
./bin/tpl build
```

Run the built app:

```sh
./bin/tpl run
```

Run the app through the canonical launcher:

```sh
./bin/negs
```

Do not launch `app/target/release/Negs` directly: it needs checkout data, the
GPU export bridge, and profile environment supplied by `bin/negs`. The only
packaging here is the Arch PKGBUILD in [`packaging/arch/`](packaging/arch/).
The app needs a working Linux graphics stack. `./bin/tpl doctor` reports the
local tools and build environment.

Check the repository structure:

```sh
./bin/tpl check
```

Structural checks and tests prove compilation and unit behaviour. They do not
prove the screen. The owner opens the app to verify a change.

Optional models are not in the repository:

- Masks: download SAM 2.1 and BEN3 in Settings › AI Models, or put
  `mobile_sam_vit_t.onnx`, `u2net.onnx` or `depth_anything.onnx` where the app
  can find them. See [ONNX models](docs/onnx-models.md).
- Masks › Erase uses optional RapidRetouch runtime. Retouch panel and exports
  stay paused until native processing is ready. See [Retouch](docs/retouch.md).

## Features

### Library

The Library is one window beside Develop. Albums hold folders, folders list
photograph paths, and the files stay where they are. Ratings, flags and edits go
to `.negs` sidecars.

| Feature | How it works |
| --- | --- |
| Albums, folders, import, sets | [Library catalog](docs/codebase/negs-app.md#library-catalog), [catalog model](docs/codebase/negs-library.md#the-catalog) |
| Search, filter chips, mosaic/grid, inspector, selection bar | [negs-library](crates/negs-library/README.md), [Library model](docs/codebase/negs-library.md) |
| Camera, lens and capture-year facets beside the sheet | [Library facets](docs/specs/library-facets.md) |
| Review page and Statistics page | [Library statistics](docs/codebase/negs-app.md#library-statistics), [statistics scope](docs/codebase/negs-library.md#statistics-scope) |
| Ratings, flags, edits in sidecars | [Sidecar format](docs/sidecar-format.md) |
| Culling analysis, verdicts and Cull Settings thresholds | [negs-cull](crates/negs-cull/README.md), [cull port map](docs/codebase/negs-cull.md) |
| Delete to the freedesktop trash | [negs-library](crates/negs-library/README.md) |
| Sample library for the empty Library | [Sample set](app/assets/samples/README.md) |

### Develop

| Feature | How it works |
| --- | --- |
| RAW and JPEG/PNG/TIFF input | [spektrafilm-io](docs/codebase/spektrafilm-io.md) |
| Film → print → scan pipeline | [spektrafilm-core](docs/codebase/spektrafilm-core.md), [engine overview](docs/development.md#engine-overview) |
| Film and paper stocks, film tray | [Add a film stock](docs/adding-film-stocks.md) |
| Colour management, output spaces and the RAW white-balance pad | [Colour management](docs/colour-management.md) |
| Colour shapers: Skin Shaper, Elastic Colour, Hue Shaper, Split Tone | [spektrafilm-core](docs/codebase/spektrafilm-core.md) |
| Output look: Original Tone, AgX · Blender Base, AgX · Referent Hue | [Referent LUT](data/luts/referent/README.md), [Colour management](docs/colour-management.md) |
| Film Expand, crop, guides, straighten, borders, print on sheet | [negs-app](docs/codebase/negs-app.md), [border textures](data/borders/README.md) |
| Masks: subject, background, sky, depth, paint, heal, clone, erase (partial) | [ONNX models](docs/onnx-models.md), [Retouch studio](docs/specs/retouch-studio.md) |
| Retouch tab (paused) | [Retouch](docs/retouch.md) |
| Scopes and overlays | [negs-scopes](crates/negs-scopes/README.md), [scopes in the app](docs/codebase/negs-app.md#scopes-and-overlays) |
| Presets: import, export, apply | [Presets design](docs/presets-design.md) |
| History: named steps, current marker, jump to a step | [Edit history](docs/specs/edit-history.md) |
| Versions, compare, undo and global reset | [negs-app](docs/codebase/negs-app.md) |
| Interactive preview speed | [Fast first preview](docs/specs/preview-develop-speed.md) |

### Export

| Feature | How it works |
| --- | --- |
| Photos mode: Export Studio (Photos → Format → Export), Save Preview, one photograph or a batch, Export LUT and Lightroom handoff | [Exports](docs/codebase/negs-app.md#exports), [export selection](docs/specs/export-selection.md) |
| Shared format controls, social frame tiles and exact finished-frame preview | [Exports](docs/codebase/negs-app.md#exports), [linear export flow](docs/specs/linear-export-flow.md) |
| PNG, JPEG and TIFF; size, colour space and quality | [Colour management](docs/colour-management.md#3-output) |
| Batch journal, preflight and resume | [Exports](docs/codebase/negs-app.md#exports) |
| Carousel mode (in progress) | [Design](docs/social-export-design.md), [spec](docs/specs/social-export.md), [tickets](docs/tickets/social-export/README.md) |

## How the pipeline works

RAW → FlashRaw decode → linear scene → film → print → scan → display or export.

By default, one FlashRaw frame feeds Original, the developed preview and the
export. The `Original ⌄` menu in the status line can show the camera JPEG as
Original; the film engine never sees that JPEG. An interactive preview reads at
most 38% of the source and uses FlashRaw's 2x2 binning; an export reads the full
frame and keeps the full demosaic. Edits stay in `.negs` sidecars; the original
file is never changed.

The system view is in [docs/architecture.md](docs/architecture.md). The engine
details are in [docs/development.md](docs/development.md).

## Project layout

- [`app/`](app/) — GPUI desktop application.
- [`crates/negs-app/`](crates/negs-app/) — toolkit-independent editor, Library,
  export and session model.
- [`crates/negs-library/`](crates/negs-library/) — catalog, selection, sidecars
  and Library rules.
- [`crates/negs-cull/`](crates/negs-cull/) — culling maths, ported from
  OpenPhotoCull.
- [`crates/negs-marks/`](crates/negs-marks/) — hand-drawn marks.
- [`crates/negs-scopes/`](crates/negs-scopes/) — histograms, waveform, parade and
  vectorscope rasters.
- [`crates/spektrafilm-core/`](crates/spektrafilm-core/) — film pipeline and
  export composition.
- [`crates/spektrafilm-io/`](crates/spektrafilm-io/) — RAW, image and metadata
  input and output. FlashRaw develops RAW; rawler reads TIFF/EXIF metadata only.
- [`crates/spektrafilm-native/`](crates/spektrafilm-native/) — the native engine
  the app drives as a helper.
- [`crates/spektrafilm-cli/`](crates/spektrafilm-cli/) — command-line engine
  tool.
- [`retouch-native/`](retouch-native/) — separate AGPL-3.0-only native Retouch
  sidecar (protocol skeleton; Python is still the default).
- [`data/`](data/) — film and paper profiles, borders and LUTs.
- [`docs/`](docs/) — architecture, codebase pages, specs, tickets and decisions.

## Documentation

| Document | Covers |
| --- | --- |
| [STATUS.md](STATUS.md) | The canonical state table |
| [docs/architecture.md](docs/architecture.md) | Crates and data flow |
| [docs/development.md](docs/development.md) | Build, engine, parity and storage |
| [docs/codebase.md](docs/codebase.md) | One page per crate |
| [docs/specs/](docs/specs/) | Feature specs: parity, social export, preview speed, export selection |
| [docs/tickets/](docs/tickets/) | Work queues and their status |
| [docs/adr/](docs/adr/) | Decisions: Linux only, one crop, Carouselbot, two export modes |
| [GLOSSARY.md](GLOSSARY.md) | Terms used across the code and docs |

## Credits and licences

DarkNegs is AGPL-3.0-only. It is a fork of
[Negs](https://github.com/noahhaasis/negs), which is GPL-3.0-only. Files
from upstream stay under GPL-3.0; the combined work is distributed under
AGPL-3.0-only. The GPL-3.0 text is in `LICENSE-GPL-3.0`.

- The film model comes from [spektrafilm](https://github.com/andreavolpato/spektrafilm)
  by Andrea Volpato and its Rust port
  [spektrafilm-rs](https://github.com/turbasvin/spektrafilm-rs) by turbasvin.
- RAW development uses [FlashRaw](https://github.com/ybouane/flashraw) by
  ybouane. TIFF and EXIF metadata use
  [rawler](https://github.com/dnglab/dnglab).
- Culling follows [OpenPhotoCull](https://github.com/zwoodard/OpenPhotoCull) by
  zwoodard (MIT).
- The Carousel workspace design follows Carouselbot (MIT).
- The film border texture comes from
  [film-borders](https://github.com/romnn/film-borders) by romnn (MIT). The 35mm
  stock strip uses a CC BY-SA 4.0 scan; see
  [data/borders/README.md](data/borders/README.md).
- The Referent viewing LUT is by Cullen Kelly Color, embedded with attribution;
  see [data/luts/referent/README.md](data/luts/referent/README.md).
- Masks › Erase can call optional RapidRetouch sidecar (AGPL-3.0-only). It is a
  separate program, not part of this repository. Retouch sliders are paused.
- Film and paper profile data is CC BY-SA 4.0. Spektrafilm, Fotufilm and
  manufacturer-datasheet sources and changes are listed in
  [data/CHANGELOG.txt](data/CHANGELOG.txt) and
  [data/SPEKTRAFILM_LICENSE.txt](data/SPEKTRAFILM_LICENSE.txt).

[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) covers the bundled tools. Other
component licences sit beside their data: [data/FOTUFILM_LICENSE.txt](data/FOTUFILM_LICENSE.txt),
[data/borders/README.md](data/borders/README.md) and
[crates/negs-cull/ATTRIBUTION.md](crates/negs-cull/ATTRIBUTION.md).
