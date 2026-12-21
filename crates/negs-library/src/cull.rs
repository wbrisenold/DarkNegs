//! Stored culling analysis and verdicts: what one
//! frame measured, the four thresholds, the review chips, the verdict rules
//! and the `MediaCull.json` cache.
//!
//! Records stay in the Mac's `camelCase` JSON shapes, so a cache written here
//! reads there. Measuring is the front end's (`negs_app::cull`); this module
//! decides what a measurement means.
//!
//! No dependencies: the crate's own `Json` does the reading and writing.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::json::Json;

/// The cache file, in the app's cache folder (`MediaCull.json`); `data` may
/// be a read-only resource bundle.
pub const CACHE_FILE: &str = "MediaCull.json";

/// Whole-frame and tile sharpness, as `negs-cull` measures it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blur {
    /// Whole-frame Laplacian variance.
    pub laplacian_variance: f64,
    /// Mean tile variance.
    pub mean_tile_variance: f64,
    /// Maximum tile variance.
    pub max_tile_variance: f64,
    /// 95th percentile tile variance.
    pub p95_tile_variance: f64,
    /// Fraction of sharp tiles.
    pub sharp_tile_fraction: f64,
    /// Largest sharp tile cluster.
    pub largest_sharp_cluster: f64,
    /// Whether bokeh is likely.
    pub bokeh_likely: bool,
    /// Whether shake blur is likely.
    pub shake_risk: bool,
    /// The tile default; the app re-derives it with the user's threshold.
    pub is_blurry: bool,
}

/// Luma tails (`ExposureResult`).
#[derive(Clone, Debug, PartialEq)]
pub struct Exposure {
    /// Mean luma.
    pub mean_luminance: f64,
    /// Share of underexposed pixels.
    pub pct_underexposed: f64,
    /// Share of overexposed pixels.
    pub pct_overexposed: f64,
    /// `Normal` | `Underexposed` | `Overexposed` | `HighContrast`.
    pub verdict: String,
}

impl Default for Exposure {
    fn default() -> Self {
        Exposure {
            mean_luminance: 0.0,
            pct_underexposed: 0.0,
            pct_overexposed: 0.0,
            verdict: "Normal".into(),
        }
    }
}

/// One face's eye openness, with Vision's bottom-left normalized box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaceEyes {
    /// Left eye openness.
    pub left_eye_open: f64,
    /// Right eye openness.
    pub right_eye_open: f64,
    /// Whether the eyes are closed.
    pub eyes_closed: bool,
    /// Normalized bounding box.
    pub bounding_box: Option<[f64; 4]>,
}

/// Closed-eye measurements for one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClosedEyes {
    /// Number of faces.
    pub face_count: u32,
    /// Per-face measurements.
    pub faces: Vec<FaceEyes>,
    /// Whether any eyes are closed.
    pub has_closed_eyes: bool,
}

/// Subject against background sharpness (`SubjectFocusResult`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubjectFocus {
    /// Subject sharpness variance.
    pub subject_blur_variance: f64,
    /// Background sharpness variance.
    pub background_blur_variance: f64,
    /// Subject to background focus ratio.
    pub focus_ratio: f64,
    /// `SubjectSharp` | `SubjectBlurry` | `BackFocus` | `AllBlurry`.
    pub verdict: String,
    /// `face` or `saliency`.
    pub subject_source: String,
}

/// A detected face, with its person assigned after clustering.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    /// Face index in the frame.
    pub face_index: u32,
    /// Normalized bounding box.
    pub bounding_box: [f64; 4],
    /// Assigned person identifier.
    pub person_id: Option<String>,
    /// Path to the face thumbnail.
    pub face_thumbnail_path: Option<String>,
}

/// Everything measured for one frame (`CullAnalysis`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    /// Sharpness measurements.
    pub blur: Option<Blur>,
    /// Exposure measurements.
    pub exposure: Option<Exposure>,
    /// Duplicate group identifier.
    pub duplicate_group_id: Option<String>,
    /// Scene group identifier.
    pub scene_group_id: Option<String>,
    /// Closed-eye measurements.
    pub closed_eyes: Option<ClosedEyes>,
    /// Subject focus measurements.
    pub subject_focus: Option<SubjectFocus>,
    /// Detected faces.
    pub faces: Option<Vec<Face>>,
    /// dHash hex; the only input duplicate grouping needs.
    pub phash: Option<String>,
    /// EXIF `DateTimeOriginal`, else the file's modification time.
    pub capture_timestamp: Option<i64>,
    /// EXIF local calendar day (`yyyy-MM-dd`).
    pub capture_day: Option<String>,
    /// Pixel width.
    pub pixel_width: Option<u32>,
    /// Pixel height.
    pub pixel_height: Option<u32>,
    /// Camera name.
    pub camera: Option<String>,
    /// Lens name.
    pub lens: Option<String>,
    /// ISO sensitivity.
    pub iso: Option<u32>,
    /// Aperture f-number.
    pub aperture: Option<f64>,
    /// Shutter speed text.
    pub shutter_speed: Option<String>,
    /// Focal length in millimetres.
    pub focal_length_mm: Option<f64>,
}

