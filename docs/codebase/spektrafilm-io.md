# spektrafilm-io

Image and camera-RAW loading shared by the GUI, the CLI and the native sidecar.
Every loader returns an `ImageBuf` in the engine's input representation: linear
light, unclamped, in sRGB (BT.709) primaries with a D65 white. RAW files use the
platform decoder; JPEG, PNG and TIFF are read through their embedded profile or
colour metadata, with documented fallbacks for untagged files. `save_image`
writes TIFF/PNG/JPEG carrying the source's camera metadata, `read_metadata` reads
it back.

- Also owns border drawing, crop, resize, the film35 border, gain maps, camera
  brightness matching and ICC conversion.
- **Depends on** `spektrafilm-math`, `image`, `rawler`; `negs-libraw` only behind
  the `libraw` feature.
- **Not here:** rendering. It hands the engine an `ImageBuf` and writes what the
  engine gives back.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-io/**/*.rs` change.
