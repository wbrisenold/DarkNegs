# Alcedo parity ticket audit

Date: 2026-12-15. Reference: Alcedo Studio 0.3.8, `zidage/AlcedoStudio`,
source read on 2026-12-15:

- `alcedo_studio/src/ui/edit_viewer/view_transform_controller.cpp` and
  `.hpp` (pan/zoom press, move, release, shared view transform);
- `alcedo_studio/src/ui/alcedo_main/qml/EditorComparisonView.qml` (shared
  viewport input and divider grip);
- `alcedo_studio/src/include/ui/alcedo_main/album_backend/editor_ai_mask_tool.hpp`
  (tool stages, error/preview error, Retry, Cancel, people list, pointer
  press/move/release/cancelPointer);
- `alcedo_studio/src/ui/alcedo_main/qml/EditorAiMaskPanel.qml` (Close,
  model-set state, People list, Feather/Expand, error badges, Retry, stage
  progress bar, working border, Confirm);
- `alcedo_studio/src/ui/alcedo_main/qml/EditorMaskRangeSection.qml` (range
  section above mask controls);
- `alcedo_studio/src/app/ai_mask_segmentation_service.cpp` (sidecar
  timeouts for load/start/decode/task/end/unload).

Scope: the Alcedo parity ticket backlog (#160-#175) after the first ticket
cycle. Code commits `b0c504c1` (#163) and `588084d8` (#160) are local only and
not pushed. No ticket is closed. The quality gate in ticket 16 says no ticket
is marked complete, updated as complete, or closed while any section is below
10/10.

## Backlog audit state

| Ticket | Audit state |
|---|---|
| #160 01 mask recovery | Matrix below. Sections below 10/10. In progress. |
| #161 02 preview/JPEG rendering | Matrix below. Sections below 10/10. In progress. |
| #162 04 global-defaults source | Matrix below. Sections below 10/10. In progress. |
| #163 11 canvas drag release | Matrix below. Sections below 10/10. In progress. |
| #164 03 carousel preview | Matrix below. Sections below 10/10. In progress. |
| #165-#175 | Blocked by open blockers; not started. No audit matrix. |

## #163 Stop canvas dragging on pointer release

### 1. Alcedo comparison shared zoom/pan and pointer lifecycle

Alcedo `ViewTransformController` starts a pan drag on press
(`HandlePanPress`), moves while `dragging_` is true (`HandlePanMove`), and
clears `dragging_` on left or middle release (`HandlePanRelease`). Other
buttons do not end it. `EditorComparisonView.qml` lets wheel, drag and double
click reach the viewport; only the divider grip has its own `MouseArea` drag.

Negs now ends canvas pan and split drags in one idempotent
`CanvasState::end_view_drag` (`app/src/canvas.rs:395`) called by zoom, fit,
actual-size and view-restore (`app/src/canvas.rs:365-392`). The root mouse-up
and mouse-out call `canvas::pointer_up` (`app/src/main.rs:2393`) and compare
`mouse_up`. Compare press state drops through `CompareView::cancel_drag`
(`app/src/compare_view.rs:148`) and `compare_view::end_drag`
(`app/src/compare_view.rs:804`).

Finding: missing runtime proof. The paths are implemented but no local test
or screen check ran. Alcedo's single-click zoom toggle has no Negs equivalent
(not changed; existing Negs double-click behavior stays).

Score: 8/10. Corrective action: push commit `b0c504c1`, confirm CI runs the
new tests, and let the owner check pan, split, prompt and compare drags end on
release and focus loss. Re-audit result: not yet.

### 2. Pointer exit coverage

Negs drops gestures on:

- left-button release and mouse-out: `app/src/main.rs:1887`, `2393`;
- window activation loss: `observe_window_activation` at
  `app/src/main.rs:484`;
- Escape: `app/src/main.rs:1583`;
- a move without the left button held: `app/src/main.rs:1839`;
- zoom, fit, actual size, restore view: `app/src/canvas.rs:365-392`;
- compare leave and toggle: `app/src/compare_view.rs:813`, `824`.

`NegsApp::cancel_pointer_drags` (`app/src/main.rs:1522`) also ends crop drags,
the angle slider, inspector resize and inspector drags.

Finding: coverage is broad and matches the ticket list, but behaviour is
unverified. No gap found in the code paths read.

Score: 7/10. Corrective action: owner screen check of release, focus loss,
Escape, zoom, compare toggle and multi-button input. Re-audit result: not yet.

### 3. Regression coverage

Added tests in `app/src/canvas.rs`:
`zoom_and_view_reset_end_pan_and_split_drags` and
`cancel_and_release_drop_every_canvas_gesture` cover zoom/fit/actual/restore
actions, release idempotence, and cancel dropping pan, split, prompt flags,
brush stroke and pressed target.

Finding: no test covers compare drag cancellation, focus loss or Esc, and no
test has run. `scripts/warm_build_gate.py` blocks local `cargo test`; CI has
not run because the commit is unpushed.

Score: 5/10. Corrective action: add compare drag cancel coverage, push, and
require green CI before any closure. Re-audit result: not yet.

## #160 Repair mask inference broken-pipe recovery

### 1. Alcedo AI mask reference

Alcedo `EditorAiMaskTool` runs segmentation on a worker thread with a
non-empty busy stage. The panel shows a Close action ("Close without saving"),
model-set state plus "Open AI Models", a People list with per-person
include/exclude, Feather and Expand sliders, error badges, Retry, Confirm, a
stage progress bar (indeterminate for model runs), and a working border.

Negs default build (feature `onnx` off) runs the Python helper from
`app/src/masks_ai.rs`; the optional `onnx` feature runs in-process and ignores
the cancel flag (`_cancel` parameter). Negs has status text, error alerts,
Cancel while running, and no stage progress bar.

Findings: no stage or indeterminate progress; no working border; `onnx` path
ignores cancellation. Score: 6/10. Corrective action: add stage text/progress
while `masks_ai.running`; honour the cancel flag in the `onnx` path; keep
per-person selection tracked by #142. Re-audit result: not yet.

### 2. Broken pipe, worker exit and timeout recovery

Implemented in `app/src/masks_ai.rs`:

- `run_helper_once` (`masks_ai.rs:625`) starts the worker with piped
  stdin/stdout/stderr, writes the image on its own thread, drains stdout and
  stderr on threads, polls `try_wait` every 25 ms, kills and waits on cancel
  or the 180 s timeout.
- `run_helper_with_retry` (`masks_ai.rs:734`) retries once after a broken
  pipe or a wait error. Other errors are returned at once.
- Errors include the helper's stderr (`masks_ai.rs:718-727`).

Finding: the timeout kill and the one-time retry have no unit test. Only
broken-pipe retry is covered indirectly by the early-exit stderr test. Score:
7/10. Corrective action: add tests for timeout kill and retry-once, push, and
wait for CI. Re-audit result: not yet.

### 3. Cancellation and cleanup

`AiState.cancel` is a fresh `Arc<AtomicBool>` per run. `cancel_running`
(`masks_ai.rs:48`) sets the flag, clears `pending_sam`, and updates status.
The inspector shows `mask-cancel` while running (`app/src/inspector.rs`).
A cancelled result sets "Mask inference cancelled." without an error alert;
the child is killed and waited on.

Finding: the sky detection run and the optional `onnx` path do not check the
cancel flag. Score: 7/10. Corrective action: check cancel in both paths so the
Cancel control always stops the status shown as running. Re-audit result: not
yet.

### 4. Saved masks, add/subtract, people, feather/expand, ranges

Existing capabilities from the earlier mask/export work: masks stored as
sidecar PNGs and rendered without the model; SAM add/subtract prompts and
point/path/box tools; Feather 0-50 px and Expand -50 to 50 px persisted in
sidecars and applied in the engine; Luminance/Hue range bars, typed fields,
softness and saturation threshold with sidecar keys and engine gating.
People selection uses one BEN3 matte with no per-person include/exclude list.

Scores: saved masks 8/10 (unverified UI); add/subtract 8/10 (unverified UI);
feather/expand 8/10 (unverified UI); range restrictions 8/10 (unverified UI);
people selection 4/10 (per-person list absent, tracked by #142 which needs a
decision). Corrective action: owner check for the verified features; decide
#142 for per-person selection. Re-audit result: not yet.

### 5. Model failures and actionable recovery

Missing models return a status and note naming the file and model folders
(`masks_ai.rs:127-147`). Helper stderr reaches the error message. There is no
Retry control for a failed mask run and no link from the panel to Settings ›
AI Models (tracked by #145).

Score: 5/10. Corrective action: add a Retry control for a failed run and link
the missing-model message to AI Models. Re-audit result: not yet.

### 6. Tests and verification

Added unit tests in `app/src/masks_ai.rs`:
`a_worker_that_exits_early_reports_its_stderr` and
`a_cancelled_worker_stops_and_says_so` (`masks_ai.rs:775-800`). They are
gated to `not(feature = "onnx")`.

Finding: tests did not run locally (`scripts/warm_build_gate.py` blocks
`cargo test`), commit `588084d8` is unpushed so CI has not run, and the panel
was not opened. Score: 4/10. Corrective action: push, confirm CI runs the
tests, and have the owner check broken-pipe recovery and Cancel in the app.
Re-audit result: not yet.

### #160 re-audit after fixes (2026-12-15)

Changes landed in the working tree:

- `masks_ai` keeps `MaskRun` retry state, resets cancel per run, shows the
  running stage in `status_line`, checks cancel after sky detection, and adds
  an actionable hint when helper stderr reports `ModuleNotFoundError`.
- `sky::detect_with_cancel` stops the scan early on cancel; `masks_onnx`
  accepts the cancel flag and checks it before model load, after input prep,
  after encoder run and before/after decoder run.
- Inspector mask panel now shows the running block with stage text, an accent
  working border, a track progress indicator and Cancel; failed runs show a
  Retry button; the panel footer has Open AI Models, which opens Settings on
  the AI Models page; missing-model notes name Settings › AI Models.
- Added tests: timeout kill, broken-pipe retry-once success, sky cancel,
  onnx cancel before model load (feature `onnx` only), alongside the earlier
  early-exit and cancel tests.

CUA Driver UI checks on the built app (Wayland capture, desktop input because
Hyprland has no input plugin in this driver build; `CUA_DRIVER_RS_ENABLE_WAYLAND=1`):

- launched `app/target/release/Negs` with a copied sample photograph;
- started Subject inference with a deliberately sleeping fake `python3`: the
  panel showed the `ONNX: Subject…` stage, accent working border, progress
  track and Cancel; clicking Cancel stopped it, removed the running block,
  showed `Mask inference cancelled.` and left no helper process;
- with the real helper failing on missing `numpy`: the alert showed the
  helper stderr; Retry re-ran the inference and failed again; Open AI Models
  opened the Settings window on the AI Models page; with an empty `HOME`,
  Subject showed the missing-model alert and panel status for
  `ben3/ben3.onnx`; after the rebuild the helper error also showed the
  `Install python3 onnxruntime` hint;
- Sky added a layer on the copied photograph: overlay, `Sky added · 39% of the
  frame.`, a `.negs` sidecar beside the copy, and the Feather/Expand and
  Luminance/Hue range controls appeared.
- Screenshots saved under `docs/screenshots/` and linked in `README.md`:
  `masks-inference-running.png`, `masks-inference-retry.png`,
  `masks-inference-cancelled.png`, `masks-model-missing.png`,
  `settings-ai-models.png`, `masks-sky-layer.png` and `masks-edge-range.png`.

Updated honest scores: Alcedo reference 9/10 (onnx feature not built locally);
broken-pipe exit/timeout recovery 9/10 (tests added, not yet run); cancellation
and cleanup 9/10 (python cancel and sky/onnx flag checks present; onnx feature
and sky cancel unit test not run); saved masks and mask controls 9/10 (sidecar,
Sky layer, edge/range controls and missing-model/Retry UI checked; People still
uses one matte and per-person selection remains #142); model failures 10/10
(missing model alert, retry, Open AI Models link and rebuilt helper hint all
screen-checked); tests and verification 7/10 (UI checks done; unit tests
blocked locally by the warm build gate until CI runs). No section reaches
10/10 in every category yet, so #160 stays open and `in-progress`.

## #162 04: Define one global-defaults source and precedence

### 1. Alcedo comparison: settings, history, presets and project

Alcedo `RawImportLookSettings` (`alcedo_studio/src/app/raw_import_look_settings.cpp`)
stores new-import defaults in QSettings under `import/look/exposureEv`,
`saturationPercent`, `toneCurvePreset`, `drtMethod` and `lensCorrection`.
`Read()` validates each stored value and falls back to the product default per
field when a key is missing or invalid. `Reset(field)` and `ResetAll()` remove
keys so the next `Read()` gives the product default. The settings model
(`raw_import_look_settings_model.cpp`) keeps pending and loaded values,
exposes `load`, `apply`, `resetRow` and `resetAll`, and writes only changed
rows. `pipeline_document_history.cpp` keeps history edits as document-owned
`PipelineEditBatch` commits with a document default grade identity.

Negs saves Settings immediately rather than through a pending/apply model.
Its prefs had separate new-photo film/paper keys, output-tone/film-format/
spectral keys, and the saved global reset baseline with its keep groups.

### 2. Competing sources and precedence

Before this change: `new_photo_params()` read Settings new-photo values but not
the saved baseline; `reset()` read engine defaults plus the saved baseline but
not Settings new-photo values; `library_defaults()` applied only output tone;
`inspector_view::Params` read engine defaults plus baseline.

Now `crates/negs-app/src/defaults.rs` defines `GlobalDefaults::resolve` with
one order, low to high: engine defaults, Settings new-photo defaults, saved
global reset baseline. The baseline wins for kept groups and records each
Settings value it overrides in `conflicts`; `conflict_note()` names them;
`PRECEDENCE` exposes the order. `Model::global_defaults()` resolves one set
from engine `self.defaults`, Settings new-photo values and
`prefs.global_reset`; `new_photo_params()`, `reset()`, `library_defaults()`
and `new_photo_stocks()` read it. Settings setters now refresh the library and
inspector through one helper. The Settings hint states that a saved Global
Reset default wins for the groups it keeps.

Tests added: three in `defaults.rs` cover settings overriding engine defaults,
baseline overriding with conflicts, and equal values with no conflict;
`global_defaults_resolve_settings_and_baseline_conflicts` in `model.rs` covers
open, Reset, conflicts, precedence and baseline win. They are unrun locally
because `scripts/warm_build_gate.py` blocks `cargo test`; `./bin/tpl build`
passed with the change.

Findings: `inspector_view::Params.defaults` still points at engine defaults
plus baseline, so Settings new-photo defaults are not shown as row defaults or
unmodified rows. The Settings UI shows one static precedence hint, not the
per-conflict `conflict_note()`. There is no pending/apply per-field settings
model like Alcedo's. Reset still keeps the current photo's film and paper
unless the baseline keeps those groups.

Scores: Alcedo comparison 7/10; one source and precedence 8/10; reset and
persistence 7/10; conflict inspectability and UI 5/10; tests and verification
5/10 (build passed; unit tests unrun; UI unverified because CUA Driver could
not see the app window). Re-audit result: not yet.

## #161 02: Make preview and JPEG rendering fast and high quality

### 1. Alcedo reference

- `GraphImageCache` (`alcedo_studio/src/include/edit/runtime/graph_image_cache.hpp`)
  keeps one current published GPU result per graph value keyed by required
  revision and representation; it counts content hits and revision,
  representation, missing and writer-busy misses, reuses pooled textures,
  set-aside views and drops stale published results.
- `EditorRenderCoordinator` (`editor_render_coordinator.hpp`) owns coalesce
  and single-flight scheduling: three fixed quality slots (Interactive,
  Quality, Detail), same-slot submit replaces the pending entry and emits
  `Replaced`, selection is interactive > quality > detail, detail regions wait
  in their own target with a fair turn delay and cancel APIs; results include
  `Replaced`, `Cancelled`, `Reused` and `PresentationSuspended`.
- `EditorRenderIntent` carries `view_region` for detail frames and a cancel
  token; `PreviewPerformance` records timed stages in a bounded ring only
  when enabled.
- `ExportQueue` (`export_queue.cpp`) keys entries by element and image,
  publishes per-item status keys, keeps failures for retry and removes
  succeeded items.

### 2. Preview cache and coalescing

Negs keeps the helper's resident GPU pipeline, source decode and kept render
output keyed by input, source generation, film, paper, params, preview limit,
interactive scale, working size and dimensions (`spektrafilm-native/src/main.rs`).
A repeated matching request reuses the kept output. The app has a lossless
startup preview cache (`rendered_preview.rs`), single-flight `schedule_render`
with pending coalescing, and Settled/Drag/Quick frame steps
(`render_step`, `reuse_key` for post-only reuse).

Finding: no per-node GPU graph cache with revision invalidation, no separate
quality slots, and no mid-render scheduler cancellation like Alcedo. Score
6/10. Corrective action: add node/result cache reuse and cancellable detail
work where measurements show it pays; test cache hits and cancellations.

### 3. Visible-region computation

`app/src/canvas.rs` computes the visible source region when zoomed to at least
100% and caches a padded display tile with a 25% pan margin; the model render
request has no view-region field, so detail frames of a zoomed photo do not
render only the visible region like Alcedo's `view_region`. Score 5/10.
Corrective action: add a detail render path with a frozen view region and
compare its timings with the current display tile path.

### 4. JPEG dimensions and quality

Helper `Render` resolves photo/crop/border/fit dimensions; `Command::Save`
runs `save_options.check`, crop, flip/rotation, border, fit and colour space
conversion before `save_image_with_options`. `encode_jpeg_rgb8` validates
quality 1..=100 and buffer size; the export card clamps quality to the UI
range. Added test `jpeg_encoder_keeps_dimensions_and_checks_quality` in
`crates/spektrafilm-io/src/save.rs` (unrun locally).

Measurements, release build, Linux x86_64, Intel Core i7-9750H (12 threads),
helper `target/release/spektrafilm-native`, sample `Morning Coast.jpg`
(1248 x 832), film `kodak_portra_400`, paper `kodak_endura_premier`:

| Case | Wall | Reported | Pipeline | Output | Notes |
| --- | ---: | ---: | ---: | --- | --- |
| Warm helper, first full render | 459.3 ms | 455.1 ms | 142.0 ms | 1248 x 832 | wgpu GPU, warm_film 750.8 ms first |
| Same process, second identical render | 26.5 ms | 22.9 ms | reused | 1248 x 832 | 22.9 ms cached reply |
| Fresh process, first full render | 943.4 ms | 939.1 ms | 392.5 ms | 1248 x 832 | no warm |
| Interactive scale 0.5 | 82.0 ms | 77.7 ms | 2.2 ms | 624 x 416 | cached pipeline |
| Changed exposure, full render | 152.4 ms | 148.4 ms | 2.0 ms | 1248 x 832 | cached pipeline |
| Save JPEG quality 80 | - | - | - | 1248 x 832 | 270,111 bytes, matches render size |
| Save JPEG quality 101 | - | - | - | rejected | "JPEG quality must be between 1 and 100" |

Finding: dimensions and quality pass at the helper seam; no focused CI regression
test had run before this added test, and end-to-end app timings were not
measured because CUA Driver could not see the app window. Score 7/10.
Corrective action: run the new test in CI and measure open-to-first-frame from
the app.

### 5. Export progress and failure explanations

Negs batch runs journal per-item status and reasons, publish progress words
and fraction in the status line and panel, support cancel after the current
item, resume unfinished runs and offer failed items for retry; single export
shows progress seconds and named errors. Finding: no screen check, and some
failures surface raw error chains (`{error:#}`), which are precise but not
always a plain explanation. Score 7/10. Corrective action: add plain summary
lines ahead of engine error details and check the panel with CUA Driver.

### 6. Tests and verification

Release build passed. Engine timings above are engine-only measurements from
the built helper; local `cargo test` is blocked by the warm build gate, so the
new defaults and JPEG tests are unrun. CUA Driver daemon started, but X11
reported no top-level windows and desktop capture failed with `X11 GetImage`
error; the app process ran with no visible window to the driver. UI stays
unverified. Score 5/10.

## #164 03: Share Develop preview with carousel slides

### 1. Alcedo comparison: shared renderer and preview ownership

AlcedoStudio has no social/carousel slide compositor in the source read. Its
closest shared-render path is one editing graph: `GraphImageCache`
(`alcedo_studio/src/include/edit/runtime/graph_image_cache.hpp:38`) caches the
current graph output and `EditorRenderCoordinator` owns coalesced quality
slots. Comparison zoom/pan uses one shared `ViewTransformController`
(`alcedo_studio/src/ui/edit_viewer/view_transform_controller.cpp:13`) and
`EditorComparisonView.qml` divider grip.

Negs carousel preview and export now share one `compose_bitmap`
(`app/src/carousel_export.rs:340`): engine develop through
`export_item_to_with_handle`, then `social::render_slide_reporting` and
`compose_photo` (`crates/negs-app/src/social.rs:308`). `slide_render_key`
(`social.rs:356`) hashes project format, slide layout and photo edit state;
preview caches per slide are keyed by it, stale previews are cancelled, and
`set_preview` (`carousel_export.rs:406`) downsamples through the active
display profile with `resample_and_color_manage_bgra`. Export reuses the
keyed cached bitmap when it matches (`carousel_export.rs:312`), otherwise runs
the same `compose_bitmap` path.

Findings: preview and export share the bitmap path and key, and the screen
flow showed a matching 9:16 preview and 1080 × 1920 export. Alcedo has no
carousel analogue for a 1:1 feature comparison. `compose_photo` keeps an
unused `_background` argument and `compose_export` still passes white, though
no bars are drawn. Score: 8/10. Corrective action: document the deliberate
carousel deviation in the codebase notes, remove or repurpose the unused
background parameter, and add a preview/export parity regression test.
Re-audit result: not yet.

### 2. Slides render at load, format change and export

CUA Driver screen check on the release build, Wayland backend
(`CUA_DRIVER_RS_ENABLE_WAYLAND=1`), isolated `HOME`/`XDG_DATA_HOME`/
`XDG_CONFIG_HOME` under `/tmp/negs-drive`, fullscreen app at 1440 × 900
(Hyprland `hl.dsp.window.fullscreen`):

- Source: portrait CR3 copied from the drive at
  `/run/media/ken/CanonA005/DCIM/100CANON/0K8A8982.CR3` to
  `/tmp/negs-drive/drive-portrait.CR3` (82 MB, 8191 × 5463 EXIF
  `LeftBottom`; app displayed portrait with Canon EOS R5 C ISO 250).
- Opened Export Studio with `ctrl+shift+e`, Photos → Continue, Output →
  Carousel → Continue to Format. Format showed Post preview full-bleed; a
  click at desktop (912, 368) selected Story, wrote `"format": "story"` to
  `project.json`, and rendered a full-bleed 9:16 photo in the canvas with
  `SLIDE 1080 × 1920`.
- Review showed `PNG · 1080 px`, file `01 drive-portrait`, `1080 × 1920 Slide`.
  Export button at desktop (1112, 427) wrote
  `/tmp/negs-drive/01-untitled-carousel-drive-portrait.png` (3.0 MB) and
  `.negs-carousel-project-6b21f6d5-7b0c-0.json`; status read
  `Wrote 1 carousel slide to /tmp/negs-drive.` PIL check: size (1080, 1920),
  `white_edge_fraction 0.0`, all nine sampled border/center pixels are photo
  colors, not white or black bars. The exported image matches the Story
  preview framing.

Findings: load, format switch, inside crop and 1080 × 1920 export verified on
a portrait drive CR3. Not rechecked in this pass: live exposure/mask edit
propagation into the carousel preview, window resize (only fullscreen
1440 × 900), multi-slide queues, solid/video/layer slides. Score: 8/10.
Corrective action: check edit propagation, resize, multi-slide and layer
slides, and add an automated preview/export parity test. Re-audit result: not
yet.

### 3. Export Studio and Settings overlay click-through

Export overlay (`app/src/export_card/shell.rs:62`) now has `.occlude()` and
stops left/right mouse-down and scroll propagation. Settings no longer opens
a separate window that the compositor tiles: `settings_window::render`
(`app/src/settings_window.rs:1264`) draws a centered floating card over an
occluding dim scrim inside the main app window, with the close button in its
title band, Escape close, and explicit focus through
`settings_focus_pending` (`app/src/main.rs:1716,1778`).

CUA checks (Wayland desktop input session `t164c`, fullscreen build):

- Export Format overlay open: clicked desktop (1300, 646) over the right
  white-balance picker behind the card; `1 edit` and `As Shot` stayed
  unchanged. Earlier overlay check at desktop (1250, 699) over exposure while
  Settings/Export had been opened left exposure at `0.00` and left the edit
  count unchanged.
- `ctrl+,` opened Settings as a centered floating card inside the only
  `negs` Hyprland client, not a tiled second window. Defaults and Speed tabs
  were clicked and persisted; Escape closed the card. A click at desktop
  (1280, 699) over the exposure slider while Settings was open left exposure
  at `0.00` and edit count unchanged.

Findings: click-through is fixed and screen-checked for both overlays. There
is no automated hit-test regression, and `SettingsView` still has an unused
`measured` field warning. Score: 9/10. Corrective action: add an automated
pointer-blocking check and remove the unused field warning. Re-audit result:
not yet.

### 4. Crop fills from inside and keeps the slide format

`social::compose_photo` (`crates/negs-app/src/social.rs:308`) cover-crops the
developed photo to `SlideFormat::pixels()` with Lanczos3 resampling instead of
letterboxing on the slide background; `batch::message` now says `Cropped to
fill a W × H <Title> frame, in 8-bit sRGB.` Crop format lock lives in
`CropSession.lock_ratio` (`crates/negs-app/src/crop.rs:675`): `ratio()` returns
the locked ratio (`crop.rs:705`), `choose`/`orient`/`set_custom`/`reset` ignore
shape changes (`crop.rs:752-790`), and `update` skips orientation swap
(`crop.rs:738`). The crop panel shows `Slide · 1080 × 1920` and the locked
shape hint, hides aspect choices (`app/src/crop_view.rs:571-593`) and disables
orientation turns (`crop_view.rs:565`). `Crop in Develop` calls
`lock_ratio(1080, target_height)` (`app/src/export_card/carousel_editor.rs:413`).

CUA check: clicking `Crop in Develop` at desktop (1018, 487) closed the flow
and opened Develop crop with `Slide · 1080 × 1920`, no aspect buttons, dimmed
Orientation, crop size `4608 × 8192`, and status `Crop locked to the slide
format (1080 × 1920). Drag or resize the crop inside it.` Dragging inside the
crop from desktop (630, 450) to (700, 450) moved the crop right and kept
`4608 × 8192` (9:16). Done at (1320, 862) returned to Develop with the same
locked status; reopening Export flow still had Story selected and rendered a
full-bleed 1080 × 1920 frame; final export PNG was 1080 × 1920 with no bars.

Findings: Story lock and inside-photo move verified, along with full-bleed
preview and export. Other formats' locks were not rechecked in this pass.
Unit tests `photo_fills_the_frame_by_cropping_inside_and_preview_is_a_downscale`
and `slide_render_fits_the_photo_and_fills_a_solid` (`social.rs:1217,1230`)
were updated but did not run locally. Score: 9/10. Corrective action: add a
focused `lock_ratio` test, run the updated tests in CI, and check each format's
lock and Reset behavior. Re-audit result: not yet.

### 5. Crop and format speed in Export Studio

`carousel_export::options` (`app/src/carousel_export.rs:447`) now selects
`ExportEngine::Fast` for social preview and export instead of Reference.
Preview cancellation uses `social_preview_handle`, keyed cache avoids stale
rerenders, and export reuses the matching cached preview bitmap. Before this
change every Post/Story/crop change spawned `spektrafilm-f64 process …
--long-edge 1440` for over 60 seconds on the 82 MB CR3. After the change, no
`spektrafilm-f64` process ran during the Story format switch or export.

Observed timing on this host (Linux x86_64, Intel Core i7-9750H, release
build, 1440 × 900 fullscreen, 8191 × 5463 portrait CR3): initial Format canvas
was still `Rendering slide…` at 3 s after entering Format and complete by the
next 4 s check; the later Story format-click render was still busy at 1.28 s
(capture time) and complete by the next check about 2 s later (under ~3.5 s
from click, screenshot overhead included); export from the matching cached
slide bitmap wrote its 3.0 MB PNG inside the 1.5 s poll loop. These are
end-to-end app observations, not engine-only timings.

Findings: the minute-long Reference stall is gone and format/crop export
usage is interactive. Initial cold Format preview still took roughly 6–7 s,
and repeated crop resize cycles were not timed. Score: 8/10. Corrective
action: measure engine-only and repeated crop-change timings, and consider a
faster interactive preview path while keeping export exact. Re-audit result:
not yet.

### 6. Tests, build and verification

`./bin/tpl build` passed (exit 0; release binary rebuilt with warnings only),
and `./bin/tpl check` passed 27/27. CUA Driver UI checks above used the built
`app/target/release/Negs` and the portrait drive CR3; screenshots were kept in
`/tmp/negs-drive/` outside the repository. Existing/updated tests:
`slide_photo_options_size_to_the_slide_long_edge` (`carousel_export.rs:473`),
`photo_fills_the_frame_by_cropping_inside_and_preview_is_a_downscale` and
`slide_render_fits_the_photo_and_fills_a_solid` (`social.rs:1217,1230`), and
`render_key_changes_with_edits_format_and_slide_layout` (`social.rs:1482`).
They cover format sizing, inside-crop output and cache-key invalidation.

Finding: local `cargo test` is blocked by `scripts/warm_build_gate.py`, the
worktree is unpushed so CI has not run these tests, there is no dedicated
unit test for the new `locked` crop guards, and UI verification is manual CUA
only. Score: 6/10. Corrective action: add the lock test, push and require
green CI, then perform a fresh CUA screen pass for the unverified cases above
before any closure. Re-audit result: not yet.

## Overall result

All five audited tickets (#160, #161, #162, #163, #164) stay open and
`in-progress`; #164's working-tree audit matrix is above with every section
below 10/10. None scores 10/10 in every section. CUA Driver screen checks
passed for the #164 flow on the portrait drive CR3, but local unit tests
remain blocked by the warm build gate and no CI run has verified them.
