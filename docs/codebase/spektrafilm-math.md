# spektrafilm-math

Numerical base for the engine, with no film knowledge: colour-space conversions
and their data tables, FFT convolution, Gaussian blurs, the `ImageBuf` container,
interpolation, LUTs and tetra/pchip 3-D lookup, spectral curves, NumPy-compatible
random numbers and `.npy` I/O, and the `Scalar` precision switch
(`precision-f64`).

- **Depends on** `rayon`, `rand`, `rand_mt`, `rustfft`, `half`, `libm`.
- Everything here is expected to be exact enough to be a reference: the engine's
  parity tests compare other backends against these routines.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-math/**/*.rs` change.