impl Analysis {
    /// Camera trimmed for grouping: repeated brand word dropped. Borrows the
    /// stored name when it needs no change.
    pub fn camera_name(&self) -> Option<Cow<'_, str>> {
        let camera = self.camera.as_deref()?;
        let mut words: Vec<&str> = camera.split_whitespace().collect();
        let mut dropped = false;
        while words.len() > 1 && words[0].eq_ignore_ascii_case(words[1]) {
            words.remove(0);
            dropped = true;
        }
        if words.is_empty() {
            return None;
        }
        let clean = camera
            .split(' ')
            .all(|part| !part.is_empty() && !part.chars().any(char::is_whitespace));
        if !dropped && clean {
            Some(Cow::Borrowed(camera))
        } else {
            Some(Cow::Owned(words.join(" ")))
        }
    }

    /// Lens name trimmed, when present and non-empty.
    pub fn lens_name(&self) -> Option<&str> {
        self.lens
            .as_deref()
            .map(str::trim)
            .filter(|lens| !lens.is_empty())
    }

    /// Nothing measured: not stored, so the frame is retried next time.
    /// Whether nothing was measured.
    pub fn is_empty(&self) -> bool {
        self.blur.is_none()
            && self.exposure.is_none()
            && self.closed_eyes.is_none()
            && self.subject_focus.is_none()
    }

    /// The analysis as JSON.
    pub fn to_json(&self) -> Json {
        let mut pairs: Vec<(&str, Json)> = Vec::new();
        if let Some(blur) = &self.blur {
            pairs.push(("blur", blur.to_json()));
        }
        if let Some(exposure) = &self.exposure {
            pairs.push(("exposure", exposure.to_json()));
        }
        if let Some(group) = &self.duplicate_group_id {
            pairs.push(("duplicateGroupID", Json::string(group.clone())));
        }
        if let Some(group) = &self.scene_group_id {
            pairs.push(("sceneGroupID", Json::string(group.clone())));
        }
        if let Some(eyes) = &self.closed_eyes {
            pairs.push(("closedEyes", eyes.to_json()));
        }
        if let Some(focus) = &self.subject_focus {
            pairs.push(("subjectFocus", focus.to_json()));
        }
        if let Some(faces) = &self.faces {
            pairs.push((
                "faces",
                Json::Array(faces.iter().map(Face::to_json).collect()),
            ));
        }
        for (key, value) in [
            ("phash", &self.phash),
            ("captureDay", &self.capture_day),
            ("camera", &self.camera),
            ("lens", &self.lens),
            ("shutterSpeed", &self.shutter_speed),
        ] {
            if let Some(text) = value {
                pairs.push((key, Json::string(text.clone())));
            }
        }
        if let Some(timestamp) = self.capture_timestamp {
            pairs.push(("captureTimestamp", Json::from(timestamp)));
        }
        for (key, value) in [
            ("pixelWidth", self.pixel_width),
            ("pixelHeight", self.pixel_height),
            ("iso", self.iso),
        ] {
            if let Some(number) = value {
                pairs.push((key, Json::from(i64::from(number))));
            }
        }
        if let Some(aperture) = self.aperture {
            pairs.push(("aperture", Json::from(aperture)));
        }
        if let Some(focal) = self.focal_length_mm {
            pairs.push(("focalLengthMM", Json::from(focal)));
        }
        Json::from_pairs(pairs)
    }

    /// Anything unreadable reads as nothing measured.
    pub fn from_json(json: &Json) -> Analysis {
        Analysis {
            blur: non_null(json.get("blur")).map(Blur::from_json),
            exposure: non_null(json.get("exposure")).map(Exposure::from_json),
            duplicate_group_id: text(json, "duplicateGroupID"),
            scene_group_id: text(json, "sceneGroupID"),
            closed_eyes: non_null(json.get("closedEyes")).map(ClosedEyes::from_json),
            subject_focus: non_null(json.get("subjectFocus")).map(SubjectFocus::from_json),
            faces: json
                .get("faces")
                .as_array()
                .map(|faces| faces.iter().map(Face::from_json).collect()),
            phash: text(json, "phash"),
            capture_timestamp: json.get("captureTimestamp").as_integer(),
            capture_day: text(json, "captureDay"),
            pixel_width: unsigned(json, "pixelWidth"),
            pixel_height: unsigned(json, "pixelHeight"),
            camera: text(json, "camera"),
            lens: text(json, "lens"),
            iso: unsigned(json, "iso"),
            aperture: json.get("aperture").as_f64(),
            shutter_speed: text(json, "shutterSpeed"),
            focal_length_mm: json.get("focalLengthMM").as_f64(),
        }
    }
}

fn non_null(json: &Json) -> Option<&Json> {
    (!json.is_null()).then_some(json)
}

fn text(json: &Json, key: &str) -> Option<String> {
    json.get(key).as_str().map(str::to_string)
}

fn text_or(json: &Json, key: &str, default: &str) -> String {
    json.get(key).as_str().unwrap_or(default).to_string()
}

fn number_or(json: &Json, key: &str, default: f64) -> f64 {
    json.get(key).as_f64().unwrap_or(default)
}

fn integer_or(json: &Json, key: &str, default: i64) -> i64 {
    json.get(key).as_integer().unwrap_or(default)
}

fn unsigned(json: &Json, key: &str) -> Option<u32> {
    json.get(key)
        .as_integer()
        .and_then(|v| u32::try_from(v).ok())
}

