# Product

## One-line pitch

Negs is a film-simulation photo editor for macOS that models film, print and
scan physically instead of applying looks.

## What it is

Negs exposes a RAW file as scene light, runs it through spectral film
sensitivities and characteristic curves, then through a print and scan model.
The macOS app owns presentation and interaction; the Rust crates own the image
processing that the CLI, web build and tests share.

This is a fork (`wbrisenold/DarkNegs`) of `noahhaasis/negs`. Fork work lands on
`origin`; upstream stays read-only.

## Problems it solves

- Film-simulation tools approximate with LUTs; Negs evaluates the model.
- Previewing a physical pipeline is slow unless it is area-reduced and cached.
- Culling and library work usually lives in a separate app; Negs keeps it in
  the same editor.

## Target users

Photographers who scan or shoot digital and want a physically-grounded film
look, on Intel and Apple Silicon macOS, with a CLI for batch work.

## Business model

Open source. No account, no telemetry.

## Success metrics

- Preview stays interactive at the documented area-reduction ceiling.
- Export matches the preview's model, not a separate approximation.
- The cull port tracks Facet upstream without drift.

## Open decisions

- How far to take the Facet 1:1 surface (see `crates/negs-cull/UPSTREAM.md`).
- Whether Relight's gain moves after the film render to match RapidRAW's look.
- Fotufilm export parity scope.

## Out of scope

- Windows and Linux app shells (CLI and web stay buildable).
- Cloud sync, accounts, or hosted processing.
