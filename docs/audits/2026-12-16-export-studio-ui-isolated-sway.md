# Export Studio UI check in isolated Sway

Date: 2026-12-16. Scope: built Linux release app `app/target/release/Negs`
from the current working tree. The check covers the cleaned Export Studio
UI, its CR3 RAW export path, Save Preview, and a comparison against
RapidRAW's export panel patterns. No commit or push was made.

## Session

- Compositor: `tidynest/headless-wayland-harness` commit
  `0096b1bc9178d3f74b17c8a69f3ff4f01980cacf`, cloned to
  `/tmp/negs-ui-harness`. It runs an isolated headless Sway compositor with a
  persistent virtual pointer and keyboard (`seat-caps=3`).
- Renderer: `WLR_RENDERER=gles2`, resolution 1600×1000.
- Isolation: `XDG_RUNTIME_DIR=/tmp/negs-export-session/run`,
  `HOME=/tmp/negs-export-session/home`,
  `NEGS_PROFILE_DIR=/tmp/negs-export-session/profile`, and isolated XDG
  config/cache/data/state directories. Host desktop input and focus were not
  used.
- Fixture: two Canon CR3 RAW files copied to
  `/tmp/negs-export-session/photos`: `0K8A8982.CR3` (85.0 MB) and
  `0K8A8983.CR3` (85.8 MB), copied from
  `/home/ken/Pictures/PIC Imports`. The originals were not opened or changed.
- Input: `hgui` virtual pointer and keyboard commands, plus `wtype` modifier
  keys in the sandbox `WAYLAND_DISPLAY` for Save Preview and the Library range
  selection.
- No CUA Driver input was used.
- RapidRAW reference: `docs/specs/rapidraw-export-parity.md` and the fetched
  `ExportPanel.tsx` source at revision
  `7a8b5d0d0928935cdbe92e2d707bd768d11eb15d`. RapidRAW was reviewed from its
  source, not run in this session.

## Commands

```sh
# Build gate after the UI edits.
./bin/tpl build

# Start the isolated session with the CR3 folder.
export XDG_RUNTIME_DIR=/tmp/negs-export-session/run
export HOME=/tmp/negs-export-session/home
export NEGS_PROFILE_DIR=/tmp/negs-export-session/profile
export XDG_CONFIG_HOME=/tmp/negs-export-session/config
export XDG_CACHE_HOME=/tmp/negs-export-session/cache
export XDG_DATA_HOME=/tmp/negs-export-session/data
export XDG_STATE_HOME=/tmp/negs-export-session/state
WLR_RENDERER=gles2 /tmp/negs-ui-harness/hgui start -r 1600x1000 -- \
  "$PWD/app/target/release/Negs" /tmp/negs-export-session/photos

# Wait until the CR3 preview is ready, open Save Preview, check it, then Cancel.
wtype -M ctrl -k s -m ctrl

# Batch flow: select both CR3s and open Export from the title bar.
hgui click 290 21       # Library workspace
hgui click 313 277      # open 0K8A8983.CR3
wtype -M shift -k Right -m shift
hgui click 1413 21      # title bar Export
hgui click 1273 889     # Continue: Photos -> Format
hgui click 925 328      # JPEG (smaller)
hgui click 861 551      # TikTok social frame
hgui click 1273 889     # Continue: Format -> Export
hgui click 1273 889     # Export 2 Photos
```

Coordinates are output pixels at 1600×1000. `hgui` run state stays under the
same `XDG_RUNTIME_DIR` for every command. The single-photo flow was also
checked with one CR3 selected: it showed `Save as`, `Export Photo`, and the
same step footer.

Screenshots: `docs/screenshots/export-studio-photos-cr3.png`,
`export-studio-format-cr3.png`, `export-studio-format-social-cr3.png`,
`export-studio-export-cr3.png`, `export-studio-save-preview-cr3.png`,
`export-studio-complete-cr3.png`.

## Results

- The shell shows **Export studio** with numbered step pills, one active
  accent pill, one compact close button, and a persistent preview stage on the
  left. The repeated step eyebrow and repeated step title are gone. The
  footer is anchored to the bottom of the dialog on every step; only the step
  body scrolls.
- **Photos** shows the export queue in export order with order numbers,
  selected-row tint, approximate times, move/remove tooltips, add-selected
  action, photo count and total time. For two CR3s it showed both
  `0K8A8983.CR3` and `0K8A8982.CR3`; the selected row matched the preview.
  The single-photo step showed one row with `Cancel` and `Continue to Format`
  without extra empty states.
