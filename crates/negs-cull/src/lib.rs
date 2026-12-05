//! 1:1 port of Facet's culling engine, free of I/O and platform types.
//!
//! Source: <https://github.com/ncoevoet/facet> at commit
//! `5ef9b43e9e4ba49ee5a382a5dbe62614330dc15d`, MIT licensed (see
//! `ATTRIBUTION.md`). Port keeps Facet's names, 0–10 scale, formulas and default
//! weights; it does not reinterpret them.
//!
//! Deliberately additive: no dependencies on this repository's other crates, no
//! platform frameworks, no file access, so it can land upstream unchanged and be
//! called from the macOS app, the CLI or the web build.
//!
//! # The engine
//!
//! * [`technical`] — Facet's `TechnicalAnalyzer`: Laplacian sharpness, histogram
//!   exposure score, percentile contrast, Immerkaer noise, dynamic range,
//!   monochrome detection, colour-harmony entropy, from an RGB8 preview.
//! * [`score`] — `build_metric_vector` and `calculate_aggregate_logic`: category
//!   chosen by its measurable filters, category percent weights, weighted sum,
//!   blink/clipping/noise/oversaturation penalties.
//! * [`category`] — `CategoryFilter` rules and the six categories this port ships
//!   (decidable without VLM tags or model-only signals).
//! * [`normalize`] — `PercentileNormalizer`: raw metric whose category
//!   percentile maps to 10.
//! * [`burst`] — `compute_burst_score`, fixed blend used to rank a group.
//! * [`aesthetic`] — `build_aesthetic_axis` and `score_embedding`: Facet's
//!   prompt-axis aesthetic score over CLIP/SigLIP embeddings. No trained head,
//!   which keeps the model stack redistributable.
//! * [`profiles`] — default `cull_profiles` data.
//!
//! # Scale
//!
//! Every score is 0–10, as in Facet. Callers displaying 0–100 (Library chips)
//! convert at their boundary; the engine never does.

pub mod aesthetic;
pub mod burst;
pub mod category;
pub mod normalize;
pub mod profiles;
pub mod score;
pub mod technical;

/// Facet commit this port mirrors.
pub const FACET_COMMIT: &str = "5ef9b43e9e4ba49ee5a382a5dbe62614330dc15d";

/// Score bound from Facet's default `scoring` block.
pub const SCORE_MIN: f64 = 0.0;
/// Score bound from Facet's default `scoring` block.
pub const SCORE_MAX: f64 = 10.0;

pub use score::{aggregate, aggregate_measured, Category, PhotoMetrics};
pub use technical::Rgb8Image;
