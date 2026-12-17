# Fast, full-quality export

Status: approved by owner, ready-for-agent. Source: code and performance
review, 16 December 2026; scope expanded by owner 16 December 2026. Published
as issue #190. All acceptance criteria and verification below remain open.

## Problem Statement

The owner reports that exporting takes too long and is unusable, while image
quality must not drop. Four findings explain the gap between the current code
and a fast, faithful export:

1. **Tiled export waits on every tile.** Each tile is submitted to the GPU and
   waited on before the next tile is prepared. GPU execution, CPU tile
   extraction and preparation, readback, and output copying are serialized. The
   two-pass grain USM pass has the same wait-per-tile loop. On a large
   high-resolution export this pays every tile's latency in sequence.
2. **Bounded Fast exports silently develop at reduced resolution.** A tiled Fast
   export with a bounded long or short edge automatically caps the developed
   working frame at twice the fitted long edge and disables upscaling. A
   2048 px export from an 8192 px source develops at 4096 px and then shrinks to
   2048 px. That permanently discards source detail and changes the scale at
   which film grain, halation, and other film effects form. Export size should
   limit the finished file, not secretly downgrade the development. Removing
   the cap makes bounded exports develop more pixels than the capped path did,
   so the fast path must overlap GPU work for those exports too; bounding the
   output must not mean developing fewer pixels or piling up serial waits.
3. **Export preview work repeats on every UI repaint.** On each GPUI re-render,
   the exact-frame preview path resamples the displayed picture, composes the
   social frame, converts RGBA to BGRA, and creates a new render image even when
   the photograph, crop, orientation, format, and target size are unchanged.
   The persistent export stage and the Photos card both call this path at
   different display heights, and ordinary repaint activity can run it again.
   This is a UI-responsiveness problem, separate from file export wall time.
4. **Poisoned-lock recovery regressed.** The engine client's lock helper no
   longer follows its documented contract: it panics on a poisoned mutex
   instead of recovering the usable state. A worker thread panic while holding
   that lock can make later export requests abort. The same lint cleanup
   changed other locks that have documented recovery tests, so the regression
   is not isolated to one call site.

These defects conflict with fast export at the highest quality the selected
engine can produce. Speed must come from overlapped GPU work, bounded memory,
and cached preview pixels, never from reducing development resolution or
changing output bytes without a verified quality reason. File export throughput
and export-screen responsiveness are separate costs and must be measured
separately.

The first draft kept much of the export pipeline out of scope. The owner has
expanded the scope so the work can change adjacent export systems when that
makes export faster, more faithful, or safer; the full in-scope list is in the
Solution and Implementation Decisions. Expanded scope is not permission to
lower quality or file safety; it makes the quality and safety evidence more
important.

## Solution

Make Fast tiled export fast by overlapping GPU tile work across every tiled GPU
render branch, including bounded-fit, border, 16-bit, general, and grain-USM
pass 1 paths. Keep a small bounded number of tiles in flight and let a tile's
readback complete without waiting for tiles queued after it. Preserve the tile
grid, halos, auto-exposure metering, grain-USM sums, quantization, and
finishing order so tiled output equals whole-frame output for the same engine,
build, and settings. Keep byte identity where the pixel math and encoder stay
the same; any intentional quality-preserving change in the expanded scope must
carry before/after evidence and keep tile parity. Keep CPU fallback,
device-loss, timeout, and Cancel behavior safe.

Remove the automatic working-resolution cap from every export path. An export
develops at the photograph's real working resolution: source resolution at
Original, or the photographer's explicit Image Size target when one is set.
Requested long-edge, short-edge, and social-frame sizes apply only when the
finished photograph is fitted or composed into the output. Film simulation and
its effects therefore form at full working resolution, and bounded exports keep
their source detail. Fast export speed comes from tiled GPU overlap with bounded
memory; lossless pipelining may reduce other overhead, but bounded exports must
never drop pixels to meet a time target. Preview caching removes repeated work
from the export screen's repaint path; it does not replace file export
throughput work.

