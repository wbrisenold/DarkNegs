# negs-borders-wasm

Responsibility: see `crates/negs-borders-wasm/README.md` and `crates/negs-borders-wasm/Cargo.toml`.

The crate works on packed byte buffers: RGBA in, RGB for the border, RGBA out.
Those conversions read fixed-size pixels through `as_chunks::<N>()`, which
splits without bounds checks or a per-pixel iterator, and keeps Clippy's
constant-chunk lint quiet.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
