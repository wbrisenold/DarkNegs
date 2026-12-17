# README gallery capture in isolated Sway

Date: 2026-12-17. Scope: README showcase screenshots from the built Linux
release app `app/target/release/Negs` in the current working tree. No product
source files were changed for this capture. `README.md`, `STATUS.md` (removed
the stale finished-frame-preview gap row), `docs/audits/` and the curated
`docs/screenshots/readme/` images were updated.

## Session

- Compositor: `tidynest/headless-wayland-harness` commit
  `0096b1bc9178d3f74b17c8a69f3ff4f01980cacf`, cloned to
  `/tmp/negs-readme-harness`. Isolated headless Sway compositor with virtual
  pointer and keyboard (`seat-caps=3`).
- Local test-only harness patch: the temp clone's `src/vp.c` scroll command also
  emits `zwlr_virtual_pointer_v1_axis_discrete`; `gpui_platform_linux` ignores
  continuous wheel-axis events when the axis source is wheel. `build/vp` was
  rebuilt in the temp clone. No harness or product commit was made.
- Renderer: `WLR_RENDERER=gles2`; output 1600×1000.
- Isolation: `XDG_RUNTIME_DIR=/tmp/negs-readme-session/run`,
  `HOME=/tmp/negs-readme-session/home`,
  `NEGS_PROFILE_DIR=/tmp/negs-readme-session/profile`, isolated XDG
  config/cache/data/state directories, and session-local copies of the
  repository samples.
- Fixture: the four bundled samples copied from `app/assets/samples/` to
  `/tmp/negs-readme-session/photos/`: `Lemons and Jug.jpg`, `Morning Coast.jpg`,
  `Rain at Dusk.jpg`, `Window Portrait.jpg`. Original samples were not changed.
- Input: `hgui` virtual pointer and `wtype` modifier keys on the sandbox
  `WAYLAND_DISPLAY`. No host desktop input or focus was used.
- Session edits stayed in the temp folder's sidecars: ratings and flags on the
  four samples, cull analysis, a Sky mask on `Morning Coast`, saved Version 1
  and Version 2, one preset, and two exported PNGs in the temp photos folder.
  The temp session and harness were stopped and deleted after copying the
  screenshots.

## Commands

Representative command sequence (coordinates are 1600×1000 output pixels):

```sh
export XDG_RUNTIME_DIR=/tmp/negs-readme-session/run
export HOME=/tmp/negs-readme-session/home
export NEGS_PROFILE_DIR=/tmp/negs-readme-session/profile
export XDG_CONFIG_HOME=/tmp/negs-readme-session/config
export XDG_CACHE_HOME=/tmp/negs-readme-session/cache
export XDG_DATA_HOME=/tmp/negs-readme-session/data
export XDG_STATE_HOME=/tmp/negs-readme-session/state
export WLR_RENDERER=gles2

WLR_RENDERER=gles2 /tmp/negs-readme-harness/hgui start -r 1600x1000 -- \
  "$PWD/app/target/release/Negs" /tmp/negs-readme-session/photos

# Library: rate/flag samples, analyze through the Analyze menu, Review,
# Statistics, Cull Settings, multi-select.
hgui click 287 20                 # Library workspace
hgui click 1237 63                # Analyze menu
hgui click 1293 230               # Cull Settings...
hgui click 44 178                 # Review
hgui click 44 460                 # Statistics

# Develop: Light, Colour, Output look, Film, stock menus, Crop, History,
# Presets, Inspector Export tab, Masks, Retouch.
hgui click 352 20                 # Develop workspace
wtype -M ctrl -k k -m ctrl        # Crop
hgui click 1129 79                # History
hgui click 959 79                 # Compare menu; save Version 1 and Version 2
hgui click 1005 152               # Version 1 vs Version 2 wipe
hgui key F8                       # Presets pane
hgui click 1511 59                # New preset
hgui click 1577 70                # Reset options popover
hgui click 1430 264               # Masks tab
hgui click 1501 329               # Sky mask (no model needed)
hgui click 1380 963               # Open AI Models

# Export Studio: batch of two, Format, social Square tile, Export, Save Preview.
hgui click 1427 21                # Export
hgui click 1273 889               # Continue: Photos -> Format
hgui click 1060 449               # Square social frame
hgui click 1273 889               # Continue to Export
hgui click 1283 889               # Export 2 Photos
wtype -M ctrl -k s -m ctrl        # Save Preview

# Settings pages.
wtype -M ctrl -k comma -m ctrl    # Settings (Photographs)
hgui click 787 253                # Defaults
hgui click 880 253                # Speed
hgui click 951 253                # Upkeep
```

## Screenshots

Curated 1200×750 JPEGs (quality 82) live in `docs/screenshots/readme/`.
Settings pages are 470×670 crops of the Settings card (quality 86).