fn unsigned_or(json: &Json, key: &str, default: u32) -> u32 {
    unsigned(json, key).unwrap_or(default)
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "private JSON helper takes the field default"
)]
fn bool_or(json: &Json, key: &str, default: bool) -> bool {
    json.get(key).as_bool().unwrap_or(default)
}

fn array_or<T>(json: &Json, key: &str, read: fn(&Json) -> T) -> Vec<T> {
    json.get(key)
        .as_array()
        .map_or_else(Vec::new, |items| items.iter().map(read).collect())
}

impl Blur {
    fn to_json(&self) -> Json {
        Json::from_pairs([
            ("laplacianVariance", Json::from(self.laplacian_variance)),
            ("meanTileVariance", Json::from(self.mean_tile_variance)),
            ("maxTileVariance", Json::from(self.max_tile_variance)),
            ("p95TileVariance", Json::from(self.p95_tile_variance)),
            ("sharpTileFraction", Json::from(self.sharp_tile_fraction)),
            (
                "largestSharpCluster",
                Json::from(self.largest_sharp_cluster),
            ),
            ("bokehLikely", Json::Bool(self.bokeh_likely)),
            ("shakeRisk", Json::Bool(self.shake_risk)),
            ("isBlurry", Json::Bool(self.is_blurry)),
        ])
    }

    fn from_json(json: &Json) -> Blur {
        Blur {
            laplacian_variance: number_or(json, "laplacianVariance", 0.0),
            mean_tile_variance: number_or(json, "meanTileVariance", 0.0),
            max_tile_variance: number_or(json, "maxTileVariance", 0.0),
            p95_tile_variance: number_or(json, "p95TileVariance", 0.0),
            sharp_tile_fraction: number_or(json, "sharpTileFraction", 0.0),
            largest_sharp_cluster: number_or(json, "largestSharpCluster", 0.0),
            bokeh_likely: bool_or(json, "bokehLikely", false),
            shake_risk: bool_or(json, "shakeRisk", false),
            is_blurry: bool_or(json, "isBlurry", true),
        }
    }
}

impl Exposure {
    fn to_json(&self) -> Json {
        Json::from_pairs([
            ("meanLuminance", Json::from(self.mean_luminance)),
            ("pctUnderexposed", Json::from(self.pct_underexposed)),
            ("pctOverexposed", Json::from(self.pct_overexposed)),
            ("verdict", Json::string(self.verdict.clone())),
        ])
    }

    fn from_json(json: &Json) -> Exposure {
        Exposure {
            mean_luminance: number_or(json, "meanLuminance", 0.0),
            pct_underexposed: number_or(json, "pctUnderexposed", 0.0),
            pct_overexposed: number_or(json, "pctOverexposed", 0.0),
            verdict: text_or(json, "verdict", "Normal"),
        }
    }
}

impl FaceEyes {
    fn to_json(&self) -> Json {
        let mut pairs = vec![
            ("leftEyeOpen", Json::from(self.left_eye_open)),
            ("rightEyeOpen", Json::from(self.right_eye_open)),
            ("eyesClosed", Json::Bool(self.eyes_closed)),
        ];
        if let Some(box_) = self.bounding_box {
            pairs.push((
                "boundingBox",
                Json::Array(box_.iter().map(|v| Json::from(*v)).collect()),
            ));
        }
        Json::from_pairs(pairs)
    }

    fn from_json(json: &Json) -> FaceEyes {
        FaceEyes {
            left_eye_open: number_or(json, "leftEyeOpen", 1.0),
            right_eye_open: number_or(json, "rightEyeOpen", 1.0),
            eyes_closed: bool_or(json, "eyesClosed", false),
            bounding_box: box_of(json.get("boundingBox")),
        }
    }
}

fn box_of(json: &Json) -> Option<[f64; 4]> {
    let values = json.as_array()?;
    let values: Vec<f64> = values.iter().filter_map(Json::as_f64).collect();
    (values.len() == 4).then(|| [values[0], values[1], values[2], values[3]])
}

impl ClosedEyes {
    fn to_json(&self) -> Json {
        Json::from_pairs([
            ("faceCount", Json::from(i64::from(self.face_count))),
            (
                "faces",
                Json::Array(self.faces.iter().map(FaceEyes::to_json).collect()),
            ),
            ("hasClosedEyes", Json::Bool(self.has_closed_eyes)),
        ])
    }

    fn from_json(json: &Json) -> ClosedEyes {
        ClosedEyes {
            face_count: unsigned_or(json, "faceCount", 0),
            faces: array_or(json, "faces", FaceEyes::from_json),
            has_closed_eyes: bool_or(json, "hasClosedEyes", false),
        }
    }
}

impl SubjectFocus {
    fn to_json(&self) -> Json {
        Json::from_pairs([
            (
                "subjectBlurVariance",
                Json::from(self.subject_blur_variance),
            ),
            (
                "backgroundBlurVariance",
                Json::from(self.background_blur_variance),
            ),
            ("focusRatio", Json::from(self.focus_ratio)),
            ("verdict", Json::string(self.verdict.clone())),
            ("subjectSource", Json::string(self.subject_source.clone())),
        ])
    }

    fn from_json(json: &Json) -> SubjectFocus {
        SubjectFocus {
            subject_blur_variance: number_or(json, "subjectBlurVariance", 0.0),
            background_blur_variance: number_or(json, "backgroundBlurVariance", 0.0),
            focus_ratio: number_or(json, "focusRatio", 0.0),
            verdict: text_or(json, "verdict", "AllBlurry"),
            subject_source: text_or(json, "subjectSource", "face"),
        }
    }
}

