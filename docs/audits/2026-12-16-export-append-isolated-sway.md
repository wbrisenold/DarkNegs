# Export append check in isolated Sway

Date: 2026-12-16. Scope: built Linux release app `app/target/release/Negs`
from the current working tree. The check covers adding photos to a running
export with different settings and the new local-only isolated Sway UI rule.

## Session

- Compositor: `tidynest/headless-wayland-harness` commit
  `0096b1bc9178d3f74b17c8a69f3ff4f01980cacf`, cloned to
  `/tmp/negs-ui-harness`. It runs an isolated headless Sway compositor with a
  persistent virtual pointer and keyboard (`seat-caps=3`).
- Renderer: `WLR_RENDERER=gles2`, resolution 1600×1000.
- Isolation: `XDG_RUNTIME_DIR=/tmp/negs-append-session/run`,
  `HOME=/tmp/negs-append-session/home`,
  `NEGS_PROFILE_DIR=/tmp/negs-append-session/profile`, and isolated XDG
  config/cache/data/state directories. Host desktop input and focus were not
  used.
- Fixture: four 4000×3000 JPEGs (`a.jpg`, `b.jpg`, `c.jpg`, `d.jpg`) in
  `/tmp/negs-append-session/photos`, each with distinct quadrant colours.
- Input: `hgui` virtual pointer and keyboard commands, plus `wtype` in the
  sandbox `WAYLAND_DISPLAY` for modifier shortcuts and text fields.
- No CUA Driver input was used.

## Commands

```sh
# Build harness vp driver once.
cd /tmp/negs-ui-harness
mkdir -p build
wayland-scanner client-header protocol/wlr-virtual-pointer-unstable-v1.xml build/vp-client.h
wayland-scanner private-code protocol/wlr-virtual-pointer-unstable-v1.xml build/vp-code.c
gcc src/vp.c build/vp-code.c -Ibuild -o build/vp $(pkg-config --cflags --libs wayland-client)

# Start the isolated session.
export XDG_RUNTIME_DIR=/tmp/negs-append-session/run
export HOME=/tmp/negs-append-session/home
export NEGS_PROFILE_DIR=/tmp/negs-append-session/profile
export XDG_CONFIG_HOME=/tmp/negs-append-session/config
export XDG_CACHE_HOME=/tmp/negs-append-session/cache
export XDG_DATA_HOME=/tmp/negs-append-session/data
export XDG_STATE_HOME=/tmp/negs-append-session/state
WLR_RENDERER=gles2 /tmp/negs-ui-harness/hgui start -r 1600x1000 -- \
  /tmp/negs-append-session/run-neg.sh

# Library: select all four photos, open Export Studio from the title bar.
# Remove d.jpg and c.jpg from the card queue, leaving b.jpg and a.jpg.
# Format: PNG, Reference (CPU, 64-bit), Full size. Export to the default
# folder /tmp/negs-append-session/photos.
hgui click 1430 21      # title bar Export
hgui click 1318 402     # remove first queue row (d.jpg)
hgui click 1318 402     # remove new first queue row (c.jpg)
hgui click 1286 500     # Continue: Photos -> Format
hgui click 1010 392     # Reference (CPU)
hgui click 1286 904     # Continue: Format -> Export
hgui click 1286 560     # Export

# Running batch shows "Exporting 1 of 2". Add photos while it runs.
hgui click 1149 312     # Add Photos in progress panel
# Active photos are filtered out; d.jpg and c.jpg remain in the card.
hgui click 1286 500     # Continue: Photos -> Format
hgui click 985 352      # JPEG (smaller)
hgui click 864 392      # Fast (GPU)
hgui click 1190 467     # Square 1080x1080
hgui click 1286 827     # Continue: Format -> Export
hgui click 1275 594     # Add to Export
```

Screenshots: `docs/screenshots/export-append-add-photos.png`,
`export-append-settings.png`, `export-append-export-step.png`,
`export-append-running.png`, `export-append-complete.png`.

## Results

- The Add Photos button opened Export Studio while the batch ran. The card
  filtered out active `b.jpg` and `a.jpg` and kept `d.jpg` and `c.jpg`, with the
  hint that they join the active export.
- The Export step showed "Adds these photos to the active export with these
  settings.", kept the active destination, and showed the new JPEG 1080 px
  files under `d_kodak_gold_200.jpg` and `c_kodak_gold_200.jpg`. The button read
  "Add to Export".
- Progress changed to "Exporting 2 of 4" with order `b.jpg`, `a.jpg`, `d.jpg`,
  `c.jpg`. It finished as "Exported 4 of 4".
- Timings in the progress panel: `b.jpg` 1 m 26 s, `a.jpg` 1 m 03 s,
  `d.jpg` 5.3 s, `c.jpg` 5.6 s, total 2 m 40 s.
- Output files:

| File | Format | Size | Centre pixel | Result |
|---|---|---|---|---|
| `b_kodak_gold_200.png` | PNG | 4000×3000 | `(1, 117, 156)` | Initial Reference PNG |
| `a_kodak_gold_200.png` | PNG | 4000×3000 | `(196, 43, 17)` | Initial Reference PNG |
| `d_kodak_gold_200.jpg` | JPEG | 1080×1080 | `(206, 144, 9)` | Appended Fast JPEG, yellow fixture |
| `c_kodak_gold_200.jpg` | JPEG | 1080×1080 | `(76, 147, 71)` | Appended Fast JPEG, green fixture |

The two initial exports kept their Reference PNG full-size settings. The two
appended exports used the new Fast JPEG 1080×1080 settings and wrote to the
same active destination. Fixture source JPEGs stayed present.

## Local-only rule

`AGENTS.md`, `CLAUDE.md`, `docs/development.md`, `docs/agents/routing.md`,
`docs/agents/audit.md`, `docs/engineering/agent-policy.md`,
`docs/engineering/validation.md`, `README.md` and related active specs state
that GitHub CI does not run UI checks and that UI checks run locally in
isolated headless Sway with `tidynest/headless-wayland-harness` virtual pointer
and keyboard input. Active specs, tickets and codebase notes no longer direct
CUA Driver checks.