Cache the exact preview image by its complete inputs so a re-render with
unchanged inputs reuses the same image handle. The cache key covers the source
picture identity and render generation, crop rectangle and angle, orientation,
social format, target pixel dimensions, and border/finish state. Layout, theme
text, and labels stay outside the pixel cache. The persistent export stage and
the Photos card preview both hit the cache at their own sizes without evicting
each other. A changed input produces a fresh preview; the cache never shows a
stale or approximate frame. Replaced images go through the normal render-image
drop path.

Colour management, grain, halation, sharpening, JPEG/PNG/TIFF encoders,
borders, metadata, ICC and GPS handling, naming, destination safety, preflight,
batch journal and sidecar schema, a new GPU backend or graphics dependency,
driver-specific fast paths, changes to Reference CPU output, parallel export of
separate photographs in a batch, and background export queues are now in scope.
Use that freedom only where it makes export faster, more faithful, or safer.
Image quality must not drop. Originals, existing files, metadata, ICC, GPS,
edits, batch order, and cancellation guarantees must stay protected. Parallel
and background work must keep honest progress and recovery. The boundary is
concrete: the grain, halation, and sharpening modules, colour-management and
ICC pipelines, finishing, borders, and encoders may change; the core film,
print, and scan response mathematics (characteristic curves, spectral
sensitivity, and base tone/colour transfer equations) may not change without
an owner decision backed by quality evidence.

Restore poisoned-lock recovery for locks whose state remains usable after a
poison, beginning with the engine client helper. Its documentation and existing
test define recovery as the contract: a worker panic must not make later
export operations abort. Keep strict lint compliance for locks where poisoning
is a fatal invariant, with a reason on the narrow suppression, without turning
documented recovery into a panic.

## User Stories

