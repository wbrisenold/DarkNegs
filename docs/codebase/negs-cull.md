# Culling (OpenPhotoCull port)

DarkNeg culls with a 1:1 port of [OpenPhotoCull](https://github.com/zwoodard/OpenPhotoCull),
pinned at `8824c83b8b2dce461e1d33f0ac77e0d7168d5053` (MIT). Upstream is
Tauri + React; this port keeps its pipeline, thresholds, verdicts, grouping,
review layout and keyboard, with SwiftUI and the existing catalog in place of
the web UI and Tauri state.

## Flow

1. `CullReview.swift` opens over the Library's visible scope and asks the
   model for its `EngineClient`.
2. `CullAnalyzer.swift` decodes each frame at 1024 px through Image I/O (RAW
   included) and packs RGB8. For JPEG frames it runs the Vision work exactly
   as upstream's raw-JPEG gate does: one face-landmark pass
   (`VNDetectFaceLandmarksRequest`), a zero-face `ClosedEyesResult` when none
   are found, saliency only when no face was found, 5%/20% face crops, 120 px
   JPEG 75 thumbnails and feature prints. Other formats keep the pixel
   metrics but get no face/saliency records, matching upstream.
3. `spektrafilm-native` `cull_analyze` measures blur, exposure, subject focus
   and dHash in `negs-cull`; `cull_regroup` redoes duplicate/scene groups from
   timestamp + hash; `cull_cluster` runs average-linkage face clustering.
4. `PhotoLibrary` stores each frame's `CullAnalysis` in the catalog (schema 4).
   Marks are the existing sidecar flags, not a second store.
5. Delete marked files goes through `EditorModel.delete` and the Trash.

## Constants

| Thing | Value |
|---|---|
| Sharp threshold | Laplacian variance 100 |
| Tile | 64 px, minimum 1024 px per tile |
| Strong-sharp gate | peak 900 / fraction 0.12 / cluster 0.06; bokeh 700 / 0.04 / 0.025 |
| Bokeh intent | f < 2.8, or f < 4.0 at ≥ 70 mm |
| Shake intent | shutter × focal > 1 |
| Exposure | luma bins `< 25` and `≥ 230`, either tail > 30% |
| Subject focus | variance 100, ratio 0.8 |
| Duplicates | 5 s window, Hamming ≤ 10, labels `dup-n` |
| Scenes | 60 s default window, labels `scene-n` |
| Eye openness | `((boxHeight / boxWidth - 0.05) / 0.30).clamp(0, 1)`, closed < 0.3 |
| People | average-linkage cosine, 0.65 |

## Files

- `crates/negs-cull/src/{blur,exposure,subject,hash,grouping,cluster}.rs`:
  pure Rust, no platform dependencies; tests include upstream's blur cases.
- `crates/spektrafilm-native/src/main.rs`: the three cull commands and their
  JSON tests.
- `macos/Sources/NegsApp/CullTypes.swift`: Codable mirror, settings and the
  derived `isBlurry`/`blurIntent`/exposure verdicts from upstream's store.
- `macos/Sources/NegsApp/CullAnalyzer.swift`: Vision, decode, packing, native
  requests and the pipeline/grouping application.
- `macos/Sources/NegsApp/CullReview.swift`: filters, people, grid, detail,
  comparison, bulk marks, settings and keyboard.
- `macos/Sources/NegsApp/PhotoLibrary.swift`: schema 4, `analysis`, engine
  hand-off, grouping/people application.

## Deliberate deviations

- SwiftUI/AppKit instead of React/Tauri; same labels, layout and shortcuts.
- The analysis frame is DarkNeg's 1024 px Image I/O/RAW decode, not
  turbojpeg/Image I/O exactly. Resampling can move variance and hash values
  slightly; thresholds and verdicts are unchanged.
- The native helper returns the subject record as `subjectFocus`, not Rust's
  snake_case `subject_focus`, because the Swift `CullAnalysis` mirror decodes
  camelCase directly. It is the bridge's only field-name exception; every
  stored record otherwise uses upstream's camelCase JSON.
- The detail panel and comparison cards show DarkNeg's cached large
  thumbnail, not a full-resolution decode of the source. Analysis and blur
  metrics still come from the 1024 px frame; only the displayed image reuses
  the app's bounded preview cache.
- Results persist in the catalog and sidecars; upstream keeps them in memory
  per scan.
- The review scopes to the Library's visible photographs rather than a
  separate folder picker; grouping never links across that scope.
- Intel Vision and per-photo helper IPC will not match upstream's Apple
  Silicon throughput. Measure; never claim its figures.

## Verification

```sh
cargo test --locked -p negs-cull
cargo clippy --locked -p negs-cull --all-targets -- -D warnings
cargo test --locked -p spektrafilm-native
cargo build --locked --profile intel-debug -p spektrafilm-native \
    --target x86_64-apple-darwin --target-dir target/macos-app
swift build --package-path macos \
    --scratch-path target/macos-app/swift-x86_64-apple-macosx14.0 \
    -c debug --triple x86_64-apple-macosx14.0
rtk scripts/run_cached_debug_app.sh
```

The user verifies the UI: analyze a folder, chips and counts, badges, scene
dividers, comparison and Pick Best, K/D/U, settings, person filter and the
trash confirmation.
