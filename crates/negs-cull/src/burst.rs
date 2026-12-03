//! Facet's burst culling score, ported from `processing/burst_score.py`.
//!
//! The fixed linear blend used to rank photographs inside a burst, scene or
//! similar-group. Facet shares this exact formula between its auto-cull API and
//! the learned keeper head's baseline, so the numbers are part of the contract.

/// `(aggregate, aesthetic, sharpness, blink, eyes, expression)`.
pub type BurstWeights = (f64, f64, f64, f64, f64, f64);

/// `DEFAULT_BURST_WEIGHTS`.
pub const DEFAULT_BURST_WEIGHTS: BurstWeights = (0.4, 0.25, 0.2, 0.15, 0.0, 0.0);

/// The inputs `compute_burst_score` reads from a photo row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BurstPhoto {
    pub aggregate: f64,
    pub aesthetic: f64,
    pub tech_sharpness: f64,
    /// `None` means unknown (the face pass failed), which skips the blink term
    /// rather than counting as eyes-open.
    pub is_blink: Option<bool>,
    pub face_count: u32,
    pub eyes_open_score: Option<f64>,
    pub expression_score: Option<f64>,
}

impl Default for BurstPhoto {
    fn default() -> Self {
        Self {
            aggregate: 0.0,
            aesthetic: 0.0,
            tech_sharpness: 0.0,
            is_blink: None,
            face_count: 0,
            eyes_open_score: None,
            expression_score: None,
        }
    }
}

/// `compute_burst_score`.
pub fn compute_burst_score(photo: BurstPhoto, weights: BurstWeights) -> f64 {
    let (weight_aggregate, weight_aesthetic, weight_sharpness, weight_blink, weight_eyes, weight_expression) =
        weights;
    let blink = match photo.is_blink {
        None => 0.0,
        Some(true) => 0.0,
        Some(false) => 10.0,
    };
    let mut score = photo.aggregate * weight_aggregate
        + photo.aesthetic * weight_aesthetic
        + photo.tech_sharpness * weight_sharpness
        + blink * weight_blink;
    if photo.face_count > 0 {
        if let Some(eyes) = photo.eyes_open_score {
            score += eyes * weight_eyes;
        }
        if let Some(expression) = photo.expression_score {
            score += expression * weight_expression;
        }
    }
    score
}