1. As a photographer, I want a large Fast tiled export to finish faster without lowering quality and with byte identity wherever the pixel math is unchanged, so that exporting full-resolution photographs is usable.
2. As a photographer, I want every tiled GPU render branch, including bounded fit, border, 16-bit, general, and grain-USM pass 1 paths, to overlap GPU work, so that bounded exports do not stay serialized on the slow path.
3. As a photographer, I want tile N's readback to complete without waiting for tiles queued after it, so that overlap is real rather than waiting on the whole queue.
4. As a photographer, I want main-pass tile work to overlap CPU extraction, preparation, readback copy, and finishing work, so that GPU and CPU do not idle in turn.
5. As a photographer, I want the number of in-flight tiles bounded to a small window, so that overlap does not exhaust VRAM or RAM.
6. As a photographer, I want GPU device loss, readback failure, and timeouts to keep the current fallback and error behavior, so that a driver problem cannot hang or corrupt an export.
7. As a photographer, I want Cancel to stop a tiled export promptly between tiles and after in-flight work drains, so that I can abort a long export.
8. As a photographer, I want export timing fields to stay truthful while tiles overlap, so that measured export time reflects real wall time.
9. As a photographer, I want a bounded export such as 2048 px to develop at full source working resolution, so that fine detail survives instead of coming from a hidden 2x cap.
10. As a photographer, I want Original to use the source's pixels and Image Size to be my only intentional early resize, so that development resolution stays under my control.
11. As a photographer, I want the requested long or short edge to fit only the finished photograph, so that export size never silently changes development quality.
12. As a photographer, I want a small source never enlarged unless I chose Image Size enlargement, so that automatic upscaling does not surprise me.
13. As a photographer, I want crop extent to keep its current effect on an Image Size target, so that saved edits and crop projections do not shift.
14. As a photographer, I want crop, straighten, rotation, flip, border, and social framing applied to the full-quality development, so that the finished file matches what I asked for.
15. As a photographer, I want film grain, halation, and other film effects formed at the full working resolution, so that their scale and detail do not change with the output size.
16. As a photographer, I want single-photo, batch, social-frame, and retouch-base exports to share one working-resolution rule, so that the same photo keeps its detail on every path.
17. As a photographer, I want Fast to remain a quality-preserving engine and any Reference change to keep quality equal or better with evidence, so that choosing an engine never trades away detail unexpectedly.
18. As a photographer, I want a bounded full-resolution Fast export to remain usable, finishing in line with a full-size Fast export of the same photograph rather than falling back to a capped proxy, so that quality and speed hold together.
19. As a photographer, I want Fast preview reuse to accept only a preview developed at the matching full export resolution and never a capped or smaller proxy, so that saving a preview cannot quietly reduce quality.
20. As a photographer, I want the export preview to stay exact while the UI repaints, so that what I see is still the exact frame that will be written.
21. As a photographer, I want an unchanged export screen to reuse its preview image, so that hover, scrolling, ticks, or unrelated state updates cause no resampling, social composition, BGRA conversion, or new render image.
22. As a photographer, I want a crop rectangle or straighten angle change to invalidate the preview immediately, so that I never see a stale crop even though no new film render occurs.
23. As a photographer, I want quarter-turn and flip changes to invalidate the preview, so that orientation is always current.
24. As a photographer, I want changing the social format or display size to build the correct frame, so that I can compare named formats without stale pixels or thrashing between the stage and Photos card.
25. As a photographer, I want switching photos, loading a new render, or closing Export to invalidate the cache, so that I never see another photograph's pixels.
26. As a photographer, I want border and finish states that affect the shown frame to be part of the preview identity, so that the preview and exported file agree.
27. As a photographer, I want cached preview pixels to match the existing exact composition, including social frame cropping and resampling, so that caching does not change appearance.
28. As a photographer, I want replaced preview render images released through the normal drop path, so that repeated edits do not accumulate GPU textures.
29. As a photographer, I want loading and unavailable-preview states to stay as they are, so that the cache never invents a placeholder frame.
30. As a photographer, I want the engine helper to recover a poisoned lock, so that a worker panic does not make my later export requests abort.
31. As a maintainer, I want every lock with a documented poison-recovery contract to keep recovering and any fatal-poison suppression to carry a reason, so that the policy is explicit and reviewable.
32. As a maintainer, I want batch order, cancellation, and honest progress guarantees to stay intact while naming, destination safety, journal, and schema may improve with tests, so that faster export does not weaken delivery.
33. As a maintainer, I want new settings, sidecar fields, export options, or dependencies only when an in-scope need requires them and with migration and tests, so that scope growth stays safe.
34. As a maintainer, I want focused tests proving tile parity or unchanged-math byte identity, full working resolution, honest preview reuse, preview cache invalidation, and lock recovery, so that a future change cannot silently trade quality or responsiveness away.
35. As the owner, I want to see the built app export a large photo faster while keeping the preview responsive and the output faithful, so that I can accept the result on screen.
36. As a photographer, I want colour management changes to keep colours faithful and ICC profiles correct, so that a speed change never shifts appearance.
37. As a photographer, I want faster grain, halation, and sharpening to keep texture, detail, and edge quality, so that film look never becomes a speed trade.
38. As a photographer, I want JPEG, PNG, and TIFF encoder changes to write valid files with the intended format, bit depth, and quality, so that smaller files do not come from lower quality.
39. As a photographer, I want borders to stay geometrically and visually correct, so that faster composition does not move or recolour the frame.
40. As a photographer, I want metadata, ICC, and GPS data to stay accurate and intact, so that exported files keep the information I expect.
41. As a photographer, I want naming, destination safety, and preflight checks to protect originals and existing files on every new path, so that speed never causes overwrites or lost files.
42. As a photographer, I want batch journal and sidecar schema changes to keep edits, history, and recovery intact with migration, so that new schema features do not lose my work.
43. As a photographer, I want separate photographs in a batch to export in parallel without mixed outputs or duplicate names, so that a batch finishes faster on my hardware.
44. As a photographer, I want a background export queue that lets me keep working in the app while files export, so that I do not wait on the export screen.
45. As a photographer, I want honest progress, safe cancellation, and clear failures for background and parallel exports, so that I know what finished and what did not.
46. As a maintainer, I want a new GPU backend, graphics dependency, or driver fast path only with autodetection, safe fallback, and build and licence notes, so that speed work stays portable and compliant.
47. As a maintainer, I want any Reference CPU 64-bit output change documented with quality comparisons against the old Reference, so that the reference stays trustworthy.
48. As a maintainer, I want every expanded-scope change checked for pixel, colour, metadata, and file safety against the previous build, so that expanded scope does not hide regressions.
49. As the owner, I want the expanded scope to make export faster and more faithful without giving up quality or file safety, so that I can trust the result.

