# DarkNegs

DarkNegs is a Linux desktop photo editor. It develops camera RAW files with
[FlashRaw](https://github.com/ybouane/flashraw), then renders them through a
spectral film, print and scan model. Edits live beside your photographs. The app
runs on your machine: it has no account, no cloud service and no telemetry.

The application builds as `Negs` from [`app/`](app/). Linux is the only supported
desktop target. The macOS, Windows, Android and web apps are gone from this
fork. See [ADR-0001](docs/adr/0001-linux-only-desktop.md).

## Status

Library, culling, Develop and Photos export are present in this checkout.
Carousel export is in progress. The canonical state table, kept current from the
source, is [STATUS.md](STATUS.md).

The state is source-derived. The owner checks the screen; a build or a test is
not a screen pass.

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
  engine is gone, Export says so. Subject finds the main
  person or object with the installed segmentation model; a group gives the
  main subject. A separate People button would make the same mask, so there is
  one control. Sky is an estimate from colour and place: a warm sunset or a
  white wall can need the brush, and it needs no model. There is no refine
  brush for a model mask, and depth is near, middle and far with no range
  control and no depth preview. The ONNX models are installed by hand. See
  [ONNX models](docs/onnx-models.md) and the
  [parity notes](docs/specs/linux-feature-parity.md).
- **White balance.** The pad sets temperature and tint; **Pick** reads a
  neutral patch from the RAW. There is no camera-preset row.
- **Export.** The card shows the settings and saves the current preview. It does
  not show a finished-frame preview with the border and crop.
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

The binary is `app/target/release/Negs`. Run it from the checkout; the only
packaging here is the Arch PKGBUILD in [`packaging/arch/`](packaging/arch/). The
app needs a working Linux graphics stack. `./bin/tpl doctor` reports the local
tools and build environment.

Check the repository structure:

```sh
./bin/tpl check
```

Structural checks and tests prove compilation and unit behaviour. They do not
prove the screen. The owner opens the app to verify a change.

Optional models are not in the repository:

- Masks: put `mobile_sam_vit_t.onnx` or `u2net.onnx` and `depth_anything.onnx`
  where the app can find them. See [ONNX models](docs/onnx-models.md).
- Retouch: run [`scripts/setup_retouch.sh`](scripts/setup_retouch.sh). It
  installs the RapidRetouch sidecar and its four models. See
  [Retouch](docs/retouch.md).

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
| Culling analysis and verdicts | [negs-cull](crates/negs-cull/README.md), [cull port map](docs/codebase/negs-cull.md) |
| Delete to the freedesktop trash | [negs-library](crates/negs-library/README.md) |
| Sample library for the empty Library | [Sample set](app/assets/samples/README.md) |

### Develop

| Feature | How it works |
| --- | --- |
| RAW and JPEG/PNG/TIFF input | [spektrafilm-io](docs/codebase/spektrafilm-io.md) |
| Film → print → scan pipeline | [spektrafilm-core](docs/codebase/spektrafilm-core.md), [engine overview](docs/development.md#engine-overview) |
| Film and paper stocks, film tray | [Add a film stock](docs/adding-film-stocks.md) |
| Colour management, output spaces and the RAW white-balance pad | [Colour management](docs/colour-management.md) |
| Output look: Original Tone, AgX · Blender Base, AgX · Referent Hue | [Referent LUT](data/luts/referent/README.md), [Colour management](docs/colour-management.md) |
| Crop, guides, straighten, borders, print on sheet | [negs-app](docs/codebase/negs-app.md), [border textures](data/borders/README.md) |
| Masks: subject, background, sky, depth, paint, heal, clone, erase (partial) | [ONNX models](docs/onnx-models.md), [Retouch studio](docs/specs/retouch-studio.md) |
| Retouch tab (optional RapidRetouch sidecar) | [Retouch](docs/retouch.md) |
| Scopes and overlays | [negs-scopes](crates/negs-scopes/README.md), [scopes in the app](docs/codebase/negs-app.md#scopes-and-overlays) |
| Presets: import, export, apply | [Presets design](docs/presets-design.md) |
| History: named steps, current marker, jump to a step | [Edit history](docs/specs/edit-history.md) |
| Versions, compare, undo and global reset | [negs-app](docs/codebase/negs-app.md) |
| Interactive preview speed | [Fast first preview](docs/specs/preview-develop-speed.md) |

### Export

| Feature | How it works |
| --- | --- |
| Photos mode: Save Preview, one photograph, Export All, Export LUT and Lightroom handoff | [Exports](docs/codebase/negs-app.md#exports), [export selection](docs/specs/export-selection.md) |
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
- Retouch drives the optional RapidRetouch sidecar (AGPL-3.0-only). It is a
  separate program, not part of this repository.
- Film and paper profile data is CC BY-SA 4.0. Spektrafilm, Fotufilm and
  manufacturer-datasheet sources and changes are listed in
  [data/CHANGELOG.txt](data/CHANGELOG.txt) and
  [data/SPEKTRAFILM_LICENSE.txt](data/SPEKTRAFILM_LICENSE.txt).

[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) covers the bundled tools. Other
component licences sit beside their data: [data/FOTUFILM_LICENSE.txt](data/FOTUFILM_LICENSE.txt),
[data/borders/README.md](data/borders/README.md) and
[crates/negs-cull/ATTRIBUTION.md](crates/negs-cull/ATTRIBUTION.md).
