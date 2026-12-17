# Linux-native vision alternatives for photo culling

Research captured 2026-12-16 for an offline Rust/Linux culling app.

## Recommendation

Use a small, offline pipeline with independently replaceable models:

1. **Face detection:** OpenCV Zoo **YuNet** ONNX. It is lightweight, detects five
   landmarks, accepts small faces, and the model directory is MIT-licensed.
2. **Face geometry and eyes:** MediaPipe **Face Landmarker** if its task bundle
   licensing and C++/C API packaging are acceptable; otherwise derive eye aspect
   ratio (EAR) from YuNet's five points only as a weak fallback. Landmarker gives
   dense landmarks suitable for blink/closed-eye heuristics, but it is not itself
   a face embedding model.
3. **Embeddings:** OpenCV Zoo **SFace** is the most practical permissive-looking
   ONNX candidate, but perform a legal/provenance review before shipping its
   weights. OpenCV labels the model directory Apache-2.0, while open issues ask
   for clarification about upstream authorization and training data. Do not use
   public InsightFace/Buffalo weights for a distributable product without a
   separate license: InsightFace explicitly restricts them to non-commercial
   research.
4. **Clustering:** store normalized embeddings and cluster offline with cosine
   distance plus a deterministic connected-components/DBSCAN-like threshold.
   This keeps clustering independent of the model and avoids introducing a
   second large ML runtime.
5. **Saliency/subject:** start with OpenCV's classical saliency module for a
   model-free center/attention score; add an Apache-licensed ONNX object detector
   or segmenter only if culling tests show that classical saliency is inadequate.
   Subject detection and “best frame” scoring should remain separate signals.
6. **Runtime:** use Rust `ort` with the system or bundled ONNX Runtime for the
   primary path. Keep `tract` or another pure-Rust backend as a possible CPU-only
   fallback, but verify each selected model's operators and benchmark before
   committing to it.

This stack is fully offline after model installation. Ship pinned model files,
SHA-256 digests, preprocessing metadata, and license/NOTICE files; never download
weights during a cull or app startup.

## Candidate comparison

| Need | Candidate | License / distribution | Rust/Linux fit | Decision |
|---|---|---|---|---|
| Face detection | OpenCV Zoo YuNet | Model directory says MIT; ONNX files are published in OpenCV Zoo. | Direct ONNX through `ort`; no Python required. | **Recommended default.** |
| Face detection | InsightFace SCRFD | InsightFace code is MIT, but public pretrained model packages are non-commercial research only. | ONNX is technically easy; licensing is not suitable as default. | Research-only or separately licensed. |
| Face landmarks / eyes | MediaPipe Face Landmarker | MediaPipe source is Apache-2.0; official model card identifies Face Mesh model under Apache-2.0. Confirm exact `.task` bundle notices before redistribution. | Official Tasks APIs are strongest in C++/Python/Android/Web; Rust would need C API/C++ FFI or model extraction. | Good geometry option, integration work. |
| Face embeddings | OpenCV Zoo SFace | OpenCV Zoo directory says Apache-2.0. OpenCV issue tracker still records provenance/training-data questions. | ONNX, 5-landmark warp, CPU-friendly MobileFaceNet family. | **Candidate after legal review.** |
| Face embeddings | InsightFace ArcFace/Buffalo | Public pretrained weights are non-commercial research; commercial licensing is separate. | Mature ONNX pipeline and excellent quality. | Do not ship public weights by default. |
| Saliency | OpenCV Saliency (spectral residual / fine grained) | OpenCV is Apache-2.0; no neural model download for classical algorithms. | Native OpenCV or a small Rust implementation; CPU and offline. | **Recommended first pass.** |
| Subject/object detection | ONNX Model Zoo / Apache models | ONNX Model Zoo repository is Apache-2.0, but verify each model's own license and weights. | ONNX-friendly; model-specific postprocessing. | Add only after benchmark. |

## Face detection

### YuNet

OpenCV's official Zoo describes YuNet as a lightweight face detector with five
landmarks and reports WIDER Face validation results. The repository says its
model directory is MIT-licensed and provides ONNX files. The current README also
documents a dynamic-input model for variable-size inference.

