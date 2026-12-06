//! OpenPhotoCull's analysis records, field for field (`index/store.rs`).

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExposureResult {
    pub mean_luminance: f64,
    pub pct_underexposed: f64,
    pub pct_overexposed: f64,
    /// Normal | Underexposed | Overexposed | HighContrast.
    pub verdict: String,
}

/// One face's eye openness, with Vision's bottom-left normalized box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceEyeResult {
    pub left_eye_open: f64,
    pub right_eye_open: f64,
    pub eyes_closed: bool,
    pub bounding_box: Option<[f64; 4]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedEyesResult {
    pub face_count: u32,
    pub faces: Vec<FaceEyeResult>,
    pub has_closed_eyes: bool,
}

/// Subject against background sharpness, from face or saliency boxes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectFocusResult {
    pub subject_blur_variance: f64,
    pub background_blur_variance: f64,
    pub focus_ratio: f64,
    /// SubjectSharp | SubjectBlurry | BackFocus | AllBlurry.
    pub verdict: String,
    /// `face` or `saliency`.
    pub subject_source: String,
}

/// A detected face, with its person assigned after clustering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceInfo {
    pub face_index: u32,
    pub bounding_box: [f64; 4],
    pub person_id: Option<String>,
    pub face_thumbnail_path: Option<String>,
}

/// Everything measured for one frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AnalysisResults {
    pub blur: Option<BlurResult>,
    pub exposure: Option<ExposureResult>,
    pub duplicate_group_id: Option<String>,
    pub scene_group_id: Option<String>,
    pub closed_eyes: Option<ClosedEyesResult>,
    pub subject_focus: Option<SubjectFocusResult>,
    pub faces: Option<Vec<FaceInfo>>,
}
