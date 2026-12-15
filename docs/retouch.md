# Retouch

Evoto-style portrait retouching on the edited photograph: skin, blemishes,
wrinkles, eyes, teeth, backdrop, dodge & burn and stray hair removal (beta),
as sliders in a **Retouch** inspector tab. The canvas shows the retouch
preview; **Export…** opens Quick Export and reruns the look at the chosen
export size. The tab links to **Masks › Erase**, which fills a painted object
with the same engine's inpainting model (LaMa). It stores a preview fill for
display and the brush strokes; Export reruns the fill at export size, so a
small erased object stays sharp. The feature runs the optional RapidRetouch engine. It is a Python
sidecar, installed outside the Negs source tree, driven over its JSON-lines
protocol (`open`, then `render` per slider change, and `export` for a file).

A native 1:1 port is starting in `retouch-native/`, a separate AGPL-3.0-only
workspace. It opens JPEG and TIFF files, converts embedded ICC profiles to
sRGB, and renders the default look. CMYK JPEG works; CMYK TIFF returns a
not-supported error. Active retouch settings are not ported yet and return a
not-implemented error; `histogram` and `faces` stay null. `ping`, `models`,
`accept_licence`, `forget`, `presets`, `save_preset` and `delete_preset` also
reply; `forget` has no session store yet. The app still starts the Python
engine; the native sidecar is not wired in yet.

## Licence

- Negs: AGPL-3.0-only.
- RapidRetouch engine: **AGPL-3.0-only**. It is a separate program in the
  user's data folder (`~/.local/share/negs/retouch`), not linked or shipped
  with Negs. Do not commit it into this repository.
- Model weights: permissive, downloaded separately.

## Models

All four models the engine needs, from the engine's own manifests:

| Model | Use | Licence |
| --- | --- | --- |
| BiRefNet HR | subject/background mask | MIT |
| LaMa (big-lama) | inpainting (removals, stray hair) | Apache-2.0 |
| MediaPipe Face Landmarker | face/eye/mouth regions | Apache-2.0 |
| MediaPipe selfie multiclass | face-skin and body parts | Apache-2.0 |

`rapidretouch-engine prepare` downloads them into
`~/.local/share/rapidretouch/models` (about 640 MB): the BiRefNet Hugging
Face cache, `lama/big-lama.pt`, `face_landmarker/face_landmarker.task` and
`selfie_multiclass/selfie_multiclass_256x256.tflite`.

## Setup

From the repo root:

```sh
scripts/setup_retouch.sh
```

It clones RapidRetouch at the pinned commit into
`~/.local/share/negs/retouch/RapidRetouch`, `uv sync`s the engine (CUDA when
`nvidia-smi` exists, else CPU), and runs `prepare` for the four models. It
needs `git`, `uv` and Python 3.12 (uv fetches it). The Retouch tab's **Set up
Retouch** runs the same script.

The app also uses `NEGS_RETOUCH_ENGINE` (an engine folder or the
`rapidretouch-engine` binary) and, in a source checkout, `.work/RapidRetouch/engine`.

The native sidecar is standalone. Build and test it from the repo root:

```sh
cargo build --release --manifest-path retouch-native/Cargo.toml
cargo test --manifest-path retouch-native/Cargo.toml
```

The golden harness compares its previews with the Python engine. Source
images at or below 2048 px on the long edge must match exactly. Larger
photographic images use one tolerance after the 2048 px resize: maximum
channel delta 3. The app stays on Python until the retouch tools are ported and
the owner accepts the previews.

## Use

1. Open a photograph and edit it as usual.
2. **Retouch** › **Open this edit**: the engine loads the developed preview
   and renders it. The first open loads the models (about half a minute on CPU).
3. Move the sliders. The preview re-renders when you let go; one render runs at
   a time and the latest look waits. The look is saved with the edit.
4. To remove an object, open **Masks**, paint over it and press **Repair ›
   Erase**. The engine fills the paint and the result is saved in the edit;
   Export composites it at the export size. Erase is the AI path; Heal and
   Clone need no engine.
5. **Export…** opens Quick Export for this photograph, even when another
   selection is active. The batch engine first develops a base at the chosen
   size (16-bit TIFF; 8-bit when Low memory export is on), the retouch engine
   reruns the look on it, and the chosen format, depth, colour space and
   social frame are encoded once from that result.

**Stray hair (beta)** runs the engine's `flyaways` tool plus LaMa in a second,
one-shot process after the render. It only sees smooth backgrounds near the
head, by design; over detailed backgrounds it leaves the strands alone.

## Pro presets

The Retouch tab has four one-click starting points modelled on the PM action
pack: **Beauty**, **Portrait**, **Full body** and **Auto D&B**. The buttons show
before the preview and enable after **Open this edit**. They set only the skin
or dodge & burn values; eyes, mouth, backdrop and hair keep their settings.
Tune the sliders after a preset. A preset and Reset are each one undo step.

**Check skin** switches the canvas to an inverted grey view, like the pack's
check layer. Uneven tone and blotches show as bright patches. **Normal view**
returns to the retouched picture. The check is view-only; export keeps the
normal look.

The pack's layer stack, painted masks and Liquify are not imported. Use Masks
for local work, and the Dodge & burn sliders for shaping. The tab keeps its own
preview and export path.

## Limits
- The **canvas preview** is the developed preview (2048 px). Quick Export does
  not use that preview: it develops the base again at the chosen size and
  reruns the look there, with the crop, orientation and paper border.
- **Masks › Erase** shows a preview fill and keeps its brush strokes. Export
  renders the uncropped source at full size, reruns the fill there and cuts a
  full-size patch, so a small object stays sharp. It needs the engine at
  export: without it the export says so instead of falling back to a soft
  preview fill. Six painted areas run per press; the status names any left,
  which need their own mask.
- The look is saved in the edit, so it survives closing the photograph. The
  preview itself is rebuilt when you open Retouch again.
- **Stray hair (beta)** is a preview pass. It runs the `flyaways` helper on the
  2048 px preview and is not part of the engine's `export`, so Quick Export
  writes the other sliders and leaves the strands.
- A batch export starts one retouch engine and reuses it for every retouched
  photograph. The first one waits for the models to load.
- The preview is treated as sRGB by the engine. In a wide-gamut preview space
  (Display P3, Adobe RGB, ProPhoto, DaVinci) colours can shift in Retouch; use
  sRGB while retouching for now. Quick Export passes the developed base with
  its embedded profile, so the exported file keeps the chosen colour space.
- The setup script and hair helper are embedded in the app binary, so **Set up
  Retouch** and the hair pass work outside a source checkout too (they still
  need `git` and `uv`).
- The engine's defaults are not neutral (eyes and full-strength backdrop), so
  the app sends only the groups a slider moved, with explicit zeroes elsewhere.
- Negs and the engine are both AGPL-3.0-only. The engine is still a separate
  program with its own source and setup; the app does not vendor it.

## Credits

Retouch is built on [RapidRetouch](https://github.com/crispin81/RapidRetouch)
and its engine; the RapidOne plugin (`https://github.com/crispin81/RapidOne`)
is the reference integration. Model credits: BiRefNet (ZhengPeng7), LaMa
(advimman/lama, via the engine's checkpoints) and MediaPipe (Google).
