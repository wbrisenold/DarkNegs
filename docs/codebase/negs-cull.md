# Culling (OpenPhotoCull port)

Negs culls with a 1:1 port of [OpenPhotoCull](https://github.com/zwoodard/OpenPhotoCull),
pinned at `8824c83b8b2dce461e1d33f0ac77e0d7168d5053` (MIT). Upstream is
Tauri + React; this port keeps its pipeline, thresholds, verdicts, grouping,
chips and keyboard, with SwiftUI and the single-root Library in place of the
web UI and Tauri state.

## Flow

1. `LibraryWorkspaceView.swift` is the cull surface: sidebar facets, cull
   chips, mosaic/grid, inspector, selection bar and keyboard. It reads and
   writes `MediaLibrary`.
2. `MediaCull.swift` schedules frames through `CullFrameAnalyzer`, updates
   progress and writes each result back to `MediaLibrary`.
3. `CullAnalyzer.swift` decodes each frame at 1024 px through Image I/O (RAW
   included) and packs RGB8. For JPEG frames it runs the Vision work exactly
   as upstream's raw-JPEG gate does: one face-landmark pass
   (`VNDetectFaceLandmarksRequest`), a zero-face `ClosedEyesResult` when none
   are found, saliency only when no face was found, 5%/20% face crops, 120 px
   JPEG 75 thumbnails and feature prints. Other formats keep the pixel
   metrics but get no face/saliency records, matching upstream.
4. `spektrafilm-native` `cull_analyze` measures blur, exposure, subject focus
   and dHash in `negs-cull`; `cull_regroup` redoes duplicate/scene groups from
   timestamp + hash; `cull_cluster` runs average-linkage face clustering.
5. `MediaLibrary` keeps the `CullAnalysis` per path in `MediaCull.json`,
   keyed by path, size and modification date. Marks are the same sidecar
   flags Develop uses, never a second store. Quit waits for the cache write.
6. Delete goes through `EditorModel.delete` and the Trash, including every
   sidecar duplicate so the file can actually move. Undo restores the files,
   sidecars and rows.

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

Thresholds are `CullSettings`; **Cull Settings…** saves them. Blur and
exposure changes refilter instantly from stored results. Duplicate and scene
changes call `cull_regroup`, which uses only the stored timestamp and dHash.

## Files

- `crates/negs-cull/src/{blur,exposure,subject,hash,grouping,cluster}.rs`:
  pure Rust, no platform dependencies; tests include upstream's blur cases.
- `crates/spektrafilm-native/src/main.rs`: the three cull commands and their
  JSON tests.
- `macos/Sources/NegsApp/CullTypes.swift`: Codable mirror, settings and the
  derived `isBlurry`/`blurIntent`/exposure verdicts from upstream's store.
- `macos/Sources/NegsApp/CullAnalyzer.swift`: Vision, decode, packing and
  native requests. It returns a `CullFrameResult`; it does not own a catalog.
- `macos/Sources/NegsApp/MediaCull.swift`: frame scheduling, regrouping, face
  clustering and cache persistence.
- `macos/Sources/NegsApp/MediaLibrary.swift`: Library items, sidecar marks,
  selected scope, analysis cache, visible-item filtering and grouping anchors.
- `macos/Sources/NegsApp/LibraryWorkspaceView.swift`: the cull UI.

## GPUI shell (Linux)

The shared GPUI app ports the same surface through `negs-library` and
`negs-app`; `spektrafilm-native` is not spawned there.

- `crates/negs-library/src/cull.rs`: records, verdicts, thresholds, duplicate
  palette and `MediaCull.json`. The crate has no dependencies, so the cache
  uses the crate's own JSON and SHA-256 rather than serde.
- `crates/negs-app/src/cull.rs`: the frame measure. RAW goes through the
  embedded preview at 1024 px, other formats through the thumbnail decoder.
  Grouping calls `negs_cull::grouping` on stored timestamp + dHash.
- `crates/negs-app/src/model/cull.rs`: eight worker threads, a generation
  counter for Cancel, analysis cache load/save and the mark actions the UI
  calls. Settings persist in `LibraryPreferences.cull_settings`.
- `app/src/library_shell.rs`: cull chips and counts in the filter row, CULL
  rail section with `N/M analyzed` and the three actions, the inspector CULL
  block and a Cull Settings card.

Linux deviations beyond the list below: no Vision, so no face landmarks,
closed-eye count or saliency and the Closed Eyes and Back Focus chips stay
empty; Cull Settings steps its four thresholds instead of sliding them;
People clusters are not ported. The statistics page is ported
(`crates/negs-app/src/library_stats.rs`, `app/src/library_shell.rs`), and its
camera, lens, histogram and folder rows scope the sheet through
`Browse::apply_scope` (`negs_library::browse::Scope`), within the page's
range. The page's own numbers are unchanged by a scope.

FlashRaw has no reduced read, so a RAW frame here is the embedded preview at
1024 px, never a half-size develop. A full develop then resize would cost
more than the preview it replaces.

## Deliberate deviations

- SwiftUI/AppKit instead of React/Tauri; same labels, chips and shortcuts.
- The analysis frame is Negs's 1024 px Image I/O/RAW decode, not
  turbojpeg/Image I/O exactly. Resampling can move variance and hash values
  slightly; thresholds and verdicts are unchanged.
- The native helper returns the subject record as `subjectFocus`, not Rust's
  snake_case `subject_focus`, because the Swift `CullAnalysis` mirror decodes
  camelCase directly. It is the bridge's only field-name exception; every
  stored record otherwise uses upstream's camelCase JSON.
- The inspector shows Negs's cached large thumbnail, not a full-resolution
  decode. Analysis and blur metrics still come from the 1024 px frame; only
  the displayed image reuses the app's bounded preview cache.
- Results persist in `MediaCull.json`; upstream keeps them in memory per scan.
  The cache key includes size and modification date so a replaced file is
  analyzed again.
- Culling is scoped to the Library's root tree. Grouping never links across
  a different root, and the Library does not import or copy a file to cull it.
- There is no separate cull sheet or modal review. Sidebar facets, cull chips,
  selection bar and inspector are the whole surface.
- Intel Vision and per-photo helper IPC will not match upstream's Apple
  Silicon throughput. Measure; never claim its figures.

## Verification

CI runs the Rust tests, clippy, Swift app build and package gates. Push `main`,
inspect `.github/workflows/source-of-truth-macos.yml`, then open the artifact:

```sh
rtk scripts/open_ci_app.sh
```

Do not run these checks locally.

The user verifies the UI: choose a root, analyze, cull chips and counts,
mosaic and grid, rating/flag keys, inspector, Cull Settings, Pick Best, Delete
to Trash and Undo.

On Linux the shared app's gates are `cargo check` and `cargo test` for
`negs-library`, `negs-app` and `negs-gpui` on the workstation; CI still owns
clippy and the packaged app.
