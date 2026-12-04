# spektrafilm-model

The physical film model: emulsion response, density curves, couplers, grain,
glare and diffusion, and the illuminants they are measured under. Formulas and
coefficients only — stock data lives in `data/` and is read through
`spektrafilm-core::data`.

- **Depends on** `spektrafilm-math` and `spektrafilm-gpu`.
- **Not here:** device work (the shaders under `crates/spektrafilm-shaders`) and
  file I/O.
- Changing a curve or coefficient changes every render of every stock that uses
  it: pair such a change with the parity check, not with a visual judgement.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-model/**/*.rs` change.
