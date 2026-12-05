# Architecture

## Stack

- Rust workspace in `crates/`: `spektrafilm-core` (pipeline, film, print),
  `spektrafilm-io` (RAW decode, metadata, gain maps), `negs-cull`,
  `negs-library`, `negs-scopes`, plus CLI, GPU, native bridge and wasm
  front-ends.
- SwiftUI app in `macos/`, packaged by `scripts/package_macos_app.sh`.
- `spektrafilm-native` is the JSON-lines bridge the app drives; it owns no
  presentation.

## Central abstractions

- **Pipeline**: linear scene RGB → film exposure → density → print → scan,
  parameterised by `params`.
- **Preview scale**: `EditorModel.rawPreviewScale(requested:)` clamps interactive
  work to 38% of source dimensions. Full-resolution export never goes through it.
- **Culling**: `negs-cull` is the ported Facet scorer; the app only supplies
  measurements. Missing model inputs stay absent rather than faked.

## Data flow

RAW → `spektrafilm-io` decode (cached) → reduced-area preview pipeline →
display. Export re-runs the same model at full resolution in tiles
(`tiled_export.rs`).

## Security and data

Photographs never leave the machine: every edit, mask, cull score and export runs
locally, with no account, telemetry or hosted service. The only network use is
fetching public model weights on first use (LaMa repair, depth masks, the CLIP
aesthetic scorer) and the optional update check. User photos and licensed LUTs
never enter Git.

## Constraints

Intel macOS (`x86_64-apple-darwin`) is the active workstation target; Apple
Silicon and the web build must keep compiling. Builds serialise, and the warm
tree under `target/macos-app` is reused.