## Implementation Decisions

- **One working-resolution policy for every export path.** The single-photo
  export request, batch item request, batch worker request, social-frame
  export, and retouch base all stop applying any automatic working-size cap
  derived from the requested export edge. Export edge and pixel settings choose
  only the final fit; they never write a smaller development target or disable
  upscaling on the photograph's behalf. The existing user-controlled Image Size
  setting remains the only early-resize input, and cropping continues to affect
  its resolved target by the extent only. `io.upscale_factor` stays at 1 in the
  app, matching the Image Size contract. Remove the cap helper, its constant,
  and its call sites rather than leaving unused policy code.
- **Fast preview reuse stays honest.** A Fast export may still save the current
  preview instead of developing again only when all existing reuse conditions
  hold and the preview is genuinely at the full requested export working
  resolution. A preview produced under a smaller working size or proxy must be
  rejected; with no working-size cap, a bounded export reuses a preview only
  when the helper confirms full-resolution development for that export.
- **One bounded tile pipeline for all tiled GPU branches.** Replace every
  per-tile submit-then-wait loop with a shared in-flight scheduler: the fast
  8-bit sRGB branch, the 16-bit branch, the 8-bit general branch with border or
  colour conversion, the general f32 branch with fit or crop, and the two-pass
  grain USM pass 1. The CPU fallback path stays exact and may remain sequential.
  Default the in-flight window to two tiles (double buffering), with a small
  upper bound and a way to fall back to one tile if a backend cannot support
  concurrent submissions. Submit tile N+1 while tile N is executing, prepare
  the next tile's source buffer on the CPU while the GPU works, and consume
  completed readbacks in tile order.
- **Per-tile completion without queue-wide waits.** Waiting for tile N must not
  wait for tiles queued after N. The current native backend wait polls the
  whole device/queue, so simply submitting ahead and then using that wait still
  serializes. Extend the pending-chain/readback seam with a non-draining
  per-tile completion path: on native wgpu, poll without draining the queue
  until that tile's readback is mapped, with bounded timeout and device-loss
  checks, or use an equivalent backend-level per-tile readiness mechanism. Keep
  browser and other existing target contracts compiling and passing. On timeout
  or device loss, cancel or drain outstanding tiles and preserve the current
  CPU fallback/error behavior. A pure scheduler test double must be able to
  finish tile N while tile N+1 is still pending.
- **Exact tile semantics and bounded memory.** Preserve the tile grid, halo
  planning, auto-exposure metering frame and evaluation, global grain USM sums,
  clipping, quantization, and finishing order so overlapped tiles equal the
  whole-frame result. Where expanded-scope changes alter colour, grain,
  halation, sharpening, borders, or encoders, keep that tile parity and record
  quality evidence instead of silently loosening parity tests. Copy tile
  interiors in the same order. Keep the existing tile-size budgets and reuse
  the existing output accumulators. Bound in-flight memory to the default
  two-tile window, adding at most one extra tile working set over the
  single-tile baseline, and release readback and image-pool resources per tile.
  Lossless optimizations such as buffer reuse or overlapping finishing/copy
  work are allowed if needed for bounded full-resolution exports, but skipping
  tiles or pixels is not.
