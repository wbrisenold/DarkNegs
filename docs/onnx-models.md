# ONNX models for Masks

Masks › Subject, Background and Depth run a model on the photograph's
preview. Masks › Sky is estimated in the app and needs no model. Weights are
not in the repository and never in a sidecar.

## Where a model goes

The app takes the first file it finds, in this folder order:

1. `$NEGS_ONNX_MODELS`
2. `./models`
3. the app source tree's `models` folder
4. `~/.local/share/negs/models`
5. `models` beside the executable

| Source | File name, best first | Input | Output |
| --- | --- | --- | --- |
| Subject (person or object) | `ben3/ben3.onnx`, then `mobile_sam_vit_t.onnx`, then `u2net.onnx` | BEN3: NCHW float RGB 0–1 at 1024. Older graphs: ImageNet mean and deviation at the graph's side, else 320 | any tensor whose first plane is the mask |
| Depth | `depth_anything.onnx` | ImageNet mean and deviation, side 518 | as above |

BEN3 is the background matte: one image in, one alpha matte out. Background
inverts it. The SAM 2.1 encoder and decoder in
`sam2.1-hiera-tiny/` are promptable graphs and do not load through this
one-image path; point, path and box prompts are not enabled yet.

The segmentation model returns the salient subject, which is the person on a
portrait and the main subject in a group. That is why there is one Subject
control and no People button: the same model would make the same mask. An
older Mac sidecar's `people` layer still reads and shows as People. Sky needs
no model; see [the retouch studio spec](specs/retouch-studio.md).

A prompt-free graph is what the app feeds: one image in, one mask out. A
MobileSAM export that wants point or box prompts is a different graph and
does not load through this path; export the ViT-T encoder with a fixed prompt
inside, or use `u2net.onnx`.

## How inference runs

Built with `--features onnx`, `ort` 2.0.0-rc.15 links ONNX Runtime 1.31 at
build time from pyke's prebuilt archive, and inference runs in the process, off
the UI thread. The feature is off by default because pyke ships no prebuilt
runtime for `x86_64-apple-darwin`: ONNX Runtime dropped Intel macOS, and that
is this app's release target. Prebuilts exist for Linux x86_64, Windows x86_64
and macOS arm64.

Without the feature, the same call shells out to `python3` with the
`onnxruntime` package and the script embedded from `app/tools/masks_infer.py`.
To use `ort` on Intel macOS, compile ONNX Runtime from source and set
`ORT_LIB_PATH` (see ort.pyke.io/setup/linking).

Both paths apply the same source transforms (`background` inverts, depth
thresholds at 150, band 80–175, far below 105) and the same resize back to the
preview.