| README image | Source capture | Shows |
| --- | --- | --- |
| `library-mosaic.jpg` | `07-library-rated.png` | Library workspace |
| `library-review.jpg` | `08-library-review.png` | Review page |
| `library-statistics.jpg` | `09-library-stats.png` | Statistics page |
| `library-analyze.jpg` | `48-cull-menu.png` | Analyze menu |
| `library-cull-settings.jpg` | `49-cull-settings.png` | Cull Settings strip |
| `library-selection.jpg` | `36-sel.png` | Multi-select and selection bar |
| `develop-light.jpg` | `54-light-expand.png` | Light tab, AgX Look and Expand |
| `develop-colour.jpg` | `12-develop-colour.png` | Skin Shaper and Elastic Colour |
| `develop-output-look.jpg` | `15-colour-look-menu.png` | Output look menu |
| `develop-film.jpg` | `16-develop-film.png` | Film tab |
| `develop-film-stocks.jpg` | `17-film-tray.png` | Film stock menu |
| `develop-paper-stocks.jpg` | `58-paper-menu.png` | Paper stock menu |
| `masks-panel.jpg` | `19-masks-panel.png` | Mask sources and depth bands |
| `masks-sky.jpg` | `20-masks-sky.png` | Sky mask overlay |
| `masks-edge-range.jpg` | `21-masks-controls.png` | Mask edge, range and adjustments |
| `masks-object-brush-repair.jpg` | `55-masks-bottom.png` | Select object, brush, overlay, Repair |
| `develop-retouch.jpg` | `22-retouch.png` | Retouch panel setup state |
| `develop-crop.jpg` | `23-crop.png` | Crop guides, straighten, Auto Find Level |
| `compare-menu.jpg` | `28-compare-menu2.png` | Compare and version actions |
| `compare-versions.jpg` | `29-compare-versions.png` | Version 1 vs Version 2 wipe |
| `develop-history.jpg` | `24-history.png` | History popover |
| `develop-presets.jpg` | `32-presets.png` | Saved preset card |
| `develop-export-tab.jpg` | `57-inspector-export.png` | Image Size and Border controls |
| `export-photos.jpg` | `34-export-photos.png` | Export Studio Photos step |
| `export-format.jpg` | `60-export-format-before.png` | Export Studio Format step |
| `export-social-square.jpg` | `61-export-social-square.png` | Square social frame selected |
| `export-destination.jpg` | `38-export-destination.png` | Destination and file list |
| `export-done.jpg` | `40-export-done.png` | Export complete, 2 of 2 |
| `save-preview.jpg` | `41-save-preview.png` | Save Preview |
| `settings-photographs.jpg` | `42-card.png` | Settings › Photographs |
| `settings-defaults.jpg` | `44-card.png` | Settings › Defaults |
| `settings-speed.jpg` | `45-card.png` | Settings › Speed |
| `settings-upkeep.jpg` | `46-card.png` | Settings › Upkeep |
| `settings-ai-models.jpg` | `56-card.png` | Settings › AI Models |

## Results

- Rating and flagging four sample photographs persisted in session sidecars
  (Morning Coast 5 stars, Lemons and Jug 4 stars + Pick, Rain at Dusk Rejected).
  Analyze through the Analyze menu produced 4/4 analyzed; Library, Review,
  Statistics and Cull Settings rendered populated.
- Film/paper menus listed the bundled stocks. Crop showed the guide grid and
  aspect ratios. Compare saved Version 1 (Kodak Gold 200) and Version 2
  (Kodak Ektar 100), and the wipe view rendered both versions side by side.
  History, Presets, Inspector Export and the Global Reset Defaults popover
  rendered. Light showed AgX Look and Film Expand; Colour showed Skin Shaper,
  Elastic Colour, Hue Shaper and the Output look menu (Original Tone, AgX ·
  Blender Base, AgX · Referent Hue).
- Masks rendered the source controls, Sky overlay (Sky needs no model), edge and
  range controls, per-mask adjustments, Select object, brush, overlay and Repair
  controls. `Open AI Models` from the Masks panel opened the Settings AI Models
  page with SAM 2.1 and BEN3 Download buttons.
- Export Studio rendered Photos → Format → Export with two photographs. The
  Format step showed PNG/JPEG/TIFF, engine, eight social frame tiles, resize,
  bit depth, colour space, naming and file collision rule. Selecting Square
  cropped the preview to a square and hid Bit depth with the note "Crops to fill
  the frame. Writes 8-bit sRGB." Export wrote two PNGs and the Done card
  reported `Exported 2 of 2` with per-file and total timings. Save Preview
  rendered the shared grouped format controls.
- Settings rendered Photographs, Defaults, Speed, Upkeep and AI Models.

## Notes and limits

- The Settings card is 440 px wide; at 1600×1000 its tab row shows
  `Photographs`, `Defaults`, `Speed` and `Upkeep`, while `Look` and `AI Models`
  overflow and are clipped. `AI Models` is reachable through the Masks panel's
  `Open AI Models` button; `Look` was not captured or added to the README.
- The bundled samples are JPEG, not RAW, so the RAW white-balance neutral
  picker is not shown. Optional ONNX weights were not downloaded; Subject,
  Background, Depth and Select object inference were not exercised. Sky,
  which needs no model, was.
- The optional RapidRetouch sidecar is not installed in the temp session. The
  Retouch screenshot shows the real panel in its setup state (`0 of 35 sliders
  changed`), not an active retouch.
- Carousel is in progress and is not shown in the gallery; known gaps in the
  README say so.

## Gates

- `bash -c './bin/tpl check'`: 27/27 passed, including C10 doc links; all 34
  README image paths resolve and each is referenced once.
- No product source changed, so no app rebuild was required for this capture.
