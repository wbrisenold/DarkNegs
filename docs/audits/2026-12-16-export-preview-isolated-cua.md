# Export preview and bounded Fast export check in isolated Sway

Date: 2026-12-16. Scope: built Linux release app `app/target/release/Negs`
from the current working tree. No source files changed for this check.

## Session

- Compositor: `tidynest/headless-wayland-harness` commit
  `0096b1bc9178d3f74b17c8a69f3ff4f01980cacf`, cloned to
  `/tmp/headless-wayland-harness`. It runs an isolated headless Sway
  compositor with a persistent virtual pointer and keyboard (`seat-caps=3`).
- Renderer: `WLR_RENDERER=gles2`. The default renderer failed to allocate a
  headless buffer; `pixman` produced a black frame; `gles2` mapped the window
  at 1600×1000 and rendered correctly.
- Isolation: `XDG_RUNTIME_DIR=/tmp/negs-cua-session/run`,
  `HOME=/tmp/negs-cua-session/home`,
  `NEGS_PROFILE_DIR=/tmp/negs-cua-session/profile`, and isolated XDG
  config/cache/data/state directories. Host desktop input and focus were not
  used.
- Fixture: `/tmp/negs-cua-session/photo.jpg`, 5500×4000 JPEG (22 MP), four
  colored quadrants, white grid, asymmetric target and polygon. It was
  generated with PIL; `/tmp/negs-cua-session/run-neg.sh` runs
  `/home/ken/Work/DarkNegs/app/target/release/Negs /tmp/negs-cua-session/photo.jpg`
  with stderr redirected to `/tmp/negs-cua-session/app.log`.
- CUA Driver was not used for input: it drives the host desktop, while this
  check targets the isolated headless Sway seat. Input used `hgui` virtual
  pointer/keyboard commands and `wtype` in the sandbox `WAYLAND_DISPLAY`.

## Commands

```sh
git clone --depth 1 https://github.com/tidynest/headless-wayland-harness.git /tmp/headless-wayland-harness
cd /tmp/headless-wayland-harness
wayland-scanner client-header protocol/wlr-virtual-pointer-unstable-v1.xml build/vp-client.h
wayland-scanner private-code protocol/wlr-virtual-pointer-unstable-v1.xml build/vp-code.c
gcc src/vp.c build/vp-code.c -Ibuild -o build/vp $(pkg-config --cflags --libs wayland-client)

export XDG_RUNTIME_DIR=/tmp/negs-cua-session/run
export HOME=/tmp/negs-cua-session/home
export NEGS_PROFILE_DIR=/tmp/negs-cua-session/profile
export XDG_CONFIG_HOME=/tmp/negs-cua-session/config
export XDG_CACHE_HOME=/tmp/negs-cua-session/cache
export XDG_DATA_HOME=/tmp/negs-cua-session/data
export XDG_STATE_HOME=/tmp/negs-cua-session/state
WLR_RENDERER=gles2 /tmp/headless-wayland-harness/hgui start -r 1600x1000 -- /tmp/negs-cua-session/run-neg.sh

# Open Export Studio (Ctrl+Shift+E) in the sandbox display.
WAYLAND_DISPLAY=$(cat /tmp/negs-cua-session/run/hgui/env | cut -d'|' -f1)
wtype -M ctrl -M shift -k e -m shift -m ctrl

# Pointer and keyboard actions, with screenshots after each step.
/tmp/headless-wayland-harness/hgui click 1285 468    # Continue: Photos -> Format
/tmp/headless-wayland-harness/hgui click 900 467     # Cover social format
/tmp/headless-wayland-harness/hgui click 1295 300    # Crop from Format
/tmp/headless-wayland-harness/hgui drag 1150 842 950 740 12
/tmp/headless-wayland-harness/hgui click 1460 965    # Done
/tmp/headless-wayland-harness/hgui click 1295 300
/tmp/headless-wayland-harness/hgui drag 1437 447 1452 447 5  # Straighten
/tmp/headless-wayland-harness/hgui click 1460 965
/tmp/headless-wayland-harness/hgui click 1295 300
/tmp/headless-wayland-harness/hgui click 899 884     # Quarter-turn arrow
/tmp/headless-wayland-harness/hgui click 1460 965
/tmp/headless-wayland-harness/hgui click 1295 300
/tmp/headless-wayland-harness/hgui click 1572 784    # Flip left to right
/tmp/headless-wayland-harness/hgui click 1460 965
/tmp/headless-wayland-harness/hgui click 745 467     # Full size
/tmp/headless-wayland-harness/hgui click 920 628     # Long Edge
/tmp/headless-wayland-harness/hgui click 1286 806    # Continue: Format -> Export
/tmp/headless-wayland-harness/hgui move 450 550      # Normal repaint
/tmp/headless-wayland-harness/hgui click 1288 595    # Export

# Representative screenshots after each action:
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/30-social-cover.png
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/33-after-crop.png
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/36-after-straighten.png
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/38-after-rotate.png
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/40-after-flip.png
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/43-export-step.png
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/44-repaint.png

# Repaint check: reopen Export, then Continue Photos -> Format -> Export.
wtype -M ctrl -M shift -k e -m shift -m ctrl
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/47-reopen-photos.png
/tmp/headless-wayland-harness/hgui click 1286 468
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/48-reopen-format.png
/tmp/headless-wayland-harness/hgui click 1286 806
/tmp/headless-wayland-harness/hgui shot /tmp/negs-cua-session/out/49-reopen-export.png
```

