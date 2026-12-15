# spektrafilm-gpu

The device side of the engine, and the CPU fallback that must agree with it.

- Implements the spectral scan and film stages for the backends: `cpu_backend`
  (rayon, always available), `cuda_backend` (behind the `cuda-backend`
  feature) and `wgpu_backend` (behind `wgpu-backend`). `chroma_denoise` is
  shared by them.
- Owns the GPU-facing copies of the display-stage parameters (`DisplayPost`
  and its `DisplaySkinShaper`, `DisplayElasticColor`, `DisplayHueShaper`,
  `DisplaySplitTone` structs) that the native app and the browser both build
  from the same `RuntimeParams`. The display post turns Elastic Colour off
  when its mix is 0.
- `wgpu_backend` packs the post LUTs and every display-stage parameter into
  one storage buffer (`POST_PARAMS` in the WGSL), so a new control costs
  floats in that block rather than a fragile uniform re-layout.
- **Not here:** the WGSL itself (`spektrafilm-shaders`), file I/O and decoding
  (`spektrafilm-io`), or the pipeline that decides the stage order
  (`spektrafilm-core`).
- **Linux only:** BLAS uses the distro's OpenBLAS (`openblas-src` with the
  `system` feature). The crate declares no macOS Accelerate, Metal, Windows,
  Android or wasm dependency. Builds run on Linux `x86_64`; serialise them with
  other Cargo work (`AGENTS.md`).
- **Parity is the contract:** CPU and GPU results must match for the same
  parameters. Shader validation is covered by
  `cargo test -p spektrafilm-gpu --lib display_post_shaders_validate`.
- **Admission:** before a full-image GPU render, `capacity` estimates the
  working set (four RGB float images plus 128 MiB) and falls back to the CPU
  when it exceeds the budget. The non-RAW preview cap asks
  `film_chain_capacity_for` with the active FFT and colour-noise effects, so
  its labelled size is admitted, not just its RGB images. A discrete GPU gets
  80% of its device-local heap; an integrated GPU gets 1 GiB, because a
  shared-memory Intel UHD 630 lost its device on a 44.8 MP Fast export
  (2.2 GiB). Larger photographs render on the CPU.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `crates/spektrafilm-gpu/**/*.rs` change.
