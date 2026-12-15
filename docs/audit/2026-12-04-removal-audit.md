# App audit — 2026-12-04

> **Historical audit.** FlashRaw now develops every RAW; rawler is
> metadata-only.

## Pass 0 — removal surfaces

Run right after the unattended loop was removed. Checked: `make help` lists only the
remaining targets (help, test, lint, format, ci, docs-gate, clean); every shell script parses
(`bash -n`); `ruff check scripts tools`; `cclint --type context` on `AGENTS.md` and
`CLAUDE.md`; no instruction file or Makefile target still names the removed launcher, headless
driver or launchd host.

Findings, all filed and drained:

- **#95** the cost script sourced a removed `agent.config` and lost its cap: now reads
  `AGENT_MAX_DAILY_USD` only and says so when unset.
- **#96** `.claude/commands/review-prs.md` pointed three times at the removed
  `docs/unattended-rules.md`: references replaced with the surviving checks and label rules.
- **#97** `STATUS.md` still advertised a working loop: the row now says removed.

Historical plan files that mention the removed driver stay as records.

## Pass 1 — core conversion and pipeline

Read `convert.rs`, the convert entry points in `pipeline.rs` and the convert params in
`params.rs`; ran the crate's library tests.

**#100 — a broken calibration string silently became the identity matrix.** `FilmConverter::new`
parsed `film_render.convert.calibration` with a lenient parser whose own test asserted
`"a b c"` → identity, so a typo converted with no calibration and no error. Shipped presets are
all valid (a scan of `data/**/*.json` found 2 calibration strings, 0 invalid). Fixed in
`16bbc87c`: a strict parse in `FilmConverter::new` returns an error naming the field, with a
unit test that a broken string is rejected. The lenient public parser keeps its documented
identity fallback.

Checked, no finding:

- `parse_calibration_matrix` itself behaves as documented (nine finite numbers, else identity).
- `sample_base_rgb` clamps the percentile and falls back to all finite pixels when none clear
  the threshold; an empty or all-NaN frame yields zero rather than a panic.
- `convert_image` converts in parallel chunks and allocates nothing per pixel.
- `density_range` falls back to 3.0 when a film's curves are flat instead of dividing by zero.
- The NaN saturation in `forward_jac` keeps the solve finite instead of propagating NaN.

Verification: `cargo test -p spektrafilm-core --lib --target x86_64-apple-darwin
--target-dir target/macos-app` — 167 passed, 0 failed, 1 ignored, including the new test.

## Areas still to audit

Film edge, tiling and tiled export; IO, metadata and CLI; web workspace and native helper;
SwiftUI library and editor; docs, guidance, tests and fixtures.

## Pass 2 — film edge, tiling and tiled export

Read `film_edge.rs`, the tile planner and copy paths in `tiled_export.rs`, and the crop
helpers in `spektrafilm-io/src/crop.rs`; ran the tiled-export integration suite.

**#101 — tiled export is no longer byte-identical across tile grids.** The suite failed 3 of
4 tests: CPU fallback max difference 12/255 between a 6-tile and a 4-tile grid (215,764 pixels
differ), GPU tiled vs whole-frame max difference 6 (158,715 pixels differ), and the finished
JPEG file differs. A single-tile grid is the whole frame, so the difference is tile-dependent
state, not the decode. Filed with the exact command, outputs and the next diagnostic step.

Checked, no finding:

- `TileGrid::plan` keeps every padded tile inside the frame on the paths read, including the
  chroma-alignment padding; `align` is only > 1 when chroma denoise is on, and its halo is at
  least `3 × factor`, so the alignment offset stays inside the padded window.
- The RGB8/RGB16 crop helpers' `debug_assert` on a straightened crop is unreachable from the
  export: `fast_rgb8` and the 16-bit path both require `!straightened`, and the straightening
  path is separate.
- `Crop::pixels` keeps at least one pixel and clamps to the frame; `Crop::validate` rejects a
  non-finite or over-45° crop.
- `film_edge::find` returns an empty result for frames under 8 px instead of dividing by zero,
  and downsamples or enlarges to the fixed analysis grid.

Verification: the suite command above, plus the crate library suite (167 passed, 1 ignored).

## Pass 3 — IO, metadata and the CLI

Read `metadata.rs`, `save.rs::carried`, the gain-map entry points and the CLI's flags and
policy parsing; ran `cargo test -p spektrafilm-io --lib` (152 passed, 0 failed, 8 ignored) and
`cargo test -p spektrafilm-cli` (all suites pass).

Checked, no finding:

- One place applies the policy: `carried()` returns `None` when copying is off, otherwise
  `metadata.under(policy)`; JPEG, PNG and TIFF saves all go through it, including the tiled
  export path and the app's `save_options.metadata_policy`.
- `NoLocation` drops the GPS IFD only; `EXTRA_EXIF_TAGS` carries no position tags, so the
  policy cannot leave a location behind through the extra map.
- Orientation is forced to 1 and ColourSpace dropped when writing EXIF, matching the loader
  baking rotation into pixels; maker notes are dropped rather than moved.
- Reading is panic-safe at every entry point (`read_metadata`, `read_metadata_bytes`,
  `read_exif_blob`) and supports RAW, TIFF, JPEG, PNG and WebP.
- CLI `--metadata` accepts exactly preserve, no-location or strip, and `--no-metadata` maps to
  strip; `--bit-depth` is limited to 8/16, so its parser cannot panic.
- Gain maps are applied on the rawler and Apple paths; when LibRaw decodes instead, none are
  read, which matches that fallback's existing behaviour rather than a new gap.

## Credential sweep (not app behaviour)

Checked before a push: all tracked text files, 39,518 ignored working-tree files, and 8,354
text blobs reachable from every ref, for private-key headers, cloud/API token shapes,
JWT shapes and `token`/`secret`/`password` assignments. Real hits: none. The only local
credential file is `.agent-home/.config/manicode/credentials.json`, which is ignored and
untracked; the rest of the hits were Vale phrase lists and the Swift `"Bearer \(apiKey)"`
header. Origin's URL carries no embedded credential.

## Pass 4 — SwiftUI app

Read the macOS sources and the screen-audit guidance, built the Intel debug app, and checked
the preview contract and the visible label set.

Findings, drained:

- **Mixed spelling in visible labels.** The inspector tab, section title, help groups, film
  and paper types, reset-group checkboxes, undo action names and border colour wells mixed
  "Color" with the app's otherwise British "Colour". Display names now say "Colour"; persisted
  enum raw values (`"Color"`, `"Scan & Color"`) are untouched so stored preferences and tab
  order still load. Reset groups gained a `title` for the visible name.
- **Build warnings.** `swift build` produced 14 "using '_' to ignore the result of a
  Void-returning function is redundant" warnings from two `LibraryWorkspaceView` calls; both
  removed, build now has 0 warnings.

Checked, no finding:

- `EditorModel.rawPreviewScale` is the single clamp: `min(0.38, 2048 / shortEdge)` (or 0.27
  before dimensions are known), and both call sites go through it. Requested scale can only
  lower it.
- The remaining `fatalError("init(coder:) is not supported")` calls are AppKit Programmatic
  view initialisers, not user paths.
- `metadataPolicy` is persisted, defaults to no-location, and reaches both the save command
  and the exporter's `--metadata`.

Not verified: the visual result. No current screenshots exist and the agent does not drive
the app; the owner needs to look at the tab, inspector sections and reset sheet.
