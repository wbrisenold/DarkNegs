//! `OpenPhotoCull`'s analysis records, field for field (`index/store.rs`).

use serde::{Deserialize, Serialize};

/// Tile and whole-frame sharpness metrics plus the default verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlurResult {
    /// Whole-frame Laplacian variance.
    pub laplacian_variance: f64,
    /// Mean Laplacian variance across tiles.
    pub mean_tile_variance: f64,
    /// Sharpest single tile: survives a small subject in a sea of bokeh.
    pub max_tile_variance: f64,
    /// 95th percentile of tile variances: a robust peak.
    pub p95_tile_variance: f64,
    /// Fraction of tiles above the sharp threshold.
    pub sharp_tile_fraction: f64,
    /// Largest 4-connected sharp region, as a fraction of all tiles.
    pub largest_sharp_cluster: f64,
    /// EXIF suggests intentional shallow depth of field.
    pub bokeh_likely: bool,
    /// Shutter slower than 1/focal: hand-held shake risk.
    pub shake_risk: bool,
    /// Tile default; the app re-derives it with the user's threshold.
    pub is_blurry: bool,
}

/// Exposure metrics and verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExposureResult {
    /// Mean luminance, 0..=1.
    pub mean_luminance: f64,
    /// Share of pixels at or below underexposed bin.
    pub pct_underexposed: f64,
    /// Share of pixels at or above overexposed bin.
    pub pct_overexposed: f64,
    /// `Normal` | `Underexposed` | `Overexposed` | `HighContrast`.
    pub verdict: String,
}

/// One face's eye openness, with Vision's bottom-left normalized box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceEyeResult {
    /// Left eye openness score.
    pub left_eye_open: f64,
    /// Right eye openness score.
    pub right_eye_open: f64,
    /// Eyes judged closed.
    pub eyes_closed: bool,
    /// Bottom-left normalized face box.
    pub bounding_box: Option<[f64; 4]>,
}

/// Closed-eye counts for one frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedEyesResult {
    /// Faces checked.
    pub face_count: u32,
    /// Per-face eye results.
    pub faces: Vec<FaceEyeResult>,
    /// Any face has closed eyes.
    pub has_closed_eyes: bool,
}

/// Subject against background sharpness, from face or saliency boxes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectFocusResult {
    /// Laplacian variance in subject boxes.
    pub subject_blur_variance: f64,
    /// Laplacian variance outside subject boxes.
    pub background_blur_variance: f64,
    /// Subject over background variance ratio.
    pub focus_ratio: f64,
    /// `SubjectSharp` | `SubjectBlurry` | `BackFocus` | `AllBlurry`.
    pub verdict: String,
    /// `face` or `saliency`.
    pub subject_source: String,
}

/// A detected face, with its person assigned after clustering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceInfo {
    /// Face index in frame.
    pub face_index: u32,
    /// Bottom-left normalized face box.
    pub bounding_box: [f64; 4],
    /// Assigned person identifier.
    pub person_id: Option<String>,
    /// Face thumbnail path.
    pub face_thumbnail_path: Option<String>,
}

/// Everything measured for one frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AnalysisResults {
    /// Blur metrics.
    pub blur: Option<BlurResult>,
    /// Exposure metrics.
    pub exposure: Option<ExposureResult>,
    /// Duplicate group identifier.
    pub duplicate_group_id: Option<String>,
    /// Scene group identifier.
    pub scene_group_id: Option<String>,
    /// Closed-eye metrics.
    pub closed_eyes: Option<ClosedEyesResult>,
    /// Subject focus metrics.
    pub subject_focus: Option<SubjectFocusResult>,
    /// Detected faces.
    pub faces: Option<Vec<FaceInfo>>,
}
