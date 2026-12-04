# negs-scopes

The Develop panel's scopes as pure Rust: a four-channel histogram plus four
256×256 RGBA rasters (RGB waveform, luma waveform, RGB parade, vectorscope) from
one encoded RGBA8 preview.

- **Public surface:** `histogram(&Frame)`, `planes(&Frame)`, `Planes::plane(Mode)`;
  `Mode::Histogram` has no raster because the UI draws the bars itself.
- **Rates:** trace is `ln(1 + count)` scaled to alpha 255 at the densest cell; an
  empty cell is alpha 0.
- **Not here:** I/O, platform types and drawing. Depends on nothing, so the same
  seam serves the macOS app, the CLI and the web build.
- **Provenance:** a behavioural port of RapidRAW's analytics panel, not a source
  port; see `NOTICE`. Numbers behind the look are in
  `crates/negs-scopes/README.md`.

`make docs-gate` requires this page in the same branch as any
`crates/negs-scopes/**/*.rs` change.
