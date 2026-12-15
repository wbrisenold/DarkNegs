# RapidRAW export parity

Research and implementation spec for replacing Negs' export with a behavioural
clone of RapidRAW's, in Negs' own presentation and theme.

## Provenance

| | |
|---|---|
| Upstream | `https://github.com/CyberTimon/RapidRAW` |
| Licence | AGPL-3.0 |
| Revision read | `7a8b5d0d0928935cdbe92e2d707bd768d11eb15d` (`main`, committed 2026-12-05) |
| Method | Shallow clone to `/tmp/rapidraw-src`, read the export sources and the panel |

Everything below is read from that revision, not from the documentation site
or the release notes. Where a claim comes from a specific file it is cited
inline as `path:line`.

### Licence gate

RapidRAW is **AGPL-3.0**, and Negs is now **AGPL-3.0-only**, so its export
sources can be used under AGPL-3.0 when its source-disclosure and notice
terms are met. This spec still describes
**behavioural** parity: the same controls, defaults, maths, file outputs and
edge-case decisions, written independently in this repo's crates and SwiftUI.
A user who knows RapidRAW's export must not be able to tell the difference in
results or in what the panel offers; the code is not the same code. Keeping
the reimplementation independent keeps the provenance clear.

The UI is likewise reimplemented with Negs' ink-and-paper controls. Layout,
section order, labels, defaults and conditional visibility are the parity
surface; colours, fonts, sliders and toggles stay Negs'.

## What export is in RapidRAW

Export is a persistent **side panel** (`Panel.Export`), not a save dialog. It
is docked in a side panel stack — by default `leftTop`, alongside Metadata and
Folder Tree (`src/store/useUIStore.ts:120-190`), despite the
`components/panel/right/` path — rendered at `src/App.tsx:865-878`, also
available as a standalone panel in the Library, and reached through the
`toggle_export` panel action (`src/hooks/useKeyboardShortcuts.ts:443-449`),
which is also on the image context menu (`src/hooks/useAppContextMenus.ts:919`).
All settings live in the panel; the native file picker is used only to choose
the destination (a file for one image, a folder for many).

This is the biggest structural difference from Negs today, where the format,
bit depth, colour space, quality, size and engine live inside the
`NSSavePanel` accessory view (`FormatPicker` in `EditorModel.swift:9618+`).
Parity therefore means building a real export panel and reducing the native
panel to a destination picker.

## Panel layout, top to bottom

Order and conditional visibility are taken from
`src/components/panel/right/ExportPanel.tsx`. A section is omitted when its
condition fails, not disabled.

1. **Header** — "Export".
2. **Export presets** — dropdown + new/overwrite/delete.
3. **Format** — format dropdown; quality slider for JPEG/WebP/JXL; TIFF bit
   depth dropdown for TIFF.
4. **Destination** — dropdown: Custom folder / Original image folder
   (+ Subfolder field) / Immich (only when configured; out of scope here).
