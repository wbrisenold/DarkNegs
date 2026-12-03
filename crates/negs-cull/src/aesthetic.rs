//! Facet's prompt-axis aesthetic score, ported from
//! `analyzers/aesthetic_clip.py`.
//!
//! The aesthetic direction is `mean(positive prompts) - mean(negative prompts)`
//! in CLIP/SigLIP embedding space, renormalised. A photograph's score is the
//! cosine between its image embedding and that axis, rescaled from [-1, 1] to
//! [0, 10]. No trained head, no hosted weights: the caller supplies the image
//! and text embeddings from its own CLIP runtime.
//!
//! Facet's own note applies unchanged: this is a coarse signal (roughly
//! 0.35–0.55 SRCC against AVA), usable as a supplementary input, not a
//! replacement for a dedicated IQA model.

/// The default positive prompts.
pub const POSITIVE_PROMPTS: [&str; 5] = [
    "a professional, high-quality photograph",
    "an aesthetically beautiful image",
    "a masterful, award-winning photograph",
    "a sharp, well-composed photograph",
    "a stunning, visually striking image",
];

/// The default negative prompts.
pub const NEGATIVE_PROMPTS: [&str; 5] = [
    "a low-quality, amateur photograph",
    "a blurry, poorly composed photograph",
    "an unattractive, mundane snapshot",
    "a noisy, badly lit photograph",
    "a boring, forgettable image",
];

/// The axis could not be built from the supplied embeddings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AestheticAxisError {
    /// No embeddings were supplied.
    Empty,
    /// Embedding lengths disagree.
    ShapeMismatch,
    /// The positive and negative means collapsed onto each other.
    Degenerate,
}

/// `build_aesthetic_axis`.
pub fn build_aesthetic_axis(
    positive: &[Vec<f32>],
    negative: &[Vec<f32>],
) -> Result<Vec<f32>, AestheticAxisError> {
    if positive.is_empty() || negative.is_empty() {
        return Err(AestheticAxisError::Empty);
    }
    let dimension = positive[0].len();
    if dimension == 0
        || positive.iter().any(|row| row.len() != dimension)
        || negative.iter().any(|row| row.len() != dimension)
    {
        return Err(AestheticAxisError::ShapeMismatch);
    }

    let mean = |rows: &[Vec<f32>]| -> Vec<f32> {
        let mut mean = vec![0.0f32; dimension];
        for row in rows {
            for (slot, value) in mean.iter_mut().zip(row) {
                *slot += value;
            }
        }
        let count = rows.len() as f32;
        mean.iter_mut().for_each(|value| *value /= count);
        mean
    };

    let positive_mean = mean(positive);
    let negative_mean = mean(negative);
    let axis: Vec<f32> = positive_mean
        .iter()
        .zip(&negative_mean)
        .map(|(positive, negative)| positive - negative)
        .collect();
    let norm = axis.iter().map(|value| value * value).sum::<f32>().sqrt();
    if norm < 1e-8 {
        return Err(AestheticAxisError::Degenerate);
    }
    Ok(axis.into_iter().map(|value| value / norm).collect())
}

/// `score_embedding`: one photograph's 0–10 aesthetic score.
pub fn score_embedding(embedding: &[f32], axis: &[f32]) -> Result<f32, AestheticAxisError> {
    if embedding.len() != axis.len() {
        return Err(AestheticAxisError::ShapeMismatch);
    }
    let cosine = embedding
        .iter()
        .zip(axis)
        .map(|(image, axis)| image * axis)
        .sum::<f32>();
    Ok((cosine.clamp(-1.0, 1.0) + 1.0) * 5.0)
}

/// `score_embeddings`: the same score for a batch.
pub fn score_embeddings(
    embeddings: &[Vec<f32>],
    axis: &[f32],
) -> Result<Vec<f32>, AestheticAxisError> {
    embeddings
        .iter()
        .map(|embedding| score_embedding(embedding, axis))
        .collect()
}
