# Phases

## Phase 1 — Film engine parity (done)

Spectral film, print and scan model in Rust; CLI and app share it.
**Done when** charts render within tolerance of the reference engine.

## Phase 2 — Interactive macOS editor (active)

Preview clamping, cached decode, asynchronous coalesced work.
**Done when** slider changes never block the main thread and the meter test
stays under its ceiling.

## Phase 3 — Culling 1:1 (active)

Facet's scorer ported into `negs-cull`, wired through the native bridge.
**Done when** the app's categories, weights and filters match Facet's and the
upstream drift check is clean.

## Phase 4 — Relight parity (active)

RapidRAW's shader mapped onto Negs' pipeline.
**Done when** the mapping table has no unexplained divergence.

## Phase 5 — Export and print output

Tiled full-resolution export, then print-scan output parity work.
**Done when** export matches preview at full resolution and a reference render.