impl Face {
    fn to_json(&self) -> Json {
        let mut pairs = vec![
            ("faceIndex", Json::from(i64::from(self.face_index))),
            (
                "boundingBox",
                Json::Array(self.bounding_box.iter().map(|v| Json::from(*v)).collect()),
            ),
        ];
        if let Some(person) = &self.person_id {
            pairs.push(("personID", Json::string(person.clone())));
        }
        if let Some(thumbnail) = &self.face_thumbnail_path {
            pairs.push(("faceThumbnailPath", Json::string(thumbnail.clone())));
        }
        Json::from_pairs(pairs)
    }

    fn from_json(json: &Json) -> Face {
        Face {
            face_index: unsigned_or(json, "faceIndex", 0),
            bounding_box: box_of(json.get("boundingBox")).unwrap_or([0.0; 4]),
            person_id: text(json, "personID"),
            face_thumbnail_path: text(json, "faceThumbnailPath"),
        }
    }
}

/// Four culling thresholds; defaults define standard review behavior.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Sharpness threshold.
    pub blur_threshold: f64,
    /// Exposure tail threshold.
    pub exposure_threshold: f64,
    /// Duplicate hamming distance threshold.
    pub duplicate_threshold: i64,
    /// Scene grouping window in seconds.
    pub scene_window_secs: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            blur_threshold: 100.0,
            exposure_threshold: 0.3,
            duplicate_threshold: 10,
            scene_window_secs: 60,
        }
    }
}

impl Settings {
    /// The settings as JSON.
    pub fn to_json(&self) -> Json {
        Json::from_pairs([
            ("blurThreshold", Json::from(self.blur_threshold)),
            ("exposureThreshold", Json::from(self.exposure_threshold)),
            ("duplicateThreshold", Json::from(self.duplicate_threshold)),
            ("sceneWindowSecs", Json::from(self.scene_window_secs)),
        ])
    }

    /// Anything unreadable keeps its default, threshold by threshold.
    pub fn from_json(json: &Json) -> Settings {
        let default = Settings::default();
        Settings {
            blur_threshold: number_or(json, "blurThreshold", default.blur_threshold)
                .clamp(1.0, 5_000.0),
            exposure_threshold: number_or(json, "exposureThreshold", default.exposure_threshold)
                .clamp(0.0, 1.0),
            duplicate_threshold: integer_or(
                json,
                "duplicateThreshold",
                default.duplicate_threshold,
            )
            .clamp(0, 64),
            scene_window_secs: integer_or(json, "sceneWindowSecs", default.scene_window_secs)
                .clamp(0, 86_400),
        }
    }
}

/// Normalized quality signals for one frame, from stored analysis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quality {
    /// Sharpness quality, `0..=1`.
    pub sharpness: f64,
    /// Exposure quality, `0..=1`.
    pub exposure_quality: f64,
    /// Subject-versus-background focus quality, `0..=1`, when measured.
    pub subject_focus: Option<f64>,
    /// Whether any detected face has closed eyes.
    pub closed_eyes: bool,
    /// Weighted quality score, `0..=1`.
    pub score: f64,
}

/// Quality signals for `analysis`. Weights match `negs_cull::ranking::score`.
pub fn quality(analysis: &Analysis) -> Quality {
    let sharpness = analysis.blur.as_ref().map_or(0.0, |blur| {
        (blur.laplacian_variance / (blur.laplacian_variance + 250.0)).clamp(0.0, 1.0)
    });
    let exposure_quality = analysis.exposure.as_ref().map_or(1.0, |exposure| {
        (1.0 - exposure.pct_underexposed.max(exposure.pct_overexposed)).clamp(0.0, 1.0)
    });
    let subject_focus = analysis
        .subject_focus
        .as_ref()
        .map(|focus| match focus.verdict.as_str() {
            "SubjectSharp" => 1.0,
            "BackFocus" => 0.25,
            "SubjectBlurry" => 0.15,
            _ => 0.0,
        });
    let closed_eyes = analysis
        .closed_eyes
        .as_ref()
        .is_some_and(|eyes| eyes.has_closed_eyes);
    let focus = subject_focus.unwrap_or(sharpness);
    let eyes = if closed_eyes { 0.0 } else { 1.0 };
    let score =
        (sharpness * 0.40 + exposure_quality * 0.25 + focus * 0.25 + eyes * 0.10).clamp(0.0, 1.0);
    Quality {
        sharpness,
        exposure_quality,
        subject_focus,
        closed_eyes,
        score,
    }
}

/// Weighted quality score, `0..=1`.
pub fn quality_score(analysis: &Analysis) -> f64 {
    quality(analysis).score
}

/// Review chips, independent of sidebar rating/flag set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "closed cull chip set matched exhaustively in app"
)]
pub enum Filter {
    /// Blurry frames.
    Blurry,
    /// Exposure issues.
    Exposure,
    /// Closed eyes.
    ClosedEyes,
    /// Back focus.
    BackFocus,
    /// Duplicate groups.
    Duplicates,
    /// Scene groups.
    Scenes,
}

