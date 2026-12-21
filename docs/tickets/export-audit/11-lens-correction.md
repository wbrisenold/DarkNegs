# Add lens and chromatic-aberration correction path

## Evidence

`crates/spektrafilm-io/src/raw/flashraw_decoder.rs:1-8` states lens corrections are unsupported. No export dialog or engine path exposes geometric distortion, vignetting, or chromatic-aberration correction.

## Why it matters

Premium RAW output commonly corrects lens-specific optical defects. Film rendering cannot recover geometry or color fringing after export.

## Smallest change

Define lens correction capability and profile source. Add optional distortion, vignetting, and chromatic-aberration stages with explicit unsupported state when profile is absent.

## Acceptance check

Lens fixture tests verify correction changes only intended geometry/color channels, preserves crop semantics, and remains disabled when no profile exists.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

