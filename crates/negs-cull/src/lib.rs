//! A 1:1 port of Facet's culling engine, kept free of I/O and platform types.
//!
//! Source: <https://github.com/ncoevoet/facet> at commit
//! `5ef9b43e9e4ba49ee5a382a5dbe62614330dc15d`, MIT licensed (see
//! `ATTRIBUTION.md`). The port keeps Facet's names, 0–10 scale, formulas and
//! default weights; it does not reinterpret them.
//!
//! The crate is deliberately additive: it has no dependencies on this
//! repository's other crates, no platform frameworks, and no file access, so it
//! can land upstream unchanged and be called from the macOS app, the CLI or the
//! web build.
//!
//! # The engine
//!
//! * [`technical`] — Facet's `TechnicalAnalyzer`: Laplacian sharpness, the
//!   histogram exposure score, percentile contrast, Immerkaer noise, dynamic
//!   range, monochrome detection and colour-harmony entropy, computed from an
//!   RGB8 preview.
//! * [`score`] — `build_metric_vector` and `calculate_aggregate_logic`: the
//!   category chosen by its measurable filters, the category's percent weights,
//!   the weighted sum, and the blink, clipping, noise and oversaturation
//!   penalties.
//! * [`category`] — the `CategoryFilter` rules and the six categories this port
//!   ships (the ones decidable without VLM tags or model-only signals).
//! * [`normalize`] — `PercentileNormalizer`: a raw metric whose category
//!   percentile maps to 10.
//! * [`burst`] — `compute_burst_score`, the fixed blend used to rank a group.
//! * [`aesthetic`] — `build_aesthetic_axis` and `score_embedding`: Facet's
//!   prompt-axis aesthetic score over CLIP/SigLIP embeddings. No trained head is
//!   needed, which is what keeps the model stack redistributable.
//! * [`profiles`] — the default `cull_profiles` data.
//!
//! # Scale
//!
//! Every score is 0–10, as in Facet. Callers that display 0–100 (Negs's Library
//! chips) convert at their own boundary; the engine itself never does.

pub mod aesthetic;
pub mod burst;
pub mod category;
pub mod normalize;
pub mod profiles;
pub mod score;
pub mod technical;

/// The Facet commit this port mirrors.
pub const FACET_COMMIT: &str = "5ef9b43e9e4ba49ee5a382a5dbe62614330dc15d";

/// Scoring bounds from Facet's default `scoring` block.
pub const SCORE_MIN: f64 = 0.0;
/// Scoring bounds from Facet's default `scoring` block.
pub const SCORE_MAX: f64 = 10.0;

pub use score::{aggregate, Category, PhotoMetrics};
pub use technical::Rgb8Image;
