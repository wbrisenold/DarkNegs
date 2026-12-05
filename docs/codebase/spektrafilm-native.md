# spektrafilm-native

Responsibility: see `crates/spektrafilm-native/README.md` and `crates/spektrafilm-native/Cargo.toml`.

`cull_score` reports Facet's technical and aesthetic score for a frame. The
aesthetic block carries the largest weight, so it is never left at Facet's
neutral 5.0: `clip_aesthetic` measures it with a CLIP ViT-B/32 prompt axis whose
weights are fetched once into a cache (never vendored, no build needs the
network) and calibrated per library, the app's on-device model is the fallback,
and `negs_cull::aggregate_measured` rescales over the measured metrics when
neither is available. The reply names the source it used (`aesthetic_source`,
`score_basis`).

Display-only post controls leave the params with
`std::mem::take(&mut params.post)`. There is no HNCS hand-off any more, and
renders no longer take a `relight_map`.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