- **Format** uses grouped sections: `File` (Format, Engine), `Size and colour`,
  and `Naming`. Full size PNG shows Resize, Bit depth and Colour space. JPEG
  adds Quality and hides Bit depth. Named social frames hide Resize, Bit depth
  and Colour space and show `Crops to fill the frame. Writes 8-bit sRGB.`
  TikTok updated the preview frame to 9:16. The naming example updated from
  `.png` to `.jpg`; `If a file exists` stays visible.
- **Export** shows the destination folder, the summary
  `2 files · JPEG (smaller) · TikTok 1080 × 1920 frame`, the two planned file
  names with `TikTok 1080 × 1920 frame` detail, and one primary action. The
  single-photo flow showed `Save as` and `Export Photo`; the batch flow showed
  `Export 2 Photos` and `Back`. Footer labels follow the step: `Cancel`,
  `Back`, `Continue to Format`, `Continue to Export`, `Export Photo`,
  `Export 2 Photos`.
- **Save Preview** opened from `Ctrl+S` on the CR3 as its own single card. It
  has its own `Save Preview` heading, preview, folder, `Save as`, format and
  colour controls, `Cancel` and `Save`. It no longer shows the Export Studio
  header, step pills, preview stage, or `No photos in this export` count.
- The Export Studio closed to the progress panel. Progress ran from
  `Exporting 1 of 2` to `Exported 2 of 2` and showed the finished frame. The
  final run took 1 m 40 s (headless Fast GPU; first file 53.2 s, second
  46.8 s).
- Both CR3 files produced valid JPEGs with the planned batch names:

| File | Format | Size | Bytes | Result |
|---|---|---|---|---|
| `0K8A8982_kodak_gold_200.jpg` | JPEG | 1080×1920 RGB | 555,948 | Wrote in destination folder |
| `0K8A8983_kodak_gold_200.jpg` | JPEG | 1080×1920 RGB | 547,313 | Wrote in destination folder |

Dimensions and mode were checked with Pillow. Both CR3 sources stayed in the
folder; the temp copy gained a `.negs` settings sidecar for the opened file.

## RapidRAW comparison

| RapidRAW pattern | Export Studio response |
|---|---|
| Sections are omitted when their condition fails, not just disabled (`ExportPanel.tsx`; spec panel layout) | Format sections and controls are conditional: JPEG drops Bit depth, social frames drop Resize, Bit depth and Colour space, and the hint explains that the frame is cropped to fill. |
| One main action at the bottom of the export panel; it becomes progress and then Cancel (`ExportPanel.tsx` footer) | Each step has one accent primary action in an anchored footer. Labels change with context (`Continue to Format`, `Continue to Export`, `Export Photo`, `Export 2 Photos`). The modal closes to the progress panel with Cancel/Add Photos/Show in Files. |
| The preview is the real export frame with border, pad and crop, not an approximation (`ExportPanel.tsx` preview; spec) | The persistent left stage shows the exact current frame, including the 9:16 TikTok crop, with the `Exact exported frame` caption. |
| Export controls are grouped in a calm vertical column with labels and inputs (`ExportPanel.tsx`; spec top-to-bottom layout) | Three focused step panels with `File`, `Size and colour` and `Naming`; segmented option strips, text-only size tiles, and labelled rows replace loose underlined choices. |
| Destination, naming and output feedback sit before the export action (`ExportPanel.tsx`; spec destination/naming/footer) | Destination and `Save as`/`Naming` live on Export; the `Files` summary and per-file plan show names and frame/size before the primary action. |
| RapidRAW has estimated size feedback and a single full-width action in its footer | Export Studio shows the file count, format and frame/size in the `Files` header, lists every planned name, and keeps the action on the right of the footer. |

### Intentional differences

- RapidRAW uses a persistent editor side panel. Negs keeps the required
  three-step **Photos → Format → Export** flow in a focused modal, with the
  shared preview stage on the left. Save Preview stays a separate single card.
- RapidRAW exposes presets, watermark, metadata, HDR, border/pad and advanced
  exports. Negs keeps its existing scope: one shared crop and social frame
  presets, Fast GPU / Reference CPU engine choice, Negs film naming presets,
  and `Add a Number` / `Replace` / `Skip` collision choices.
- Negs uses the Darkroom theme and its own typography and spacing; RapidRAW's
  panel styling was not copied. Carousel stays out of Export.
- RapidRAW was not run during this check; its patterns were taken from the
  parity spec and fetched source.

## Gates

- `./bin/tpl build`: passed after the UI edits.
- `./bin/tpl check`: passed after the documentation update.
- Focused CR3 export: two JPEGs opened and matched the planned 1080×1920
  frames in the isolated Sway session.
