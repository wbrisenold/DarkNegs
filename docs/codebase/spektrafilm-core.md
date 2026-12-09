# spektrafilm-core

The film engine. Owns the render pipeline and its stages (`stages/scanning.rs`,
`filming.rs`, `printing.rs`), Prep, `RuntimeParams` and parameter validation,
tone curves and print balance, the AgX/referent tone science,
gamut compression, LUT, base and catalog data, grain, presets, preview, tiled
export and flat field. The CLI and the native sidecar both drive it; it does no
file I/O beyond reading the data files it ships.

- **Depends on** `spektrafilm-math`, `spektrafilm-gpu`, `spektrafilm-model`,
  `spektrafilm-io`.
- **Not here:** device APIs (`spektrafilm-gpu`) and file decoding
  (`spektrafilm-io`).
- **Calibration is strict:** `FilmConverter::new` rejects a
  `film_render.convert.calibration` that is not nine finite numbers, so a typo
  fails loudly instead of silently falling back to the identity.
  `parse_calibration_matrix` keeps the lenient parse for callers that want one.
- **Preview contract:** interactive RAW previews stay at or below 38% of source
  dimensions, and expensive full-frame exposure metering stays on the
  reduced-area meter path. Both are regression-gated in
  `.github/workflows/release.yml`; see the gate commands in `AGENTS.md`.
- **Tiled scan keeps the tile origin:** `try_process_with_backend` passes
  `self.tile` to `scanning::scan_tiled` on the print path. Glare's noise field
  then uses global coordinates (`spektrafilm-model/src/glare.rs`), so a tile
  never draws its own field and whole-frame/tiled scans agree.
- **Colour shaping:** `color_shaping.rs` holds the display-stage looks —
  Elastic Colour (a compressed Oklab target), the Hue Shaper (six hue
  windows) and Split Tone (shadow/midtone/highlight intents with guards).
  `post.rs` owns their parameters and applies them after the skin shaper and
  deSatch, in the output space's own code values; the same order is in the
  WGSL, so CPU and GPU agree. Each look is exactly the identity at its
  defaults: Elastic Colour's `mix` starts at 0, so a post that does not set
  it stays unchanged; its compression amounts remain for the controls.
- **Checks:** `cargo test -p spektrafilm-core`.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-core/**/*.rs` change.
