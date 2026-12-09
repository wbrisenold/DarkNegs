# spektrafilm-model

Responsibility: see `crates/spektrafilm-model/README.md` and `crates/spektrafilm-model/Cargo.toml`.

## Glare noise

Whole-frame and tiled CPU glare draw one PCG-hashed lognormal field indexed by
global pixel coordinate, the same field `glare_gen.wgsl` draws. The whole-frame
entry takes a 32-bit base seed.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