impl Filter {
    /// Every chip, in menu order.
    pub const ALL: [Filter; 6] = [
        Filter::Blurry,
        Filter::Exposure,
        Filter::ClosedEyes,
        Filter::BackFocus,
        Filter::Duplicates,
        Filter::Scenes,
    ];

    /// Chip label.
    pub fn title(self) -> &'static str {
        match self {
            Filter::Blurry => "Blurry",
            Filter::Exposure => "Exposure",
            Filter::ClosedEyes => "Closed Eyes",
            Filter::BackFocus => "Back Focus",
            Filter::Duplicates => "Duplicates",
            Filter::Scenes => "Scenes",
        }
    }

    /// Stored preference key.
    pub fn key(self) -> &'static str {
        match self {
            Filter::Blurry => "blurry",
            Filter::Exposure => "exposure",
            Filter::ClosedEyes => "closedEyes",
            Filter::BackFocus => "backFocus",
            Filter::Duplicates => "duplicates",
            Filter::Scenes => "scenes",
        }
    }

    /// The chip with stored key `key`.
    pub fn from_key(key: &str) -> Option<Filter> {
        Filter::ALL.into_iter().find(|filter| filter.key() == key)
    }

    /// Whether an analyzed frame belongs to this chip. Unanalyzed frames
    /// match none of them.
    pub fn matches(self, analysis: &Analysis, settings: &Settings) -> bool {
        match self {
            Filter::Blurry => is_blurry(analysis, settings),
            Filter::Exposure => has_exposure_issue(analysis, settings),
            Filter::ClosedEyes => analysis
                .closed_eyes
                .as_ref()
                .is_some_and(|eyes| eyes.has_closed_eyes),
            Filter::BackFocus => analysis
                .subject_focus
                .as_ref()
                .is_some_and(|focus| focus.verdict == "BackFocus"),
            Filter::Duplicates => analysis.duplicate_group_id.is_some(),
            Filter::Scenes => analysis.scene_group_id.is_some(),
        }
    }
}

// MARK: Verdicts

/// A strong sharp region survives a small subject in bokeh: peak, or a
/// fraction of tiles plus a cluster.
fn has_strong_sharp_region(blur: &Blur) -> bool {
    let (peak, fraction, cluster) = if blur.bokeh_likely {
        (700.0, 0.04, 0.025)
    } else {
        (900.0, 0.12, 0.06)
    };
    if blur.max_tile_variance >= peak {
        return true;
    }
    blur.sharp_tile_fraction >= fraction && blur.largest_sharp_cluster >= cluster
}

/// Subject-focus verdicts are semantic evidence and win over tile heuristics.
pub fn is_blurry(analysis: &Analysis, settings: &Settings) -> bool {
    let Some(blur) = &analysis.blur else {
        return false;
    };
    if let Some(focus) = &analysis.subject_focus {
        match focus.verdict.as_str() {
            "AllBlurry" | "SubjectBlurry" => return true,
            "SubjectSharp" => return false,
            _ => {} // BackFocus has its own chip; the tile rule decides.
        }
    }
    if has_strong_sharp_region(blur) {
        return false;
    }
    let global = if blur.mean_tile_variance == 0.0 {
        blur.laplacian_variance
    } else {
        blur.mean_tile_variance
    };
    global < settings.blur_threshold
}

/// What kind of blur, for the inspector's word (`CullBlurIntent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "closed blur intent set matched exhaustively in app"
)]
pub enum BlurIntent {
    /// Sharp frame.
    Sharp,
    /// Intentional bokeh.
    IntentionalBokeh,
    /// Shake blur.
    ShakeBlur,
    /// Out-of-focus blur.
    OutOfFocus,
    /// Unknown or unanalyzed.
    #[default]
    Unknown,
}

impl BlurIntent {
    /// Inspector label.
    pub fn title(self) -> &'static str {
        match self {
            BlurIntent::Sharp => "Sharp",
            BlurIntent::IntentionalBokeh => "Intentional bokeh",
            BlurIntent::ShakeBlur => "Shake blur",
            BlurIntent::OutOfFocus => "Out of focus",
            BlurIntent::Unknown => "Unknown",
        }
    }
}

/// What kind of blur `analysis` shows.
pub fn blur_intent(analysis: &Analysis) -> BlurIntent {
    let Some(blur) = &analysis.blur else {
        return BlurIntent::Unknown;
    };
    if let Some(focus) = &analysis.subject_focus {
        match focus.verdict.as_str() {
            "AllBlurry" | "SubjectBlurry" => {
                return if blur.shake_risk {
                    BlurIntent::ShakeBlur
                } else {
                    BlurIntent::OutOfFocus
                };
            }
            "SubjectSharp" => {
                return if blur.bokeh_likely || blur.mean_tile_variance < 100.0 {
                    BlurIntent::IntentionalBokeh
                } else {
                    BlurIntent::Sharp
                };
            }
            _ => {}
        }
    }
    if has_strong_sharp_region(blur) {
        return if blur.mean_tile_variance >= 100.0 && !blur.bokeh_likely {
            BlurIntent::Sharp
        } else {
            BlurIntent::IntentionalBokeh
        };
    }
    if blur.shake_risk {
        BlurIntent::ShakeBlur
    } else {
        BlurIntent::OutOfFocus
    }
}

