# Native Retouch Engine

## Problem

Export currently sends photographs with a Retouch look through the optional
RapidRetouch sidecar. Missing models, sidecar crashes, and per-photo failures
make otherwise valid Negs exports fail. AppImage builds must not require this
external runtime.

## Goal

Move Retouch execution into Negs Rust crates and keep export self-contained.
Retouch export must use the same native job, scratch, cancellation, progress,
and atomic publish path as every other edit.

## Scope

- Define native retouch operations and serialized edit contract.
- Select an open-source model/runtime with Linux GPU support and compatible
  research/non-commercial licensing before adding model downloads.
- Keep models optional for the Retouch tab, but never require them for normal
  export.
- Bound memory and process one photograph at a time.
- Preserve masks, undo, sidecars, progress, and export cancellation.
- Add CPU/GPU capability diagnostics; no silent external sidecar fallback.

## Acceptance

- AppImage exports photographs with no RapidRetouch installation or model
  directory.
- A photo with Retouch state cannot make a normal native export fail because a
  sidecar is missing or crashed.
- Native retouch output matches the preview within the documented tolerance.
- Headless harness exports RAW fixtures with and without Retouch state and
  records screenshots, timing, backend, and peak RSS.
- Focused Rust tests cover serialization, cancellation, model absence, GPU
  selection, and atomic destination publish.