- **Export preview cache owned by the app's export state.** Keep the cache in
  the app's export preview state rather than inside a transient view helper.
  Because the preview path is called with an immutable app reference during
  render, wrap the small cache in interior mutability and share it between the
  persistent stage and the Photos card. The key includes the source picture
  identity and render generation, crop rectangle and angle, orientation turns
  and flip, selected social format, target display pixel dimensions, and any
  border/finish state that changes the shown frame. The model revision alone is
  not a safe key because crop, orientation, and border changes redraw the
  canvas without bumping the render revision. On a hit, return the same render
  image handle and dimensions without resampling, social composition, BGRA
  conversion, or render-image allocation. On a miss, run the existing exact
  composition once and store the result. Keep a small bounded set of entries
  (at least one for the persistent stage height and one for the Photos card
  height) so the two previews do not thrash. Keep the canvas whole-image cache
  first where it already applies, and cache the fallback shown-pixels path too.
  Theme text, labels, and layout stay outside the cached pixels and are rebuilt
  each render. Queue replaced images into the app's pending-drop list and drain
  it with `window.drop_image` during the app's render, alongside existing
  thumbnail/canvas drops; clear entries when Export closes or the source/preview
  is unavailable.
- **Poisoned locks keep their documented recovery behavior.** The engine client
  lock helper returns the inner guard after poisoning, matching its comment and
  existing test, so a helper worker panic does not abort later export
  operations. Audit other lock helpers and call sites for the same documented
  recovery contract and existing tests; restore recovery where the state is
  documented as usable after poisoning. Where poisoning is intentionally fatal
  for an invariant, use a narrow reasoned expectation or suppression rather
  than a blanket lint change. Do not alter unrelated lock semantics.
- **Expanded scope decisions.** Use the expanded scope only where it makes
  export faster, more faithful, or safer, and record quality and safety
  evidence for every changed area. In-scope effect work covers the grain,
  halation, and sharpening modules, colour-management and ICC pipelines,
  finishing, borders, and encoders. Core film, print, and scan response
  mathematics (characteristic curves, spectral sensitivity, and base
  tone/colour transfer equations) remains out of scope; if a fix needs to
  change those equations, stop and request an owner decision with evidence.
  - **Colour management, ICC, and image effects.** Colour management, grain,
    halation, and sharpening may be optimized, parallelized, moved to the GPU,
    or corrected. Keep visual quality equal or better: compare 100% crops,
    colour targets, gradients, skin tones, high-contrast edges, grain texture,
    and halation; record objective metrics and visual evidence. Keep ICC
    profiles accurate and embedded where the output format expects them. Do not
    trade colour accuracy or effect quality for speed.
  - **Borders and encoders.** Borders may be composed faster, but geometry,
    colour, opacity, and rounding must match the chosen settings. JPEG, PNG,
    and TIFF encoders may be tuned or parallelized for speed; files must remain
    valid, with the selected format, bit depth, subsampling, metadata, and
    quality intent. Verify decoded fidelity and file-size/quality tradeoffs
    against the baseline. Encoder settings that visibly lower quality are not
    allowed.
  - **Metadata, ICC, and GPS.** Metadata, ICC profile, and GPS writing may be
    reworked for speed or correctness. Preserve valid fields and orientation,
    avoid corruption or silent loss, and test exports with real metadata, ICC,
    and GPS fixtures. Intentionally changed handling must be documented and
    must keep expected fields and privacy controls intact.
  - **Naming, destination safety, preflight, journal, and schema.** Naming,
    conflict handling, destination safety, preflight, batch journal, and
    sidecar schema are in scope to support faster and parallel export. Keep
    originals and unrelated files protected; publish atomically; handle
    collisions, permissions, and disk space accurately; keep journal states and
    crash recovery accurate; provide backward-compatible schema migration that
    preserves edits and history. Any schema change needs versioning and tests
    for old sidecars.
  - **Parallel batch export and background queues.** Separate photographs in a
    batch may render concurrently with bounded workers and memory, and export
    may continue in a background queue while the user works in the app. The
    app's export flow state owns the queue, worker pool, progress, and journal;
    batch workers receive one photo job each, a single serialized journal writer
    records outcomes, and preflight reserves each destination name once before
    workers start. Keep existing observable batch behavior: selection order sets
    queue order; names and results keep deterministic item order and numbering;
    one Cancel stops new work, asks running photos to stop at a safe boundary,
    keeps completed files, publishes no partial files, marks unfinished items
    cancelled, and returns to idle after a safe drain. The active queue stays
    visible and reachable after navigating away from Export, shows each photo's
    queued, running, complete, failed, or cancelled state with honest progress,
    and isolates a failed photo so later photos continue. On app close, stop
    safely or mark unfinished journal items interrupted; on restart, recover or
    report them without duplicating completed outputs. Do not write output for
    the same photo or destination concurrently without locking and conflict
    checks.
  - **GPU backend, dependencies, and driver fast paths.** A new GPU backend,
    new graphics dependency, or driver-specific fast path is allowed when the
    current backend cannot meet the acceptance bar without lowering quality.
    Keep a working fallback when the fast path is unavailable; detect support
    at runtime; record dependency, licence, and build implications; do not
    require a GPU for unit tests; keep existing platform targets compiling
    under their documented contracts.
  - **Reference CPU 64-bit output.** Changes to Reference output are allowed
    only to fix correctness, improve parity, or improve quality. Compare new
    Reference output with the previous Reference on representative photographs
    and record quality evidence. Update golden references deliberately; do not
    let Fast and Reference drift apart without documentation.
