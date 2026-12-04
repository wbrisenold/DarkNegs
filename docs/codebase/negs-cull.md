# negs-cull

Facet's culling engine, ported 1:1 and dependency-free. Given a photograph's
measurements it returns Facet's score and category; `technical` derives the
pixel metrics (Laplacian sharpness, histogram exposure, percentile contrast,
Immerkaer noise, dynamic range, monochrome, colour harmony), `score` builds the
metric vector and weighted sum with Facet's penalties, `category` applies its
filter order, and `normalize`, `burst`, `aesthetic` and `profiles` carry the
rest of the default configuration.

- **Caller-supplied inputs:** CLIP/SigLIP and text embeddings, face count and
  ratio, IQA and LIQE scores. Absent means absent — their weight contributes
  nothing rather than a neutral 5.0.
- **Not here:** model weights, the library database, the gallery, the MCP server
  and the Lightroom plugin. A second cull model is also out of scope: this crate
  is the only scorer.
- **Parity:** `tests/fixtures/facet_parity.json` is Facet's own analyser output
  on synthetic frames; `tests/facet_parity.rs` compares every ported rule against
  it at commit `5ef9b43e`. Provenance and licence are in `crates/negs-cull/README.md`
  and `ATTRIBUTION.md`.

`make docs-gate` requires this page in the same branch as any
`crates/negs-cull/**/*.rs` change.
