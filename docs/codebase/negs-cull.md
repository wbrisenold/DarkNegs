# negs-cull

Responsibility: see `crates/negs-cull/README.md` and `crates/negs-cull/Cargo.toml`.

Scoring is Facet's aggregate. `aggregate(metrics)` is the plain port;
`aggregate_measured(metrics, aesthetic)` is what the app calls, because this
port's caller may have no aesthetic value (no weights, offline, an older
system). Facet keeps a neutral 5.0 in that block as a placeholder, and with most
of a default frame's weight pinned at the midpoint every score lands near 5 —
the library that reads 50/100 everywhere. With `None` the block is dropped and
the weights of the metrics that were measured are rescaled to its total, so the
measured range decides the score. Category, bonus and every penalty stay
Facet's, and `Some(value)` is exactly `aggregate`.

`technical()` measures sharpness, histogram, contrast and noise from one grey
plane and one grey histogram. Each metric's own entry point keeps its old
arithmetic; the fused path returns the same numbers, guarded by the Facet
parity fixture.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
