# negs-relight

Virtual lights on an estimated surface-normal map: the Develop panel's Relight
tool as a pure-Rust pass. One small map (unit normal and relative depth per
pixel) plus a light list in, a per-pixel gain out that multiplies linear scene
RGB before film exposure.

- **Owns** `gain.rs` (wrapped Lambert plus Blinn specular, distance attenuation,
  spot cone, cast shadows, at most `WORK_LONG_SIDE` = 512 on the long side),
  `map.rs` (RGBA8 map decode, bilinear sample, edges clamped), `params.rs`
  (light settings, validation, render digest) and `color.rs` (temperature, tint,
  luminance normalisation).
- **Depends on** `serde` only. No I/O, no GPU, no app types.
- **Contract:** `Params::is_identity` leaves every pixel untouched; gain is never
  negative or non-finite for validated parameters.
- **Upstream** is RapidRAW's Relight, ported behaviour for behaviour; the
  mapping and the deliberate differences are in
  [`docs/agents/rapidraw-relight.md`](../agents/rapidraw-relight.md). Touch a
  formula and `python3 scripts/check_rapidraw_relight.py` re-checks the anchors.
- **Consumed by** `spektrafilm-core` and `spektrafilm-native`.

`make docs-gate` requires this page in the same branch as any
`crates/negs-relight/**/*.rs` change.