/// Whether either luma tail crosses `settings.exposure_threshold`.
pub fn has_exposure_issue(analysis: &Analysis, settings: &Settings) -> bool {
    let Some(exposure) = &analysis.exposure else {
        return false;
    };
    exposure.pct_underexposed > settings.exposure_threshold
        || exposure.pct_overexposed > settings.exposure_threshold
}

/// Exposure verdict word for `analysis`.
pub fn exposure_verdict(analysis: &Analysis, settings: &Settings) -> &'static str {
    let Some(exposure) = &analysis.exposure else {
        return "Normal";
    };
    let under = exposure.pct_underexposed > settings.exposure_threshold;
    let over = exposure.pct_overexposed > settings.exposure_threshold;
    match (under, over) {
        (true, true) => "HighContrast",
        (true, false) => "Underexposed",
        (false, true) => "Overexposed",
        (false, false) => "Normal",
    }
}

/// Twelve duplicate colors used by cull review palette.
pub const DUPLICATE_COLORS: [u32; 12] = [
    0x81_8C_F8, 0xF4_72_B6, 0x34_D3_99, 0xFB_BF_24, 0x60_A5_FA, 0xA7_8B_FA, 0xFB_92_3C, 0x2D_D4_BF,
    0xF8_71_71, 0x4A_DE_80, 0xE8_79_F9, 0x38_BD_F8,
];

/// The digits in `dup-3`: the tile badge and the inspector's word.
pub fn duplicate_label(group: &str) -> String {
    let number: String = group.chars().filter(char::is_ascii_digit).collect();
    if number.is_empty() {
        group.chars().take(4).collect()
    } else {
        number
    }
}

/// Palette index for a duplicate group label.
pub fn duplicate_color_index(group: &str) -> usize {
    let number: i64 = group
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    let colors = i64::try_from(DUPLICATE_COLORS.len()).unwrap_or(1);
    usize::try_from(((number - 1) % colors + colors) % colors).unwrap_or(0)
}

/// Duplicate members sit where their group's first sorted member is, as
/// Re-anchor filtered images. Returns new order.
pub fn duplicate_order(groups: &[Option<String>]) -> Vec<usize> {
    let mut first: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, group) in groups.iter().enumerate() {
        if let Some(group) = group {
            first.entry(group.as_str()).or_insert(index);
        }
    }
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by(|&a, &b| {
        let (ga, gb) = (groups[a].as_deref(), groups[b].as_deref());
        let anchor = |group: Option<&str>, index: usize| {
            group.and_then(|g| first.get(g).copied()).unwrap_or(index)
        };
        anchor(ga, a)
            .cmp(&anchor(gb, b))
            .then_with(|| match (ga.is_some(), gb.is_some()) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.cmp(&b),
            })
    });
    order
}

// MARK: The cache

    /// Stored analysis results keyed by path, size and precise modification time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cache {
    /// Stored analyses by cache key.
    pub entries: BTreeMap<String, Analysis>,
}

impl Cache {
    /// Cache file path under `data`.
    pub fn path(data: &Path) -> PathBuf {
        data.join(CACHE_FILE)
    }

    /// A missing or unreadable file is an empty cache.
    pub fn load(path: &Path) -> Cache {
        let Ok(bytes) = std::fs::read(path) else {
            return Cache::default();
        };
        let Ok(json) = Json::parse(&bytes) else {
            return Cache::default();
        };
        let mut entries = BTreeMap::new();
        if let Some(map) = json.get("entries").as_object() {
            for (key, value) in map {
                entries.insert(key.clone(), Analysis::from_json(value));
            }
        }
        Cache { entries }
    }

    /// Written beside the file and renamed, so a crash leaves the last cache.
    ///
    /// # Errors
    ///
    /// Returns a message when the cache cannot be written or renamed.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let entries = Json::Object(
            self.entries
                .iter()
                .map(|(key, analysis)| (key.clone(), analysis.to_json()))
                .collect(),
        );
        let json = Json::from_pairs([("entries", entries)]);
        let temporary = crate::sidecar::staging_path(path);
        std::fs::write(&temporary, json.to_compact_sorted()).map_err(|e| e.to_string())?;
        std::fs::rename(&temporary, path).map_err(|e| e.to_string())
    }

    /// Cache key uses nanoseconds to avoid same-second replacement collisions.
    pub fn key(path: &Path, size: Option<u64>, modified: Option<SystemTime>) -> String {
        let stamp = modified.map_or(0, |time| match time.duration_since(UNIX_EPOCH) {
            Ok(value) => i128::from(value.as_secs()) * 1_000_000_000 + i128::from(value.subsec_nanos()),
            Err(value) => {
                let duration = value.duration();
                -(i128::from(duration.as_secs()) * 1_000_000_000 + i128::from(duration.subsec_nanos()))
            }
        });
        format!("{}|{}|{}", path.display(), size.unwrap_or(0), stamp)
    }
}

// MARK: Dates

/// Seconds since the epoch, negative before it.
pub fn seconds_of(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -(i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX)),
    }
}

