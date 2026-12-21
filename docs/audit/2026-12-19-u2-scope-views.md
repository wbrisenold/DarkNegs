# U2 Scope Views port audit

## Request

Add all missing views from local `BHS_Pro_U2_Scope_Views.dctl`, especially its gamut warning, while keeping Negs scope graphs and existing overlays.

## Changes

- Added ten separately keyed U2 image diagnostics; kept five existing Negs overlays.
- Ported BHS input/output curves, Rec.709 / DaVinci WG / ACEScct transforms, luma, saturation, hue, skin, clipping, gamut, channels and warm/cool math.
- Gamut priority keeps negative internal channels ahead of edge warning; edge thresholds remain `<0.02` and `>0.30` chroma.
- Added persistent global working-space and skin-hue preferences. Defaults: Rec.709 Gamma 2.4 and 20 degrees.
- Added U2 picker, working-space choices, 0.5-degree skin-hue controls and Reset.
- Added MIT attribution and license text for adapted DCTL math.

## Verification

- `./bin/tpl check`: 30 checks passed.
- `tests/preview_pipeline.sh`, `tests/edit_persistence.sh`, `tests/export_pipeline.sh`: passed.
- `./bin/tpl ui-check`: startup gate passed on release artifact.
- HGUI manual screen: real CR3 opened in clean profile and U2 menu opened. Repository sample JPEG used to select Gamut Warning; screenshot stored at `docs/screenshots/readme/develop-u2-gamut.png`.
- Screenshot confirms grayscale base and yellow edge warnings on sample. No magenta pixels appeared in that Rec.709 sample.
- Focused Rust tests added for key round trips, settings persistence, working-space round trips, gamut priority/thresholds and channel extraction. `./bin/tpl test` reports Rust tests run in CI, so these tests were not run locally.
- `./bin/tpl build` compiled helper, exporter and app once, then failed handoff because PID 93446 still runs deleted executable. Later canonical build attempts ended with SIGTERM during helper compile, before final app rebuild. No Cargo process remains. Final popup paint-order fix is source-only and not in built artifact.
- Host verification skipped: final source artifact was not available. Existing user app PID 93446 stayed open.

## Limits

Raster input is developed RGBA8 preview. Rec.2020-to-Rec.709 conversion preserves negative values through gamut classification, but preview quantization/output transform limits strict pixel parity with a DCTL attached to an unquantized grading node. Full source-float parity needs a pre-display preview buffer and explicit colour-space metadata.

The latest release build emitted existing warning backlogs: 1,621 in `negs-app`, 1,035 in `negs-gpui`. Build was not clippy-clean.
