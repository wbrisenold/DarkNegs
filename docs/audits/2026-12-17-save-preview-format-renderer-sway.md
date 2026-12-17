# Save Preview shared format controls check in isolated Sway

Date: 2026-12-17. Scope: built Linux release app
`app/target/release/Negs` from the current working tree. Source changes:

- `app/src/export_card/photos.rs`: Save Preview `view` calls the shared
  `format_choices` renderer; the old flat `choices_body` renderer is removed.
  Resize, Bit depth and Colour space rows come from one `detail_rows` builder
  used by Export Studio and Save Preview. Save Preview caps the card to the
  overlay, scrolls its middle in `save-preview-scroll`, and pins the heading
  and footer. Format picks sync the `Save as` extension through
  `sync_name_extension`.
- `app/src/export_card/shell.rs`: `save_preview_overlay` wraps the card in a
  full-height flex centering container so the card's `max_h(relative(1.0))`
  follows the viewport.

No commit or push was made.

## Session

- Compositor: `tidynest/headless-wayland-harness` commit
  `0096b1bc9178d3f74b17c8a69f3ff4f01980cacf`, cloned to
  `/tmp/negs-format-harness`. Isolated headless Sway compositor with persistent
  virtual pointer and keyboard (`seat-caps=3`).
- Local test-only harness patch: the temp clone's `src/vp.c` scroll command also
  emits `zwlr_virtual_pointer_v1_axis_discrete`; `gpui_platform_linux` ignores
  continuous wheel-axis events when the axis source is wheel. `build/vp` was
  rebuilt in the temp clone. No harness or product commit was made.
- Renderer: `WLR_RENDERER=gles2`; resolutions 1600×1000, 1440×900 and
  1366×768.
- Isolation: `XDG_RUNTIME_DIR=/tmp/negs-format-session/run`,
  `HOME=/tmp/negs-format-session/home`,
  `NEGS_PROFILE_DIR=/tmp/negs-format-session/profile`, and isolated XDG
  config/cache/data/state directories. Host desktop input and focus were not
  used.
- Fixture: `app/assets/samples/Morning Coast.jpg` copied to
  `/tmp/negs-format-session/photos/coast.jpg`; the source was not changed.
- Input: `hgui` virtual pointer and `wtype` modifier keys in the sandbox
  `WAYLAND_DISPLAY`.

## Commands

```sh
# Build gate after the source edits.
./bin/tpl build

export XDG_RUNTIME_DIR=/tmp/negs-format-session/run
export HOME=/tmp/negs-format-session/home
export NEGS_PROFILE_DIR=/tmp/negs-format-session/profile
export XDG_CONFIG_HOME=/tmp/negs-format-session/config
export XDG_CACHE_HOME=/tmp/negs-format-session/cache
export XDG_DATA_HOME=/tmp/negs-format-session/data
export XDG_STATE_HOME=/tmp/negs-format-session/state

# 1600×1000: Save Preview and Export Studio comparison.
WLR_RENDERER=gles2 /tmp/negs-format-harness/hgui start -r 1600x1000 -- \
  "$PWD/app/target/release/Negs" /tmp/negs-format-session/photos/coast.jpg
wtype -M ctrl -k s -m ctrl
hgui click 1015 924       # Cancel Save Preview
wtype -M ctrl -M shift -k e -m shift -m ctrl
hgui click 1271 889       # Continue: Photos -> Format
hgui click 910 338        # JPEG (smaller)

# 1440×900: Save Preview bounded layout, scroll, filename sync, Save.
/tmp/negs-format-harness/hgui start -r 1440x900 -- \
  "$PWD/app/target/release/Negs" /tmp/negs-format-session/photos/coast.jpg
wtype -M ctrl -k s -m ctrl
hgui click 637 679        # JPEG (smaller); Save as becomes .jpg
hgui move 700 500
hgui scroll 12000         # scroll middle to bottom controls
hgui click 1024 829       # Save
magick identify -format '%m %wx%h %z-bit %[colorspace]\n' \
  /tmp/negs-format-session/photos/coast_kodak_gold_200.jpg

# 1366×768: Save Preview bounded layout and scroll.
/tmp/negs-format-harness/hgui start -r 1366x768 -- \
  "$PWD/app/target/release/Negs" /tmp/negs-format-session/photos/coast.jpg
wtype -M ctrl -k s -m ctrl
hgui move 700 400
hgui scroll 12000
```

Coordinates are output pixels. Screenshots:
`docs/screenshots/save-preview-format-grouped-cr3.png` (1600×1000, PNG),
`save-preview-format-jpeg-cr3.png` (1440×900, JPEG top),
`save-preview-format-scrolled-cr3.png` (1440×900, JPEG scrolled bottom),
`save-preview-1366-cr3.png` (1366×768, top),
`save-preview-1366-scrolled-cr3.png` (1366×768, scrolled bottom),
`export-studio-format-jpeg-cr3.png` (Export Studio Format JPEG).

## Results

- Save Preview renders through the same grouped renderer as Export Studio.
  PNG shows `File` with Format and `Size and colour` with Resize, Bit depth and
  Colour space, with the same segmented strips and labels as Export Studio
  Format. At 1600×1000 the whole card and footer fit inside the overlay.
- At 1440×900 the card is bounded inside the overlay with no titlebar overlap
  or bottom clipping. The heading and Cancel/Save footer stay pinned; scrolling
  the middle reaches Quality, Resize, Colour space and the message. JPEG adds
  Quality (`95`, `Quality, 1–100`) under `File`, hides Bit depth, and keeps
  Resize and Colour space.
- Selecting JPEG updates the visible `Save as` field from
  `coast_kodak_gold_200.png` to `coast_kodak_gold_200.jpg` before saving.
  Pressing Save wrote `/tmp/negs-format-session/photos/coast_kodak_gold_200.jpg`;
  `magick identify` reported `JPEG 1248x832 8-bit sRGB`.
- At 1366×768 the card stays inside the overlay with the heading and footer
  visible. The initial view shows preview, Folder and Save as; scrolling the
  middle reaches File/Format, Resize, Bit depth, Colour space and the message
  without hiding the footer.
- Export Studio Format JPEG still shows the same `Format`, `Quality`, `Resize`,
  `Bit depth` and `Colour space` wording and conditional behavior, with Bit
  depth hidden for JPEG. Export-only controls (`Engine`, size tiles, `Naming`)
  remain outside Save Preview.

## Gates

- `./bin/tpl build`: passed (1m 45s).
- `./bin/tpl check`: 27/27 passed after this audit update.
