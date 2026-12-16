//! Numeric conversions shared by cull analysis.

/// Raster count as `f64`.
pub(crate) fn usize_f64(value: usize) -> f64 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "frame counts stay below 2^53; metrics need f64"
    )]
    let converted = value as f64;
    converted
}

/// Sample count as `f64`.
pub(crate) fn u64_f64(value: u64) -> f64 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "frame counts stay below 2^53; metrics need f64"
    )]
    let converted = value as f64;
    converted
}

/// Cluster size as `f32`.
pub(crate) fn usize_f32(value: usize) -> f32 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "face count small; linkage weights need f32"
    )]
    let converted = value as f32;
    converted
}

/// Truncate non-negative `f64` index into `usize`.
pub(crate) fn trunc_usize(value: f64) -> usize {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "percentile index non-negative and bounded by tile count"
    )]
    let index = value as usize;
    index
}