- **Documentation and invariants.** Module docs and comments must state the
  pipelined tile and preview-cache behavior accurately. Remove stale comments
  that describe automatic export working-size capping. Keep existing safety
  and data guarantees. Export request shapes, preferences, sidecar fields,
  command-line behavior, UI options, or dependencies may change only for an
  in-scope need, with migration, focused tests, and updated docs.

## Testing Decisions

- Tests assert observable invariants, not timers or private implementation
  details: tile parity or unchanged-math byte identity, export request
  resolution and fit arguments, preview-cache hit/invalidation and render
  count, honest Fast preview reuse, and lock recovery.
- **Tiled export parity seam.** Existing integration tests are prior art: GPU
  tiled output must remain byte-identical to whole-frame output; CPU tiled
  output must stay identical across tile grids with grain USM and glare; Fast
  grain must stay seamless across grids; export-to-file must match whole-frame
  save with finishing and metadata; compact RAW sensor handling must match full
  decode. Extend them with forced small multi-tile grids covering bounded fit,
  border, 16-bit, and general paths plus two-pass grain USM, so the overlapped
  scheduler is exercised and output stays byte-identical. For in-scope colour,
  effect, or encoder changes, keep tiled-versus-whole-frame byte identity at
  the same engine and settings; when deliberate output changes occur, update
  goldens or comparisons with before/after quality evidence and record the
  decision. Add a pure scheduler
  unit test with a fake pending-tile double proving multiple tiles are in
  flight, tile N can finish before tile N+1, tiles drain in order, the window
  is bounded, and no tile is submitted or dropped twice; this must run without
  a GPU.
- **Resolution-policy seam.** Test the export request builders headlessly for
  large sources with bounded long-edge, bounded short-edge, full-size, explicit
  Image Size, heavy crop, and unknown source size cases. Assert that single,
  batch, and worker Fast paths do not inject or lower `photo_long_side_px`, keep
  `upscale_factor` at 1, preserve final fit arguments, honor an explicit Image
  Size target, preserve crop-extent semantics, and never enlarge a small
  source. Replace the old cap unit tests with these regression tests. Add an
  export-to-file case that develops a tiled bounded export at full working
  resolution and compares it with the whole-frame reference followed by the
  same fit resize. Add a Fast preview-reuse test that rejects a preview
  developed at a smaller or capped working size and accepts only a preview at
  the matching full export resolution; keep the existing GPU-capped-preview
  test passing.
- **Preview-cache seam.** Keep cache key computation and preview rendering in a
  small helper so tests do not need a full app window or GPUI render pass. Use
  tiny synthetic pictures and assert: repeated calls with identical inputs
  return the same cached image handle without recomposition; a change to
  picture identity/generation, crop rectangle, crop angle, orientation turns,
  flip, social format, target dimensions, or border produces a fresh image; the
  pixels equal the existing shown-pixels plus social-composition result; the two
  target sizes used by the export stage and Photos card coexist; crop and
  orientation changes invalidate even when the model render revision is
  unchanged; and replaced images reach the pending-drop queue. Existing
  `export_card` and color-display tests show the style for app unit tests, and
  the app test target runs headlessly under Xvfb in CI.
