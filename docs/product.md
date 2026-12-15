# Product

## One-line pitch

Negs is a film-simulation photo editor for Linux that models film, print and
scan physically instead of applying looks.

## What it is

Negs exposes a RAW file as scene light, runs it through spectral film
sensitivities and characteristic curves, then through a print and scan model.
The Linux GPUI app in `app/` owns presentation and interaction; the shared Rust
crates own image processing, the Library and export.

This is a fork (`wbrisenold/DarkNegs`) of `noahhaasis/negs`. Fork work lands on
`origin`; upstream stays read-only.

## Problems it solves

- Film-simulation tools approximate with LUTs; Negs evaluates the model.
- Previewing a physical pipeline is slow unless it is area-reduced and cached.
- Library work usually lives in a separate app; Negs keeps ratings, flags and
  culling in the same editor.

## Target users

Photographers on Linux, on X11 or Wayland, who shoot digital or scan film and
want a physically grounded film look.

## Business model

Open source under AGPL-3.0-only. No account, no telemetry.

## Success metrics

- Preview stays interactive at the documented area-reduction ceiling.
- Export matches the preview's model, not a separate approximation.

## Open decisions

- Carousel workspace completion; see the
  [tickets](tickets/social-export/README.md).
- How optional mask and retouch models are packaged.

## Out of scope

- macOS, Windows, Android and web apps.
- Cloud sync, accounts or hosted processing.