## Preview results

Preview hashes are SHA-256 prefixes of the 440×340 Export preview region
(`x=240..680`, `y=400..740`) in the 1600×1000 screenshots. Bounding boxes are
the non-background content inside that region.

| Step | Action | Preview hash | Bounding box | Result |
|---|---|---|---|---|
| Baseline | Full size, PNG, Fast GPU | `ab76b075d7de` | `(10, 5, 420, 303)` | Full 4:3 frame |
| Social format | Cover 1080×608 | `5af17f070283` | `(10, 22, 420, 270)` | Social frame with white bars |
| Crop | Drag bottom-right handle inward | `53d0a66136f1` | `(10, 22, 420, 270)` | Size 4647×3379; cropped frame |
| Straighten | Drag angle slider | `f28a15ed0970` | `(10, 22, 420, 270)` | Angle 8.0°; tilted frame, size 4568×3322 |
| Rotate | Click quarter-turn arrow | `3ec23a5ee4a2` | `(10, 22, 420, 270)` | Portrait image inside Cover frame |
| Flip | Toggle Flip left to right | `524ff586e3f4` | `(10, 22, 420, 270)` | Mirrored frame; angle shows -8° |
| Full size | Select Full size | `76697519e359` | `(26, 0, 404, 340)` | Portrait frame without social bars |
| Long Edge | Select Long Edge, 2048 px | `76697519e359` | `(26, 0, 404, 340)` | Same aspect; UI shows 2048 px |
| Export step | Continue to Export | `76697519e359` | `(26, 0, 404, 340)` | Preview unchanged |
| Repaint | Pointer move; reopen Export; Continue Photos→Format→Export | `76697519e359` | `(26, 0, 404, 340)` | No blank or stale frame; full screenshot diff 43 vs 44 is `None`; preview hash stayed `76697519e359` in reopen screenshots 47, 48 and 49 while the surrounding UI changed |

Screenshots: `docs/screenshots/export-preview-full.png`,
`export-preview-cover.png`, `export-preview-crop.png`,
`export-preview-straighten.png`, `export-preview-rotate.png`,
`export-preview-flip.png`, `export-preview-export-step.png`,
`export-preview-reopen.png`.

## Bounded Fast export

- Settings: Fast (GPU) selected, PNG lossless, Long Edge 2048 px, 8-bit sRGB, no border.
- Destination: `/tmp/negs-cua-session/photo_kodak_gold_200.png`.
- Output: 1489×2048 RGB PNG, 3.9 MB, ICC profile and EXIF present.
- Elapsed: 0.657 s from the click command start until the file existed
  (includes the harness's 0.15 s pointer settle; not engine-only).
- Output checks: top-left red `(161, 18, 8)`, top-right blue `(0, 93, 147)`,
  bottom-left green `(36, 106, 30)`, bottom-right yellow `(180, 120, 6)`;
  tilted grid lines and clipped target match the cropped, straightened,
  rotated and flipped preview. The app status showed
  `Exported photo_kodak_gold_200.png`.
- Downscaled output evidence: `docs/screenshots/export-bounded-fast.png`.

## Notes

- The UI showed Fast (GPU) selected and the 22 MP JPEG preview was
  5500×4000. No render trace was enabled, so Fast GPU engine use and preview
  reuse (no second develop) are inferred from the selection and the 0.657 s
  export time, not confirmed by a trace.
- `docs/screenshots/` is untracked local evidence, as with the earlier mask
  screenshots.
