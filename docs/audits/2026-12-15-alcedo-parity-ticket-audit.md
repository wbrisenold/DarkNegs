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
| #161 02 preview/JPEG rendering | Not started. No audit matrix. |
| #162 04 global-defaults source | Audit inputs read only. No matrix, no code. |
| #163 11 canvas drag release | Matrix below. Sections below 10/10. In progress. |
| #164-#175 | Blocked by open blockers; not started. No audit matrix. |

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

## Overall result

Both audited tickets stay open and `in-progress`. Neither scores 10/10 in
every section. The same findings apply to the ticket issues #160 and #163.
No app behaviour is verified until CI runs the tests and the owner checks the
screen.