- **Lock-recovery seam.** Keep `a_poisoned_lock_still_works` in the shared app
  engine tests and `a_poisoned_lock_does_not_panic` in the app facts tests
  passing. They poison the mutex, then require the next call to succeed
  normally. Cover the engine helper path without mocking the whole app if a
  focused request test is practical.
- **Parallel, background-queue, and persistence seam.** Test the export flow
  through a fake worker/job seam without real GPU exports: queue order follows
  selection order, workers run separate photos concurrently within bounds,
  destination names are reserved once without collisions, journal writes are
  serialized and schema migration preserves old sidecars and edits,
  completion/failure/cancel updates stay ordered and honest, cancel stops new
  work and leaves no partial files, crash/close recovery marks unfinished items
  interrupted, and restart does not duplicate completed outputs. Keep
  metadata, ICC, and GPS checks on real fixture exports for each supported
  JPEG/PNG/TIFF format, bit depth, subsampling, and compression choice. CUA
  Driver observes a multi-photo background export while navigating away and
  back, cancelling, and closing/reopening the app.
- **Timing, quality, and screen verification.** Record the benchmark on one
  named Linux verification host with a release build and a representative
  multi-tile photograph of at least 20 MP (record source path, dimensions,
  CPU/GPU model, build mode, tile count, backend, requested output size, and
  settings). Run the pre-change baseline and the new build with identical
  inputs and settings; use the median of three runs and compare `pass1_ms`,
  `render_ms`, and `elapsed_ms`. For quality, compare decoded outputs: if
  pixels and encoder are unchanged, require byte identity; for any
  expanded-scope change, provide 100% crop comparisons, objective checks for
  colour, detail, grain, halation, sharpening, and encoding, and metadata, ICC,
  and GPS field checks showing no quality loss. Run `./bin/tpl build` and
  `./bin/tpl check`, plus the focused Rust tests required by the touched crates
  under the repository's CI/local toolchain policy. Because the app preview
  path changes, run the built Linux app in isolated headless Sway: open Export on a
  large photograph, change social format, crop, straighten, rotate, and flip,
  confirm the preview updates exactly with no stale or blank frames, trigger
  normal repaint activity, and export a bounded Fast file. If parallel or
  background export is implemented, also observe a multi-photo batch and a
  background queue in the built app. Record commands, screenshots, timings, and
  results in the ticket or audit. A build or unit test is not a screen pass.

## Acceptance Criteria

