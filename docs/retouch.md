# Retouch

Evoto-style portrait retouching on the edited photograph: skin, blemishes,
wrinkles, eyes, teeth, backdrop, dodge & burn and stray hair removal (beta),
as sliders in a **Retouch** inspector tab. The canvas shows the retouch
preview; **Save copy** writes `<name>-retouched.jpg` beside the original.

The feature is the optional RapidRetouch engine, not a reimplementation. It
is a Python sidecar, installed outside the Negs source tree, driven over its
JSON-lines protocol (`open`, then `render` per slider change).

## Licence

- Negs: GPL-3.0-only.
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

## Use

1. Open a photograph and edit it as usual.
2. **Retouch** › **Open this edit**: the engine loads the developed preview
   and renders it. The first open loads the models (about half a minute on CPU).
3. Move the sliders. The preview re-renders when you let go; one render runs at
   a time and the latest look waits.
4. **Save copy** writes the cropped, upright preview next to the original.

**Stray hair (beta)** runs the engine's `flyaways` tool plus LaMa in a second,
one-shot process after the render. It only sees smooth backgrounds near the
head, by design; over detailed backgrounds it leaves the strands alone.

## Limits

- This version retouches the **developed preview** (2048 px). **Save copy**
  follows the canvas crop and orientation, but not the paper border or the
  Export size. The normal Export path still renders full resolution without
  Retouch.
- Retouch is app state, not part of the film engine's edit session: the look and
  preview do not survive closing the photograph or restarting Negs. The engine
  and its models do.
- The preview is treated as sRGB by the engine. In a wide-gamut preview space
  (Display P3, Adobe RGB, ProPhoto, DaVinci) colours can shift in Retouch; use
  sRGB while retouching for now.
- The setup script and hair helper are embedded in the app binary, so **Set up
  Retouch** and the hair pass work outside a source checkout too (they still
  need `git` and `uv`).
- The engine's defaults are not neutral (eyes and full-strength backdrop), so
  the app sends only the groups a slider moved, with explicit zeroes elsewhere.
- The engine is AGPL-3.0-only; the models are not. Redistributing Negs with the
  engine inside would change the licence, which is why setup is a separate step.

## Credits

Retouch is built on [RapidRetouch](https://github.com/crispin81/RapidRetouch)
and its engine; the RapidOne plugin (`https://github.com/crispin81/RapidOne`)
is the reference integration. Model credits: BiRefNet (ZhengPeng7), LaMa
(advimman/lama, via the engine's checkpoints) and MediaPipe (Google).
