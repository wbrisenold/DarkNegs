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

`cull_score` measures the four technical metrics through
`negs_cull::technical::technical`, one grey conversion and histogram pass.

`render` accepts an optional `scopes` request. When present, the helper counts
the display buffer it just wrote, with the request's crop and turn, into the
same packet the standalone `scopes` command writes. The app sends it only while
the inspector shows scopes. `a_render_writes_the_scopes_it_was_asked_for` pins
the packet's length to `scopes::PACKET_BYTES`, on the render path as well as the
standalone command.

Display-only post controls leave the params with
`std::mem::take(&mut params.post)`. There is no HNCS hand-off any more.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