5. **File Naming** — template text field + variable token buttons.
6. **Image Sizing** — Add Border (+ basis, left/right %, top/bottom %, colour);
   Pad to Aspect Ratio (+ ratio, background colour); Resize to Fit (+ mode,
   pixels, Don't Enlarge).
7. **Metadata** — Save with Metadata; Remove GPS Data (nested).
8. **Watermark** — Add Watermark; source Image/Text; text/font/weight/colour
   or image picker; preview with draggable placement; Size, Margin, Opacity;
   Reset Placement.
9. **Advanced** (collapsible, starts closed) — HDR output + headroom; colour
   space; If file exists; Preserve Folder Structure; Set File Timestamps from
   EXIF Capture Date; Also export the original (+ Apply crop, Keep exposure);
   Export masks as separate files; Resolution (DPI).
10. **Footer** — estimated size line, then the single full-width Export
    button that turns into progress and then Cancel.

Sections 4–9 and the size estimate are hidden when nothing is selected, which
shows "No image selected for export." instead.

## Settings model and defaults

The complete model is `ExportSettings` in
`src-tauri/src/export/settings.rs:93-130`; the UI defaults are in
`src/hooks/useExportSettings.ts:46-78`.

| Field | Default | Notes |
|---|---|---|
| format | `jpeg` | see Formats |
| `jpegQuality` | 90 | 1–100 |
| `tiffBitDepth` | 16 | 8 or 16 |
| `colorSpace` | sRGB | Display P3, Adobe RGB, ProPhoto RGB, Rec. 2020 |
| `hdr` | off | JPEG and JXL only |
| `hdrHeadroom` | 2 EV | 1–4, step 0.1 |
| `dpi` | 96 | 1–65535; JPEG/PNG/TIFF only |
| `filenameTemplate` | `{original_filename}_edited` | see Naming |
| `resize` | off | long edge, 2048, don't enlarge on |
| `border` | off | longest edge, 2% / 2%, `#ffffff` |
| `pad` | off | 1:1, `#ffffff` |
| `keepMetadata` | on | |
| `stripGps` | on | nested under metadata |
| `preserveTimestamps` | off | |
| `preserveFolders` | off | custom folder only |
| `exportMasks` | off | |
| `exportOriginal` | off | crop on, keep exposure off |
| `onConflict` | Keep both (`_1`, `_2`) | see Conflicts |
| `watermark` | off | see Watermark |
| destination | custom folder | |

Last-used settings persist as a hidden preset with id `__last_used__`
(`src/hooks/useExportSettings.ts:23-39`, `src/types/export.ts:74`), written
through the app settings after a 500 ms debounce, and carry
`lastExportPath`. Every visible control is restored from it on launch.

## Formats

`src/types/export.ts:3-21`, `src-tauri/src/export/encode.rs:196-328`.

| Format | Extension | Settings | Colour space | HDR |
|---|---|---|---|---|
| JPEG | `jpg`, `jpeg` | quality 1–100 | yes | gain map |
| PNG | `png` | none exposed | yes | no |
| TIFF | `tiff` | 8 or 16 bit | yes | no |
| WebP | `webp` | quality 1–100 | yes | no |
| JPEG XL | `jxl` | quality 1–100, 100 = lossless | yes, hidden when HDR | PQ, Rec. 2020 |
| AVIF | `avif` | none (encoder default) | no | no |
| CUBE LUT | `cube` | — | — | — |

- The quality label becomes "Quality (Lossless)" for JXL at 100 with HDR off
  (`ExportPanel.tsx:764-767`).
- The colour space dropdown appears for JPEG/PNG/TIFF/WebP/JXL and is hidden
  for AVIF and CUBE; with JXL+HDR it is forced to Rec. 2020
  (`settings.rs:151-159`, `ExportPanel.tsx:1042-1055`).
- TIFF defaults to 16-bit; the encoder writes metadata and ICC in one pass
  (`encode.rs:307-319`).
- PNG is 8-bit unless the pipeline hands it float samples, in which case it is
  written as 16-bit (`encode.rs:287-305`).
- JPEG gets its ICC profile and, when set, JFIF density from DPI
  (`encode.rs:272-285`). PNG gets DPI as a `pHYs` chunk
  (`encode.rs:330-337`).
- WebP and JXL get ICC chunks patched in after encoding
  (`encode.rs:263-271`, `822-878` in `export_metadata.rs`).
- Writing is a byte buffer first, then one `fs::write`, so a failed encode
  never leaves a partial file (`encode.rs:41-117`).

## Destination

`ExportPanel.tsx:456-527`, `mod.rs:441-489`.

- **Custom folder** — one image, not preserving folders: the native save
  dialog opens with the template-generated name and every format as a filter;
  the resolved path is written exactly there and the default conflict becomes
  Overwrite. Many images or preserve-folders: a folder chooser titled
  "Select Folder to Export N Image(s)", reopening at the last export folder.
- **Original image folder** — writes beside the source; Subfolder is appended
  (`final`, `WebP`, …), leading slashes trimmed, created if missing. Naming
  collisions are resolved as usual.
- **Preserve Folder Structure** — recreates each source's path relative to the
  library root inside the destination, using the longest matching root and
  rejecting `..` components (`mod.rs:1151-1211`).

## File naming

`src/types/export.ts:23-40`,
`src-tauri/src/library/file_ops.rs:1010-1044`.

Template tokens, replaced literally:

| Token | Value |
|---|---|
| `{original_filename}` | source stem |
| `{original_filename_number}` | the trailing digit run of the stem |
| `{sequence}` | 1-based index, zero-padded to the width of the total count |
| `{YYYY}` `{MM}` `{DD}` | EXIF capture date, local time |
| `{hh}` `{mm}` `{ss}` | EXIF capture time, local time |

- The variable buttons insert the token **at the caret**, not at the end.
- Virtual copies get `_VC01`, `_VC02`, … appended (`mod.rs:974-993`).
- No sanitising beyond the filesystem; the name is a stem only.

### Conflicts

`src/types/export.ts:76-81`, `mod.rs:493-558`.

| Choice | Label | Behaviour |
|---|---|---|
| `createUnique` (default) | Keep both (`_1`, `_2`) | first free `stem_1.ext`, `stem_2.ext`, … |
| `overwrite` | Overwrite | write over |
| `overwriteIfChanged` | Overwrite if changed | skip when the content fingerprint matches the record |
| `skip` | Skip | count as skipped, no render |

Uniqueness is also enforced within the batch, through a turnstile so the
numbering is deterministic even with parallel workers (`mod.rs:226-251`,
`501-533`). Duplicate names inside one batch get `_1`, `_2` rather than
overwriting.

`overwriteIfChanged` uses a blake3 fingerprint over app version, source path,
decode fingerprint, render options, output format, every export setting except
the conflict mode, the watermark image's size+mtime, and the canonicalised
adjustments JSON. Records live in `export_records.json` in app data and are
pruned to files that still exist (`export/records.rs:37-130`).

## Geometry: border, pad, resize

`src-tauri/src/export/geometry.rs`.

The order is fixed and matters: **border thickness → canvas → pad → resize**.

1. Border thickness is computed from the **source** pixels:
   `border = round(basis × percent / 100)` for each axis. Basis is the longest
   edge, the shortest edge, or each respective edge. Both zero, or a resulting
   canvas over 65535 px, silently disables the border
   (`geometry.rs:152-202`).
2. The canvas is source + 2 × border on each axis.
3. Pad compares the canvas ratio with the target ratio; a difference below
   0.001 is a no-op. The shorter axis is extended to reach the ratio, never
   cropped, clamped at 65535 (`geometry.rs:121-150`).
4. Resize fits the **canvas** (border and pad included), not the photo:
   long edge, short edge, width or height; `dontEnlarge` returns the source
   size unchanged when the requested value is not exceeded
   (`geometry.rs:37-69`).
5. The photo is scaled proportionally into the canvas, centred; border strips
   are scaled by the same factor and drawn around it; pad colour fills the
   rest (`geometry.rs:242-275`, `333-401`).
6. Resampling is Lanczos3. Float images are normalised around their peak
   before resizing and restored after, so HDR highlights are not clipped
   (`geometry.rs:463-481`).
7. Colours from the panel are sRGB hex; they are converted into the output
   colour space before filling (`geometry.rs:86-92`).
8. Per cent is allowed 0–100 for borders; pad ratios are positive reals up to
   1000. Invalid values block the Export button and show an inline error
   (`ExportPanel.tsx:89-99`, `855-859`, `893-897`).

## Watermark

`src-tauri/src/export/watermark.rs`, `src/utils/watermark.ts`,
`src/components/panel/right/WatermarkSection.tsx`.

- Off by default. Source is an image or text; text has font, weight and colour
  (`#ffffff`).
- Placement is an anchor out of nine (default bottom-right), a scale, and X/Y
  offsets, all percentages of the **short side** of the final canvas.
- Size: watermark width = `shortSide × scale / 100`; default 10%, range 1–100.
- Offsets: `shortSide × offset / 100`; default 5% each.
- Anchor maths: start = offset, centre = (extent − size)/2 + offset,
  end = extent − size − offset, floored to whole pixels
  (`watermark.rs:154-184`).
- Margin is a convenience that sets both non-centred offsets; default 5%,
  max 25%.
- The preview is the real export frame (photo + border + pad) with the
  watermark draggable, corner handles to resize, 8 px snapping to edges,
  margin and centre lines, arrow-key nudging, and Reset Placement.
- Opacity 0–100%, default 75, applied to the alpha channel at the canvas bit
  depth (8, 16 or float).
- Drawn after geometry, before encoding, so the watermark sits over the border
  and pad (`geometry.rs:545-556`).
- Prepared watermarks are cached per size/colour space/opacity/depth, four at
  most (`watermark.rs:244-267`).

## Metadata

`src-tauri/src/metadata/export_metadata.rs`.

- "Save with Metadata" on: full EXIF is copied from the source, including
  camera, lens, exposure and (unless removed) GPS. RAW sources are re-read for
  GPS (`export_metadata.rs:340-590`).
- "Remove GPS Data" on by default; removes the GPS IFD and GPS tags from XMP.
- XMP is merged, not replaced: the export packet sets `xmp:Rating`,
  `xmp:Label` and `dc:subject` keywords from the sidecar, merges tags already
  in the source, and drops `crs:` develop settings so Lightroom does not
  reinterpret the file (`export_metadata.rs:595-776`).
- `xmp:Rating` carries stars and −1 for a reject; unrated writes nothing.
- DPI is written as JFIF density (JPEG), `pHYs` (PNG) and X/Y resolution
  (TIFF).
- "Set File Timestamps from EXIF Capture Date" sets both atime and mtime to
  the capture instant, leaving them alone when the date is unusable
  (`encode.rs:21-39`).

## HDR

`settings.rs:136-189`, `encode.rs:163-194`, `export/gain_map.rs`.

- JPEG HDR is a normal SDR JPEG plus a gain map (ISO 21496-1 / MPF
  `urn:iso:std:iso:ts:21496:-1`), so ordinary viewers show the photo and HDR
  screens show the glow. It requires a second float render at the requested
  headroom.
- JXL HDR is a true PQ / Rec. 2020 float file with an intensity target, lossy
  only.
- Headroom 1–4 EV (default 2) is the extra highlight range rendered above
  reference white.

This is the largest single piece of work and is separable from the rest: it
needs a second render pass plus a JPEG container rewrite.

## Export presets

`src/components/panel/right/ExportPresetsList.tsx`,
`src/hooks/useExportSettings.ts:80-114`.

- Dropdown lists the saved presets; placeholder when none.
- "+" asks for a name, then saves **every** field including watermark,
  destination, subfolder and conflict mode.
- With a preset selected: save (overwrite, tick for 1.5 s) and delete.
- Applying a preset sets the whole panel; no merging.
- No built-in presets for photos.
- The last-used preset is auto-maintained and is excluded from the list.

## The export engine

`src-tauri/src/export/mod.rs`, `export/tasks.rs`.

- One image runs on one thread; batches run
  `clamp(available cores, 1, 4)` or the user's 1–8 (`mod.rs:323-353`).
- Memory is budgeted before decoding: `pixels × (48 for RAW, 40 otherwise +
  6 × masks + encoder bytes)` with 90/170 bytes for light/lossy JXL, scaled by
  the upscale factor squared; 4 GiB fallback. Export waits for a reservation
  instead of failing (`tasks.rs:8-38`, `mod.rs:677-698`).
- Cancellation is a shared atomic; every stage checks it, a second Cancel is
  idempotent, and only one export can run at a time (`tasks.rs:40-140`).
- Progress is `{current, total, path}` per finished image; completion reports
  `{exported, skipped}`; one image reports its error text, a batch reports
  "N of M exports failed" (`mod.rs:886-935`).
- Skip and overwrite-if-changed are decided before the render, so skipped
  images cost nothing (`mod.rs:556-629`).
- Per-image failures never abort the batch.

## Size estimate

`export/size_estimate.rs`, `ExportPanel.tsx:273-440`, `1156-1169`.

- Debounced 500 ms, only while the panel is active, recomputed when the
  selection or the adjustments change.
- Renders the first selected image at 1920 px through the real pipeline
  (masks, LUT, resize geometry), encodes it, and scales the byte count by the
  output/sample area ratio. Returns nothing when it cannot sample.
- Shown as "Estimated file size: ~X"; for several images, "Estimated total
  size: ~X (~Y avg)".
- CUBE reports 1.05 MB per image without sampling.

## Extra outputs

- **Also export the original** — a second file next to the first, named
  `stem_original.ext`, with all adjustments dropped except crop (toggle) and
  exposure (toggle) (`export/original.rs:28-52`).
- **Export masks as separate files** — for each mask, the masked image as
  `stem_mask_N_image.ext` and the alpha as `stem_mask_N_alpha.png`
  (`export/masks.rs:160-175`). The main export then renders with masks
  removed (`mod.rs:751-756`).

## Footer button states

`src/components/ui/ExportButton.tsx`.

| State | Label |
|---|---|
| idle | "Export Image" / "Export N Images" ("LUT" for cube) |
| exporting | spinner, "Exporting… (3/12)"; hover shows "Cancel Export" |
| cancelling | "Cancelling export…" |
| success | "Export successful!", or "N exported, M skipped" |
| all skipped | same, warning colour |
| error | the error text, or "Export failed" |
| cancelled | "Export cancelled" |

Progress is drawn as a fill behind the label for batches.

## Implementing this in Negs

### What is replaced

The request is to remove our export rather than extend it. Deleted outright:

- `FormatPicker`, `SaveSettings`, `ExportSize` and the whole `NSSavePanel`
  accessory view in `macos/Sources/NegsApp/EditorModel.swift`
  (`9424-9816`) and its call sites (`8297-8700`).
- The batch options/rows/naming model in `BatchExport.swift` that duplicates
  RapidRAW concepts (`BatchOptions`, `BatchRows`, `BatchNaming`,
  `BatchExisting`), and `Lightroom.swift`'s export-facing sizing if it only
  existed to feed the old panel.

Kept because they are Negs behaviour a RapidRAW user never sees, and losing
them would remove working function — **confirm before deleting**:

- `BatchJournal` resume + `BatchRun` progress popover (restyled, same model).
- Engine choice (Reference/Fast) and CPU fallback messaging.
- Rating embedding (`ExportRating`), camera-brightness match, Lightroom
  handoff, serial-grain low-memory mode.
- The 35 mm border and Image Size features, which are film-development
  concepts and must not be confused with export Border/Resize.

### Rust

All file writing and maths belongs in `spektrafilm-io` (it already owns
`save.rs`, ICC, metadata), following the module split RapidRAW uses:

```text
crates/spektrafilm-io/src/export/
  settings.rs   settings + presets (serde, defaults, validation)
  naming.rs     template tokens, sequence padding, _VC, conflict numbering
  geometry.rs   border, pad, resize, canvas placement
  watermark.rs  anchor math, image/text compositing, cache
  encode.rs     jpeg/png/tiff/webp/jxl/avif/cube
  metadata.rs   EXIF copy, GPS strip, XMP merge, DPI, timestamps
  records.rs    blake3 fingerprints for overwrite-if-changed
  estimate.rs   sampled size estimate
```

- `image` is currently built with only `tiff`, `png`, `jpeg`
  (`Cargo.toml:39`). WebP, JXL and AVIF need feature flags or dedicated
  crates; JXL needs the lossless/PQ path, so budget for `jxl-encoder`-class
  work, not just a feature toggle.
- The colour-space list must gain Rec. 2020 (and PQ) to match the five
  offered spaces; `spektrafilm-math::colorspace` already models the four SDR
  spaces used today.
- Geometry and watermark must work with the **tiled** export path
  (`crates/spektrafilm-core/src/tiled_export.rs`), not only full-frame: compute
  canvas geometry first, render each tile into its canvas offset, paint solid
  border/pad per tile, and clip the watermark to the tile. A full-frame-only
  implementation would regress the 24–60 MP memory contract in `AGENTS.md`.
- The batch loop, naming and conflict resolution can stay in Swift (they need
  the filesystem and the library model), provided the `_1` numbering and the
  fingerprint check move behind one Rust call so they cannot drift.

### SwiftUI

- A real Export panel (or sheet with the same section structure) using
  `Theme.panel`/`Theme.paper`/`Theme.line`/`Theme.accent`, `InkSlider`,
  existing toggles, `ControlHelp` tooltips and the existing colour well.
- Section order, labels, defaults and conditional hiding exactly as above.
  Density should match the RapidRAW panel: one column, section headings, nested
  groups indented behind a thin rule (already the pattern in
  `Inspector.swift`).
- The native save panel keeps only the destination and name.
- Watermark placement needs an interactive overlay on the preview with the
  same snapping rules, not a numeric-only panel.
- Export presets are separate from film presets; store them under
  `negs.export.*` and label them "Export Presets" to avoid collision.
- The footer is one full-width button with the five states above.

## Behaviour that must match, exactly

These are the details that reveal a clone as fake if missed:

1. Border percentages are relative to the source, before any resize.
2. Resize fits the bordered/padded canvas, so a 2048 long edge includes the
   border.
3. Pad expands the shorter side only, and does nothing within 0.001 of the
   target ratio.
4. `dontEnlarge` compares the requested edge against the current one and
   returns the image untouched.
5. Quality 100 on JXL is lossless; quality 100 on JPEG is not.
6. Selecting JPEG+HDR changes the button to a gain-map encode, not a PQ file.
7. The sequence token is padded to the width of the image count, not fixed.
8. `{original_filename_number}` is only the trailing digits of the stem.
9. Conflicts number `_1`, `_2` from one, not `_2` from two.
10. Skipped images leave no file and no render.
11. GPS is removed by default; metadata is kept by default.
12. Timestamps are left alone by default.
13. Text watermark size is a share of the short side of the final canvas.
14. Watermark opacity is baked into alpha, so a 16-bit TIFF keeps it.
15. The estimate appears only after a pause, and is absent when unsampleable.

## Verification

Because "a user should not be able to tell the difference", acceptance is
comparative. Use the same source, settings and destination in both apps:

1. One image, all formats: dimensions, bit depth, ICC, quality and metadata
   match within codec tolerance.
2. Border at 2% longest edge plus 16:9 pad plus 2048 long edge: identical
   canvas size and border thickness.
3. `dontEnlarge` at 4096 on a 3000 px image: unchanged.
4. Template `{original_filename}_{YYYY}{MM}{DD}_{sequence}` on a 12-image
   batch: identical names and ordering.
5. Two images forced to the same name: `_1` and `_2`.
6. Skip/overwrite/overwrite-if-changed: same file set and same skip counts;
   re-exporting unchanged images skips all of them.
7. Watermark at bottom-right, 10%, 5%, 75%: same position and size to the
   pixel at one canvas size.
8. GPS present in the source: absent by default, present when the toggle is
   off.
9. Cancel mid-batch: finished files present, no partial files, counts match.
10. Size estimate within 20% of the real file on the same image.
11. RapidRAW-only formats (JXL lossless, HDR gain map) open in the same
    viewers and show the same HDR behaviour.

## Open decisions

1. **Immich** — RapidRAW's third destination. Out of scope unless Negs gains
   an Immich integration; the dropdown must then match.
2. **HDR** — ship in the first pass (with gain map and PQ JXL) or land the
   panel with HDR hidden until the container work is done? Hiding one control
   is a visible difference.
3. **AVIF** — RapidRAW exposes no quality setting for it; keeping that is
   faithful but looks like a bug next to the other formats.
4. **Negs extras** — the keep/drop list above needs a yes before
   `BatchExport.swift` is rewritten, since removing the journal and Engine
   choice is a behaviour regression no RapidRAW user would notice.
5. **Panel vs sheet** — RapidRAW's export is always docked. A dedicated sheet
   preserves Negs' single-window editing flow but is a different shape; a
   docked panel is closer to 1:1.