- [ ] Every tiled GPU render branch (fast 8-bit, 16-bit, general border/colour, general fit/crop, and grain-USM pass 1) uses the shared bounded in-flight scheduler, with per-tile completion that does not wait for later queued tiles.
- [ ] Scheduler tests prove at least two tiles in flight, ordered drain, bounded window, and no duplicate or dropped tiles; existing GPU/CPU parity tests pass, and the new forced multi-tile bounded-fit case is byte-identical to whole-frame reference plus the same fit resize.
- [ ] Resolution-policy tests prove single, batch, worker, and social-frame exports keep full working resolution with no automatic cap, preserve explicit Image Size, fit arguments, crop-extent semantics, and no-enlarge behavior; Fast preview reuse rejects a smaller or capped preview and accepts only matching full-resolution development.
- [ ] On the named Linux host, release build, and recorded multi-tile fixture of at least 20 MP, the median of three runs for the full-size Fast tiled export shows `render_ms` at least 15% lower and `elapsed_ms` lower than the pre-change baseline. Output quality passes the gate: byte-identical when pixel math and encoder are unchanged, or before/after crop, metric, colour, and metadata evidence showing no quality loss when expanded-scope changes alter output. The bounded 2048-edge Fast export develops at full working resolution and its `elapsed_ms` is at most 1.25x the new full-size Fast export `elapsed_ms` on the same host and fixture, including finishing/resample overhead. If the full-size reduction is below 15%, profile and fix the overlap rather than lowering pixels.
- [ ] Peak memory with the default two-tile window stays within the single-tile baseline plus one tile working set; device-loss, readback-timeout, and Cancel behavior remain tested or observed.
- [ ] Preview-cache tests prove unchanged repaint reuses the same `Arc<RenderImage>` with zero recomposition, every key input invalidates the cache (including crop and orientation while the model render revision is unchanged), both preview sizes coexist, pixels equal the uncached exact path, and replaced images are queued for drop.
- [ ] `a_poisoned_lock_still_works` and `a_poisoned_lock_does_not_panic` pass, the engine helper recovers a poisoned lock, and any other documented recovery lock keeps its behavior.
- [ ] Every expanded-scope change to colour management, grain, halation, sharpening, borders, or JPEG/PNG/TIFF encoding has before/after quality evidence (100% crops, colour targets, metrics) showing equal or better quality and no new artifacts; tiled output still matches whole-frame output for the same engine and settings.
- [ ] Metadata, ICC, and GPS tests show accurate fields, profiles, and orientation with no corruption or silent loss for each supported JPEG/PNG/TIFF format, bit depth, subsampling, and compression choice; actual encoder output validates and decodes with the expected properties, and any intentional handling change is documented.
- [ ] Naming, destination safety, preflight, batch journal, and sidecar schema tests pass, including collision, permission, disk-full, cancel, crash-recovery, and old-sidecar migration cases; originals and existing files stay protected and edits and history survive migration.
- [ ] Parallel batch and background export tests prove separate photos run concurrently within bounded resources; outputs, deterministic names, queue order, journal, progress, failure isolation, and cancellation stay correct; a job survives navigating away from Export and remains visible; no partial or mixed files are published; close/restart recovery marks interrupted items and does not duplicate completed files; the built app stays responsive while a background export runs.
- [ ] Any new GPU backend, graphics dependency, or driver fast path has runtime detection, a tested fallback, and recorded build and licence notes; unit tests still run without a GPU.
- [ ] Any change to Reference CPU 64-bit output has documented quality comparisons against the previous Reference and updated reference fixtures with evidence.
- [ ] `./bin/tpl build` and `./bin/tpl check` pass; focused Rust tests pass under repository policy; local isolated headless Sway confirms the built app's exact preview updates and smooth repaint behavior and exports a bounded full-resolution file; commands, screenshots, and timing numbers are recorded in the ticket or audit.

## Out of Scope

- Changing the core film, print, or scan response mathematics (characteristic
  curves, spectral sensitivity, and base tone/colour transfer equations). Any
  effect or colour work that would alter those equations needs an owner
  decision.
- Cloud export.
- Any change to the observable batch ordering or cancellation guarantees defined
  above; parallel and background work must preserve them.
- Redesigning the export workspace, restoring or changing Carousel, adding
  presets, or changing export controls and defaults.
- Lower-quality preview proxies, temporary reduced-resolution previews, or
  automatic downscaling of bounded exports.
- Broad lock-policy changes outside locks with a documented recovery contract
  or existing recovery test.

## Further Notes

- Provenance: code review dated 16 December 2026. Findings: P1 serialized GPU
  tile submission and waiting; P1 automatic cap on non-full-size Fast tiled
  exports; P2 repeated social export preview composition on UI re-render; P2
  poisoned-lock recovery regression in the engine helper. Owner priority: fast
  export without sacrificing image quality. Owner expanded scope and approved
  this spec on 16 December 2026; the scope list is in the Solution and
  Implementation Decisions above.
- Relevant current behavior: Fast export tiles above 20 million source pixels,
  so the automatic cap affects tiled bounded exports including social frames.
  The preview has two call sites during Export (persistent stage and Photos
  card) at different heights, both currently rebuilding pixels on every
  render. Crop, straighten, orientation, and border edits do not bump the
  model's render revision. The backend pending-chain abstraction already
  separates submit from finish/readback, but its native wait is queue-wide;
  per-tile completion is required for true overlap.
- The existing `docs/image-size.md` contract remains the reference for
  user-chosen early resizing and enlargement. Keep it consistent with the
  removal of automatic export capping.
- Coordinate with the continuing Alcedo parity work on preview and JPEG
  rendering where colour, grain, and encoder changes overlap. This spec owns
  the export-path speed and quality findings above.