/// EXIF's `yyyy:MM:dd HH:mm:ss` (or with dashes) as UTC seconds, and the
/// day before any time-zone conversion. Grouping windows must not shift
/// with the machine's zone.
pub fn exif_time(text: &str) -> Option<(i64, String)> {
    let cleaned = text.trim().trim_matches('"');
    let (day, clock) = cleaned.split_once(' ')?;
    let mut parts = day.split([':', '-']).map(str::parse::<i64>);
    let (year, month, date) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    if year <= 0 {
        return None;
    }
    let seconds_of_day = clock
        .split(':')
        .map(str::parse::<i64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|parts| parts.len() >= 2)?;
    let seconds = days_from_civil(year, month, date) * 86_400
        + seconds_of_day[0] * 3_600
        + seconds_of_day[1] * 60
        + seconds_of_day.get(2).copied().unwrap_or(0);
    Some((seconds, format!("{year:04}-{month:02}-{date:02}")))
}

/// `yyyy-MM-dd` for the day `seconds` falls on, UTC.
pub fn day_of(seconds: i64) -> String {
    let (year, month, day) = crate::browse::civil_from_days(seconds.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant's days-from-civil: 1970-01-01 is day 0.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analysis(sharpness: f64, under: f64, over: f64) -> Analysis {
        Analysis {
            blur: Some(Blur {
                laplacian_variance: sharpness,
                mean_tile_variance: sharpness,
                ..Default::default()
            }),
            exposure: Some(Exposure {
                pct_underexposed: under,
                pct_overexposed: over,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn the_thresholds_keep_upstreams_defaults_and_round_trip() {
        let settings = Settings::default();
        assert_eq!(settings.blur_threshold, 100.0);
        assert_eq!(settings.exposure_threshold, 0.3);
        assert_eq!(settings.duplicate_threshold, 10);
        assert_eq!(settings.scene_window_secs, 60);
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
        let read = Settings::from_json(
            &Json::parse(br#"{"blurThreshold":42.5,"duplicateThreshold":7}"#).unwrap(),
        );
        assert_eq!(read.blur_threshold, 42.5);
        assert_eq!(read.duplicate_threshold, 7);
        assert_eq!(
            read.scene_window_secs, 60,
            "unreadable keys keep their defaults"
        );
        assert_eq!(Settings::from_json(&Json::Null).blur_threshold, 100.0);
    }

    #[test]
    fn a_strong_sharp_region_survives_a_blurred_average() {
        let settings = Settings::default();
        let mut blurry = analysis(40.0, 0.0, 0.0);
        assert!(is_blurry(&blurry, &settings));
        blurry.blur.as_mut().unwrap().max_tile_variance = 1_200.0;
        assert!(
            !is_blurry(&blurry, &settings),
            "a sharp tile is kept, as bokeh is"
        );
        let mut bokeh = analysis(40.0, 0.0, 0.0);
        if let Some(blur) = bokeh.blur.as_mut() {
            blur.bokeh_likely = true;
            blur.max_tile_variance = 750.0;
        }
        assert!(!is_blurry(&bokeh, &settings), "bokeh's peak is 700");
        assert_eq!(blur_intent(&bokeh), BlurIntent::IntentionalBokeh);
    }

    #[test]
    fn subject_verdicts_win_over_tile_heuristics() {
        let settings = Settings::default();
        let mut subject_sharp = analysis(10.0, 0.0, 0.0);
        subject_sharp.subject_focus = Some(SubjectFocus {
            verdict: "SubjectSharp".into(),
            subject_source: "saliency".into(),
            ..Default::default()
        });
        assert!(!is_blurry(&subject_sharp, &settings));
        assert_eq!(blur_intent(&subject_sharp), BlurIntent::IntentionalBokeh);

        let mut back_focus = analysis(4_000.0, 0.0, 0.0);
        back_focus.subject_focus = Some(SubjectFocus {
            verdict: "BackFocus".into(),
            ..Default::default()
        });
        assert!(
            !is_blurry(&back_focus, &settings),
            "Back Focus has its own chip"
        );
        assert!(Filter::BackFocus.matches(&back_focus, &settings));

        let mut all_blurry = analysis(4_000.0, 0.0, 0.0);
        all_blurry.subject_focus = Some(SubjectFocus {
            verdict: "AllBlurry".into(),
            ..Default::default()
        });
        assert!(is_blurry(&all_blurry, &settings));
    }

    #[test]
    fn exposure_verdicts_read_the_two_tails() {
        let settings = Settings::default();
        assert_eq!(
            exposure_verdict(&analysis(200.0, 0.1, 0.1), &settings),
            "Normal"
        );
        assert_eq!(
            exposure_verdict(&analysis(200.0, 0.4, 0.1), &settings),
            "Underexposed"
        );
        assert_eq!(
            exposure_verdict(&analysis(200.0, 0.1, 0.5), &settings),
            "Overexposed"
        );
        assert_eq!(
            exposure_verdict(&analysis(200.0, 0.4, 0.5), &settings),
            "HighContrast"
        );
        assert!(Filter::Exposure.matches(&analysis(200.0, 0.4, 0.1), &settings));
        assert!(!Filter::Exposure.matches(&analysis(200.0, 0.2, 0.2), &settings));
    }

    #[test]
    fn an_analysis_round_trips_through_the_macs_json() {
        let mut analysis = analysis(5_775.089_191_232_048_5, 0.03125, 0.03125);
        analysis.closed_eyes = Some(ClosedEyes {
            face_count: 1,
            faces: vec![FaceEyes {
                left_eye_open: 0.2,
                right_eye_open: 0.9,
                eyes_closed: true,
                bounding_box: Some([0.1, 0.2, 0.3, 0.4]),
            }],
            has_closed_eyes: true,
        });
        analysis.duplicate_group_id = Some("dup-2".into());
        analysis.scene_group_id = Some("scene-1".into());
        analysis.subject_focus = Some(SubjectFocus {
            verdict: "SubjectSharp".into(),
            subject_source: "saliency".into(),
            ..Default::default()
        });
        analysis.faces = Some(vec![Face {
            face_index: 0,
            bounding_box: [0.1, 0.2, 0.3, 0.4],
            person_id: Some("person-1".into()),
            face_thumbnail_path: None,
        }]);
        analysis.phash = Some("000000181024000000000000181024000000".into());
        analysis.capture_timestamp = Some(1_700_000_000);
        analysis.capture_day = Some("2023-11-14".into());
        analysis.pixel_width = Some(1024);
        analysis.pixel_height = Some(683);
        analysis.camera = Some("Nikon Z 6".into());
        analysis.lens = Some("NIKKOR Z 50mm f/1.8 S".into());
        analysis.iso = Some(400);
        analysis.aperture = Some(1.8);
        analysis.shutter_speed = Some("1/125".into());
        analysis.focal_length_mm = Some(50.0);

        let text = analysis.to_json().to_compact_sorted();
        let read = Analysis::from_json(&Json::parse(text.as_bytes()).unwrap());
        assert_eq!(read, analysis);
        assert!(text.contains("\"duplicateGroupID\""));
        assert!(!text.contains("duplicate_group_id"));
        assert_eq!(Analysis::from_json(&Json::Null), Analysis::default());
        assert_eq!(analysis.camera_name().as_deref(), Some("Nikon Z 6"));
        let repeated = Analysis {
            camera: Some("Canon Canon EOS R5".into()),
            ..Default::default()
        };
        assert_eq!(
            repeated.camera_name().as_deref(),
            Some("Canon EOS R5"),
            "the doubled brand drops once"
        );
        let doubled = Analysis {
            camera: Some("Nikon Nikon Z 6".into()),
            ..Default::default()
        };
        assert_eq!(doubled.camera_name().as_deref(), Some("Nikon Z 6"));
        assert!(
            matches!(analysis.camera_name(), Some(Cow::Borrowed("Nikon Z 6"))),
            "a clean name borrows"
        );
        let dirty = Analysis {
            camera: Some("  Nikon   Z 6 ".into()),
            ..Default::default()
        };
        assert!(matches!(dirty.camera_name(), Some(Cow::Owned(name)) if name == "Nikon Z 6"));
        let blank = Analysis {
            camera: Some("   ".into()),
            ..Default::default()
        };
        assert_eq!(blank.camera_name(), None);
        let lens = Analysis {
            lens: Some("  FE 24mm  ".into()),
            ..Default::default()
        };
        assert_eq!(lens.lens_name(), Some("FE 24mm"));
    }

    #[test]
    fn the_cache_keys_by_path_size_and_time_and_round_trips() {
        let key = Cache::key(
            Path::new("/p/a.NEF"),
            Some(1_234),
            Some(UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000)),
        );
        assert_eq!(key, "/p/a.NEF|1234|1700000000000000000");
        assert_ne!(
            key,
            Cache::key(
                Path::new("/p/a.NEF"),
                Some(1_234),
                Some(UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000) + std::time::Duration::from_nanos(1)),
            )
        );
        assert_eq!(
            Cache::key(Path::new("/p/b.jpg"), None, None),
            "/p/b.jpg|0|0"
        );
        let dir = std::env::temp_dir().join(format!("negs-cull-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = Cache::path(&dir);
        let mut cache = Cache::default();
        cache.entries.insert(key, analysis(5775.0, 0.0, 0.0));
        cache.save(&file).unwrap();
        let read = Cache::load(&file);
        assert_eq!(read, cache);
        assert!(Cache::load(&dir.join("absent.json")).entries.is_empty());
        std::fs::write(&file, b"not json").unwrap();
        assert!(Cache::load(&file).entries.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn duplicate_members_hang_on_their_groups_first_frame() {
        let groups = [
            None,
            Some("dup-2".to_string()),
            Some("dup-1".to_string()),
            Some("dup-2".to_string()),
            None,
            Some("dup-1".to_string()),
        ];
        // dup-2 first sits at 1, dup-1 at 2: group members move beside it.
        assert_eq!(duplicate_order(&groups), vec![0, 1, 3, 2, 5, 4]);
        assert_eq!(duplicate_order(&[None, None]), vec![0, 1]);
        assert_eq!(duplicate_label("dup-12"), "12");
        assert_eq!(duplicate_color_index("dup-1"), 0);
        assert_eq!(duplicate_color_index("dup-12"), 11);
    }

    #[test]
    fn exif_dates_read_as_upstream_parses_them() {
        assert_eq!(
            exif_time("2023:11:14 22:13:20"),
            Some((1_700_000_000, "2023-11-14".into()))
        );
        assert_eq!(
            exif_time("2023-11-14 22:13:20"),
            Some((1_700_000_000, "2023-11-14".into()))
        );
        assert_eq!(exif_time("0000:00:00 00:00:00"), None);
        assert_eq!(exif_time("garbage"), None);
        assert_eq!(day_of(1_700_000_000), "2023-11-14");
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(exif_time("1970:01:01 00:00:00").unwrap().0, 0);
    }
}
