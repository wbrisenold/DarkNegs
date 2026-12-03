# negs-cull

A dependency-free, platform-free port of [Facet]'s culling engine, 1:1 with the
original formulas at commit `5ef9b43e`. Facet is MIT licensed; see
[`ATTRIBUTION.md`](ATTRIBUTION.md) for the file-by-file provenance and licence
text.

[Facet]: https://github.com/ncoevoet/facet

## Why this crate exists

Facet's scoring is a good, auditable culling model, but it is Python with
OpenCV, PyTorch and a web application around it. This crate keeps the part that
decides a score and drops the rest, so the same numbers can run in the macOS
app, the CLI and (later) the web build without a second inference stack or a
process per photo.

It is additive: no other Negs crate depends on it, it depends on nothing, and it
has no I/O. Upstream can take it unchanged.

## What it computes

```rust
use negs_cull::{aggregate, PhotoMetrics, Rgb8Image, technical};

let image = Rgb8Image::new(width, height, &rgb_bytes).expect("RGB8");
let sharpness = technical::sharpness_data(&image);
let histogram = technical::histogram_metrics(&image);

let metrics = PhotoMetrics {
    aesthetic: 7.1,
    tech_sharpness: sharpness.normalized,
    exposure_score: histogram.exposure_score,
    ..PhotoMetrics::default()
};
let (score, category) = aggregate(metrics); // 0–10, Facet's category
```

| Module | Facet source | Contents |
| --- | --- | --- |
| `technical` | `analyzers/technical.py`, `analyzers/image_cache.py` | Laplacian sharpness, histogram exposure, percentile contrast, Immerkaer noise, dynamic range, monochrome, colour harmony |
| `score` | `processing/scorer.py` | Metric vector, percent weights, weighted sum, blink/clipping/noise/oversaturation penalties |
| `category` | `config/category_filter.py` | Filter rules and priority order for the six measurable categories |
| `normalize` | `config/percentile_normalizer.py` | Percentile normalisation (p90 by default) |
| `burst` | `processing/burst_score.py` | Burst/scene ranking blend |
| `aesthetic` | `analyzers/aesthetic_clip.py` | Prompt-axis aesthetic score over caller-supplied CLIP/SigLIP embeddings |
| `profiles` | `config/scoring_config.default.json` | The five cull profiles |

## What is deliberately not ported

- **Model runtime and weights.** The caller supplies CLIP/SigLIP and text
  embeddings. Facet's PyIQA models (TOPIQ, LIQE, MUSIQ, HyperIQA, DBCNN) and
  InsightFace weights are non-commercial, so they are not bundled or wrapped.
- **Tag- and model-driven categories** (astro, concert, street, wildlife, …).
  They need a VLM's tags or scorers above; a photo that would match one lands
  in a neighbouring measurable category or in `default`.
- **Face analysis.** Face count, ratio, eye sharpness, blink and face quality
  are inputs; producing them is the platform's job.
- **The library database, web gallery, MCP server and Lightroom plugin.**
- **Percentile storage.** `PercentileNormalizer` takes the values; the caller
  owns the snapshot.

## Parity

`tests/fixtures/facet_parity.json` is produced by running Facet's own analyzer
on synthetic frames — not by a second transcription. `tests/facet_parity.rs`
compares every technical metric, the ISO compensation, category assignment,
aggregate scores, the aesthetic axis and scores, burst scores and the cull
profile data against it. Tolerances are only where Facet accumulates in
float32 (Laplacian variance, histogram moments) or quantises HSV.

```sh
cargo test -p negs-cull
```
