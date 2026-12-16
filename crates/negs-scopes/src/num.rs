//! Clamped and scaled numeric conversions shared by scope maths.

/// Clamp to `0..=255` and truncate into byte.
pub(crate) fn clamped_u8(value: f64) -> u8 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 before truncation"
    )]
    let byte = value.clamp(0.0, 255.0) as u8;
    byte
}

/// Scope index as `f32`; rasters are 256 px, exact in `f32`.
pub(crate) fn index_f32(index: usize) -> f32 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "scope index <= 256 is exact in f32"
    )]
    let value = index as f32;
    value
}

/// Rounded index; caller keeps value in `0..=255`.
pub(crate) fn rounded_index(value: f64) -> usize {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "caller rounds and clamps to 0..=255"
    )]
    let index = value as usize;
    index
}

/// Bin count as `f64`; exact for frames below 2^53 samples.
pub(crate) fn count_f64(count: u64) -> f64 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "bin count stays below 2^53 for any frame"
    )]
    let value = count as f64;
    value
}

/// Normalised channel value as `f32`, in `0.0..=1.0`.
pub(crate) fn ratio_f32(value: f64) -> f32 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "normalised histogram channel stays in 0.0..=1.0"
    )]
    let value = value as f32;
    value
}
