# Phases

## Phase 1 — Film engine parity (done)

Spectral film, print and scan model in Rust; CLI and app share it.
**Done when** charts render within tolerance of the reference engine.

## Phase 2 — Interactive macOS editor (active)

Preview clamping, cached decode, asynchronous coalesced work.
**Done when** slider changes never block the main thread and the meter test
stays under its ceiling.

## Phase 4 — Export and print output

Tiled full-resolution export, then print-scan output parity work.
**Done when** export matches preview at full resolution and a reference render.