Sources: [OpenCV Zoo YuNet README](https://github.com/opencv/opencv_zoo/blob/main/models/face_detection_yunet/README.md),
[OpenCV Zoo license](https://github.com/opencv/opencv_zoo/blob/main/LICENSE).

YuNet is a good culling detector because it can produce a face box and five
alignment points in one small inference. It does not provide identity embeddings,
dense eyelid landmarks, or a reliable closed-eye classification.

### SCRFD / InsightFace

SCRFD is technically attractive and the InsightFace stack exposes ONNX models,
but the project separates code licensing from model licensing. Its current
licensing documentation says the server and SDK are MIT while public model
packages are for non-commercial academic research. The model-zoo documentation
also says automatically and manually downloaded pretrained models follow that
restriction.

Sources: [InsightFace licensing](https://github.com/deepinsight/insightface/blob/master/server/LICENSING.md),
[InsightFace model zoo](https://github.com/deepinsight/insightface/blob/master/python-package/docs/model_zoo.md),
[InsightFace model package README](https://github.com/deepinsight/insightface/blob/master/README.md).

## Face embeddings and clustering

### SFace

OpenCV Zoo's SFace README documents ONNX MobileFaceNet instances, five-landmark
warping, and quantized variants. It says all files in that directory are Apache
2.0. That is materially better for product distribution than public InsightFace
weights, but the repository's own issue tracker contains unresolved questions
about original-author authorization and training data. Treat the Apache notice as
necessary, not sufficient, diligence.

Sources: [SFace model README](https://github.com/opencv/opencv_zoo/blob/main/models/face_recognition_sface/README.md),
[SFace license](https://github.com/opencv/opencv_zoo/blob/main/models/face_recognition_sface/LICENSE),
[OpenCV Zoo provenance question](https://github.com/opencv/opencv_zoo/issues/318).

For culling, embeddings need not become a cloud identity service. Keep them local,
associate each vector with the source identity and model/version digest, normalize
to unit length, compare cosine similarity, and cluster only within the user's
library. Rebuild clusters when the model, alignment, or threshold changes. Do not
mix vectors from different model contracts.

### InsightFace as a quality reference, not a default asset

InsightFace remains a useful quality and accuracy reference, and its ONNX-based
model packaging shows how to make offline bundles. However, its official terms
make public pretrained recognition weights non-commercial research-only. A
separately licensed model or a model trained and released under terms compatible
with Negs would be required for shipping.

## Eye and closed-eye detection

MediaPipe Face Landmarker is the strongest open alternative for geometry. The
official Tasks documentation shows local model-path loading and returns face
landmarks; the source exposes an Apache-2.0 license header. Dense landmarks allow
an eye-aspect-ratio or eyelid-distance score, which can be calibrated against
face scale and pose. Use it as a ranking signal (“eyes likely closed”), not as an
absolute reject rule: blur, occlusion, sunglasses, profile faces, and tiny faces
will produce uncertain scores.

Sources: [MediaPipe Tasks vision README](https://github.com/google-ai-edge/mediapipe/blob/master/mediapipe/tasks/web/vision/README.md),
[Face Landmarker Python source and license header](https://github.com/google-ai-edge/mediapipe/blob/master/mediapipe/tasks/python/vision/face_landmarker.py),
[MediaPipe Face Mesh model card](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Face%20Mesh%20V2.pdf).

MediaPipe is not a drop-in Rust crate comparable to `ort`: plan on a small C/C++
bridge if using the official task runtime, or export/use a compatible landmark
model through ONNX only after validating output parity. YuNet's five landmarks
are insufficient for robust blink detection, so the fallback should be explicitly
lower-confidence.

## Saliency and subject detection

OpenCV's saliency module supplies model-free algorithms such as spectral residual
and fine-grained saliency. They are cheap, deterministic, offline, and avoid
shipping another model, but they estimate visual attention rather than semantic
“main subject.” Use their heatmap to score subject occupancy, edge/texture focus,
and crop placement; do not describe the result as person/animal/object detection.

Source: [OpenCV saliency module documentation](https://docs.opencv.org/4.x/d8/d65/group__saliency.html).

If semantic subject boxes or masks become necessary, the ONNX Model Zoo is an
official collection of pretrained ONNX models under an Apache-2.0 repository
license. Each selected model still needs its own model-card/license check.
Prefer a small detector or segmenter with an explicitly permissive weight license;
avoid assuming that a repository license automatically covers every weight or
training dataset.

Source: [ONNX Model Zoo](https://github.com/onnx/models).

## Rust and ONNX integration

Microsoft publishes Rust bindings for ONNX Runtime. The official Rust README
identifies `onnxruntime-sys` as the low-level C API binding and licenses the Rust
bindings under MIT or Apache-2.0. The `ort` crate documents a higher-level Rust
API around ONNX Runtime sessions and can use other ONNX-compatible backends;
`tract` is the relevant pure-Rust alternative when its operator coverage matches
the model.

Sources: [Microsoft ONNX Runtime Rust bindings](https://github.com/microsoft/onnxruntime/blob/main/rust/README.md),
[`ort` documentation](https://docs.rs/ort/latest/ort/),
[`ort` project documentation](https://github.com/pykeio/ort),
[ONNX Runtime documentation](https://onnxruntime.ai/docs/).

Recommended integration boundary:

- one worker-owned inference session per model, initialized once;
- bounded/coalesced jobs keyed by source identity and analysis version;
- reduced image input for culling, with model-specific preprocessing recorded;
- no network access in the analysis path;
- model manifests containing filename, SHA-256, input contract, output contract,
  license, and attribution;
- outputs containing detector version/model digest so cached face boxes,
  landmarks, embeddings, and saliency scores can be invalidated deliberately.

## Risks and acceptance tests

Before adoption, test on a representative local set containing small faces,
profiles, backlit faces, glasses/sunglasses, group photos, children, scans, and
non-human faces. Measure false negatives separately from false positives. For
eyes, compare the score against manually labeled open/closed eyes across pose and
occlusion. For embeddings, test same-person clustering across age, lighting,
crop, and expression, while keeping all vectors local.

Do not ship a model merely because its source repository is MIT/Apache. Record
the exact weight URL, commit/release, checksum, model-card license, dataset
restriction, and any unresolved provenance question. If those facts cannot be
verified from first-party sources, the model is not a release dependency.
