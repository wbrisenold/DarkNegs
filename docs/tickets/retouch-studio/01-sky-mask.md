# 01 · Sky mask and one Subject control

Status: `ready-for-human`. The code is in the working tree; CI runs the unit
tests and isolated headless Sway checks the screen.

## Outcome

Masks › Selection lists **Sky** beside New brush, Subject, Background and the
depth bands.

- **Sky** estimates the mask from the preview: blue and pale colour, a
  top-of-frame prior, a texture penalty, a region grow from the top edge, a
  short-gap close for a thin wire and a soft edge. A wide branch stays out. A
  warm sunset or a white wall can miss; the brush corrects it. It adds a `sky`
  layer and reports the share of the frame. No model and no download.
- **Subject** is the one person-or-object control. It runs the installed
  segmentation model (`mobile_sam_vit_t.onnx` or `u2net.onnx`) and adds a
  `subject` layer. The tooltip says the model finds a person, an animal or an
  object; a group gives the main subject.
- The former **People** button is removed: it asked for the same model and
  made the same mask as Subject. A `people` layer from an older Mac sidecar
  still loads and keeps its label, its corrections and its place in the list.

Both new layers are normal mask layers: Invert, Remove, the four corrections
and the overlay work unchanged.

## What changed

- `MaskSource` gains `Sky` (`sky`). `People` stays readable for Mac sidecars,
  with no control that makes one.
- New pure `sky` module in `negs-app` with the detector and its tests.
- The Masks panel drops the duplicate People button, keeps Subject with an
  honest tooltip, and keeps the model status line.
- Sky reports "No sky found" instead of adding an empty layer.

## Acceptance

- A blue sky over grass selects the sky and leaves the grass.
- An overcast sky over a dark building selects the sky.
- A frame with no sky adds no layer and says so.
- A thin wire over a blue sky is closed back into the mask; a wide branch is not.
- A blue object low in the frame stays out.
- Selection shows one Subject button and no People button.
- A sidecar with a `people` layer shows it, with its corrections, after a
  reopen; nothing offers to make another.
- Console: `cargo test -p negs-app sky` in CI.

## Files

- `crates/negs-app/src/sky.rs`
- `crates/negs-app/src/masks.rs`
- `crates/negs-app/src/lib.rs`
- `app/src/masks_ai.rs`
- `app/src/inspector.rs`
