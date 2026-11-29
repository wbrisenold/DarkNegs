# Intel performance audit

Issue #32: reduce Negs overhead while preserving the current feature set and image quality.

## Host and measurement limits

- MacBookPro15,1, Intel Core i7-9750H at 2.60 GHz, 16 GiB RAM, x86_64.
- macOS 15.7.9 (24G830).
- The Negs app and its native renderer were already running during the initial gate and focused benchmark. These measurements are useful diagnostics, not an isolated or general hardware guarantee.
- No personal photographs were used for the focused benchmark.

## Existing regression gates

At source revision `962bc938`, the optimized Rust meter test passed in 0.28 s for its synthetic 4000 × 3000 RGB input and reduced meter image. This is engine-only test time, not app launch or end-to-end image editing. It is below the existing 500 ms ceiling. The test runs with the release profile and x86_64 Apple Darwin target.

The optimized Rust preview-detail test passed. It checks preview dimensions/detail and does not time the user-visible app workflow.

The Swift RAW preview XCTest could not run. The app target compiled, but the test target failed with `no such module 'XCTest'`; this machine has Command Line Tools selected and no full Xcode installation.

## Ranked findings

1. **Thumbnail scheduling repeated work — confirmed source hotspot; targeted synthetic measurement improved.** Each completed thumbnail pumps the Library scheduler again. The old scheduler rescanned the folder, accumulated every off-screen eligible item, copied that list into an ordered list, then sorted all candidates by distance even though only the first few missing thumbnails could fill the free helper slots. The nearby prefetch path separately built and sorted a short list. This work is control-plane scheduling in Swift, so it does not support a language rewrite.
2. **Edited-thumbnail file checks — possible smaller opportunity, not changed.** Presence checks and ImageIO reads both query the filesystem in their respective workflows, but call sites do not establish a redundant same-request check strongly enough to justify weakening missing-file handling.
3. **Cull analysis and color-processing paths — unranked pending Intel runtime profiles.** Static complexity or per-pixel code alone is not evidence that these are user-visible bottlenecks. No algorithm or image-quality shortcuts were made.
4. **Language replacement — no measured case.** The largest confirmed issue here is repeated Swift-side list construction and sorting. The current Swift UI/Rust processing split stays in place.

## Change and focused measurement

The thumbnail scheduler now visits catalog indices outward from the same center, retaining the existing before-first tie order. It processes visible candidates first and stops its initial scan after it has found all visible items and the open item. It then visits only as many outward candidates as needed to fill idle thumbnail helpers. The neighboring prefetch operation and the PhotoAspects ordering operation share the streaming traversal, with each retaining its original tie direction. No image-processing algorithm, preview dimension, saved edit, or user-facing feature changed.

A temporary release-mode Swift harness compared the previous full-scan/build/sort strategy with the new lazy strategy using a synthetic warm visible-thumbnail cache, 21 visible entries, an open item at catalog center, and three available thumbnail slots. Each row is the median of 11 paired runs. The selected task order matched in every case.

| Catalog entries | Previous strategy | Lazy traversal | Diagnostic speedup |
|---:|---:|---:|---:|
| 10,000 | 0.837 ms | 0.316 ms | 2.65× |
| 50,000 | 4.232 ms | 1.503 ms | 2.82× |
| 100,000 | 8.140 ms | 2.873 ms | 2.83× |

This isolates thumbnail priority scheduling. It excludes file I/O, image decoding, UI scheduling, and thumbnail development, so it is not an end-to-end Library performance claim. The live app and renderer were running on the host, so repeat it in a quiet app session before using it as a release benchmark.

## Validation and remaining limits

- A standalone Intel Swift harness compared both tie-breaking directions and early-stop prefixes over 10,270 count/center/stop combinations; all passed.
- The Negs Swift app target built successfully in debug mode after the change and was promoted to the canonical app path. The app and native helper both verified as x86_64; the helper was rebuilt with the current Rust source and the bundle was re-signed. An existing unrelated warning remains in camera white-balance adoption.
- `git diff --check` passed.
- Permanent XCTest coverage was added for outward ordering, tie behavior, and early stopping, but XCTest execution is blocked by the missing Xcode XCTest framework.
- The existing Intel RAW meter and 38% preview regression gates pass on this host. The meter measured 0.12 s engine-only for the synthetic 4000 × 3000 input in the optimized x86_64 test binary.
- The app's interaction benchmark previously reported a few fast "released → full frame" results while status still showed a 999 × 1332 interactive proxy. Those samples were invalid and are excluded. The benchmark now waits for `showsSettledFrame`, reports a settled-frame metric, and has a longer process timeout so a full-resolution render cannot be mistaken for a proxy frame.
- A fresh run of the corrected standalone-window benchmark did not reach its ready checkpoint, so this pass has no valid paired end-to-end comparison for the grain lookup candidate. The candidate was therefore removed; its exact-output test passed, but the available renderer samples did not demonstrate a speedup. Keep only the separately measured thumbnail scheduler change. The synthetic scheduler microbenchmark is not a substitute for a paired real-window comparison.
- Swift XCTest execution remains blocked because the selected Command Line Tools do not provide `XCTest` (`no such module 'XCTest'`).
