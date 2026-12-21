# Native Retouch Engine

## Problem

Retouch is paused after exports failed while reading full-size TIFF
intermediates (`Memory limit exceeded`). Legacy Retouch values must not reach
photo sidecars or native exports while the native implementation is rebuilt.

## Goal

Rebuild Retouch execution inside Negs Rust crates. Native exports must stay
self-contained while Retouch remains paused.

## Scope

- Define native retouch operations and serialized edit contract.
- Select an open-source model/runtime with Linux GPU support and compatible
  research/non-commercial licensing before adding model downloads.
- Keep Retouch disabled until native processing is ready; normal exports never
  call its sidecar or create Retouch TIFF intermediates.
- Remove legacy Retouch values from photo sidecars; preserve all other edits.
- Bound memory and process one photograph at a time.
- Preserve masks, undo, sidecars, progress, and export cancellation.
- Add CPU/GPU capability diagnostics; no silent external sidecar fallback.

## Acceptance

- AppImage exports photographs with no RapidRetouch installation or model
  directory.
- Native exports succeed with legacy Retouch data in an input sidecar and do
  not create Retouch intermediate files.
- Sidecar decoding drops legacy Retouch values; sidecar writes omit them.
- Native retouch output matches the preview within the documented tolerance.
- Headless harness exports RAW fixtures with and without Retouch state and
  records screenshots, timing, backend, and peak RSS.
- Focused Rust tests cover serialization, cancellation, model absence, GPU
  selection, and atomic destination publish.
