//! Facet's weighted aggregate score, ported from `processing/scorer.py`.
//!
//! `build_metric_vector` turns measurements into the 0–10 feature vector,
//! `calculate_aggregate_logic` applies the category's weights and penalties.
//! The category is chosen once by its filter, and its weight block is the one
//! Facet's default configuration ships.

use crate::category::PhotoAttributes;

/// The categories this port can decide from measured attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    GroupPortrait,
    Silhouette,
    Portrait,
    PortraitBw,
    LongExposure,
    Night,
    Monochrome,
    HumanOthers,
    Default,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::GroupPortrait => "group_portrait",
            Category::Silhouette => "silhouette",
            Category::Portrait => "portrait",
            Category::PortraitBw => "portrait_bw",
            Category::LongExposure => "long_exposure",
            Category::Night => "night",
            Category::Monochrome => "monochrome",
            Category::HumanOthers => "human_others",
            Category::Default => "default",
        }
    }

    fn is_face_category(self) -> bool {
        matches!(
            self,
            Category::Portrait | Category::PortraitBw | Category::GroupPortrait
        )
    }
}

/// One photograph's measurements, as Facet's scorer reads them.
///
/// Defaults are Facet's neutral values: an unknown metric contributes the
/// midpoint 5.0 rather than a penalty, exactly as `_safe_float`'s default does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoMetrics {
    pub aesthetic: f64,
    pub tech_sharpness: f64,
    pub exposure_score: f64,
    pub comp_score: f64,
    pub color_score: f64,
    pub contrast_score: f64,
    pub noise_sigma: f64,
    pub mean_saturation: f64,
    pub histogram_spread: f64,
    pub iso: Option<f64>,
    pub f_stop: Option<f64>,
    pub isolation_bonus: f64,
    pub face_quality: f64,
    pub eye_sharpness: f64,
    pub face_sharpness: f64,
    pub power_point_score: f64,
    pub leading_lines_score: f64,
    pub is_blink: bool,
    pub is_silhouette: bool,
    pub shadow_clipped: u8,
    pub highlight_clipped: u8,
    pub mean_luminance: f64,
    pub is_monochrome: bool,
    pub is_group_portrait: bool,
    pub face_count: u32,
    pub face_ratio: f64,
    /// EXIF shutter speed in seconds; the long-exposure category reads it.
    pub shutter_speed: Option<f64>,
    /// `liqe` score when a LIQE model supplied one. `None` is Facet's
    /// unavailable metric: the key is left out, its weight contributes nothing
    /// and the remaining weights are not rescaled.
    pub liqe: Option<f64>,
    /// `aesthetic_iaa` score when an IAA model supplied one; `None` as for
    /// [`Self::liqe`].
    pub aesthetic_iaa: Option<f64>,
    /// `face_quality_iqa` score when an IQA model supplied one; `None` as for
    /// [`Self::liqe`].
    pub face_quality_iqa: Option<f64>,
}

impl Default for PhotoMetrics {
    fn default() -> Self {
        Self {
            aesthetic: 5.0,
            tech_sharpness: 5.0,
            exposure_score: 5.0,
            comp_score: 5.0,
            color_score: 5.0,
            contrast_score: 5.0,
            noise_sigma: 0.0,
            mean_saturation: 0.0,
            histogram_spread: 0.0,
            iso: None,
            f_stop: None,
            isolation_bonus: 1.0,
            face_quality: 0.0,
            eye_sharpness: 0.0,
            face_sharpness: 0.0,
            power_point_score: 5.0,
            leading_lines_score: 0.0,
            is_blink: false,
            is_silhouette: false,
            shadow_clipped: 0,
            highlight_clipped: 0,
            mean_luminance: 0.5,
            is_monochrome: false,
            is_group_portrait: false,
            face_count: 0,
            face_ratio: 0.0,
            shutter_speed: None,
            liqe: None,
            aesthetic_iaa: None,
            face_quality_iqa: None,
        }
    }
}

impl PhotoMetrics {
    /// The attributes Facet's `CategoryFilter` reads.
    pub fn attributes(self) -> PhotoAttributes {
        PhotoAttributes {
            face_count: self.face_count,
            face_ratio: self.face_ratio,
            is_group_portrait: self.is_group_portrait,
            is_monochrome: self.is_monochrome,
            is_silhouette: self.is_silhouette,
            mean_luminance: self.mean_luminance,
            iso: self.iso,
            shutter_speed: self.shutter_speed,
            focal_length: None,
            f_stop: self.f_stop,
        }
    }

    pub fn category(self) -> Category {
        Category::determine(&self.attributes())
    }
}

/// One category's weight block: decimal weights plus the modifier keys Facet
/// carries in the same map.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryWeights {
    pub values: Vec<(&'static str, f64)>,
    pub bonus: f64,
    pub apply_blink_penalty: Option<bool>,
    pub skip_clipping_penalty: Option<bool>,
    pub noise_tolerance_multiplier: f64,
    pub clipping_multiplier: Option<f64>,
    pub skip_oversaturation_penalty: Option<bool>,
}

impl CategoryWeights {
    pub fn get(&self, name: &str) -> f64 {
        self.values
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
            .unwrap_or(0.0)
    }
}

/// Facet's `normalise_percent_weights`: percent keys become decimals and are
/// divided by their sum when the block does not add up to 1 within 0.001.
pub fn normalise_percent_weights(weights: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
    let mut converted: Vec<(&'static str, f64)> =
        weights.iter().map(|(key, value)| (*key, value / 100.0)).collect();
    let total: f64 = converted.iter().map(|(_, value)| value).sum();
    if total > 0.0 && (total - 1.0).abs() > 0.001 {
        for (_, value) in converted.iter_mut() {
            *value /= total;
        }
    }
    converted
}

/// `fold_quality_weight`: the `quality` weight is served by the aesthetic
/// metric, `(aesthetic + quality) * aesthetic_value`.
pub fn fold_quality_weight(mut values: Vec<(&'static str, f64)>) -> Vec<(&'static str, f64)> {
    let aesthetic = values
        .iter()
        .find(|(key, _)| *key == "aesthetic")
        .map(|(_, value)| *value)
        .unwrap_or(0.0);
    let quality = values
        .iter()
        .find(|(key, _)| *key == "quality")
        .map(|(_, value)| *value)
        .unwrap_or(0.0);
    for (key, value) in values.iter_mut() {
        if *key == "aesthetic" {
            *value = aesthetic + quality;
        } else if *key == "quality" {
            *value = 0.0;
        }
    }
    values
}

/// Facet's default weight block for a category, already normalised and folded.
pub fn weights(category: Category) -> CategoryWeights {
    let (raw, bonus, blink, clip_skip, noise_tolerance, clip_multiplier, oversat_skip) =
        match category {
            Category::Default => (
                vec![
                    ("aesthetic", 58.0),
                    ("composition", 18.0),
                    ("tech_sharpness", 4.0),
                    ("quality", 6.0),
                    ("contrast", 4.0),
                    ("dynamic_range", 2.0),
                    ("aesthetic_iaa", 1.0),
                    ("liqe", 7.0),
                ],
                0.0,
                None,
                None,
                1.0,
                None,
                None,
            ),
            Category::Portrait => (
                vec![
                    ("aesthetic", 32.0),
                    ("eye_sharpness", 16.0),
                    ("composition", 12.0),
                    ("exposure", 4.0),
                    ("tech_sharpness", 4.0),
                    ("color", 4.0),
                    ("contrast", 4.0),
                    ("face_quality", 14.0),
                    ("aesthetic_iaa", 2.0),
                    ("liqe", 8.0),
                ],
                0.419,
                Some(true),
                None,
                0.006,
                Some(0.5),
                None,
            ),
            Category::PortraitBw => (
                vec![
                    ("aesthetic", 30.0),
                    ("contrast", 10.0),
                    ("dynamic_range", 5.0),
                    ("eye_sharpness", 16.0),
                    ("composition", 11.0),
                    ("exposure", 4.0),
                    ("tech_sharpness", 4.0),
                    ("face_quality", 12.0),
                    ("aesthetic_iaa", 1.0),
                    ("liqe", 7.0),
                ],
                0.901,
                Some(true),
                None,
                0.001,
                Some(0.5),
                None,
            ),
            Category::GroupPortrait => (
                vec![
                    ("eye_sharpness", 14.0),
                    ("aesthetic", 29.0),
                    ("composition", 17.0),
                    ("exposure", 4.0),
                    ("tech_sharpness", 4.0),
                    ("face_quality", 14.0),
                    ("color", 4.0),
                    ("contrast", 4.0),
                    ("aesthetic_iaa", 1.0),
                    ("liqe", 9.0),
                ],
                0.3,
                Some(true),
                None,
                1.0,
                None,
                None,
            ),
            Category::Silhouette => (
                vec![
                    ("aesthetic", 34.0),
                    ("composition", 28.0),
                    ("contrast", 10.0),
                    ("exposure", 9.0),
                    ("face_quality", 5.0),
                    ("color", 4.0),
                    ("aesthetic_iaa", 2.0),
                    ("liqe", 8.0),
                ],
                0.3,
                None,
                Some(true),
                1.0,
                None,
                Some(true),
            ),
            Category::HumanOthers => (
                vec![
                    ("aesthetic", 39.0),
                    ("exposure", 4.0),
                    ("composition", 24.0),
                    ("tech_sharpness", 4.0),
                    ("face_quality", 7.0),
                    ("eye_sharpness", 4.0),
                    ("color", 4.0),
                    ("contrast", 4.0),
                    ("aesthetic_iaa", 1.0),
                    ("liqe", 9.0),
                ],
                0.3,
                None,
                None,
                1.0,
                None,
                None,
            ),
            Category::LongExposure => (
                vec![
                    ("aesthetic", 47.0),
                    ("composition", 33.0),
                    ("color", 2.0),
                    ("exposure", 3.0),
                    ("tech_sharpness", 2.0),
                    ("contrast", 4.0),
                    ("leading_lines", 2.0),
                    ("liqe", 7.0),
                ],
                0.0,
                None,
                None,
                1.0,
                None,
                None,
            ),
            Category::Monochrome => (
                vec![
                    ("aesthetic", 62.0),
                    ("quality", 2.0),
                    ("composition", 5.0),
                    ("contrast", 3.0),
                    ("dynamic_range", 17.0),
                    ("tech_sharpness", 2.0),
                    ("aesthetic_iaa", 2.0),
                    ("liqe", 7.0),
                ],
                0.216,
                None,
                None,
                0.214,
                Some(0.503),
                None,
            ),
            Category::Night => (
                vec![
                    ("aesthetic", 25.0),
                    ("exposure", 8.0),
                    ("composition", 15.0),
                    ("tech_sharpness", 7.0),
                    ("quality", 3.0),
                    ("color", 10.0),
                    ("contrast", 9.0),
                    ("dynamic_range", 12.0),
                    ("leading_lines", 3.0),
                    ("aesthetic_iaa", 2.0),
                    ("liqe", 6.0),
                ],
                0.2,
                None,
                None,
                1.5,
                None,
                Some(true),
            ),
        };

    CategoryWeights {
        values: fold_quality_weight(normalise_percent_weights(&raw)),
        bonus,
        apply_blink_penalty: blink,
        skip_clipping_penalty: clip_skip,
        noise_tolerance_multiplier: noise_tolerance,
        clipping_multiplier: clip_multiplier,
        skip_oversaturation_penalty: oversat_skip,
    }
}

/// `_safe_float`: a finite number inside the declared bounds, else the default.
pub fn safe_float(value: f64, default: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    if !value.is_finite() {
        return default;
    }
    if min.is_some_and(|min| value < min) || max.is_some_and(|max| value > max) {
        return default;
    }
    value
}

const MAX_HISTOGRAM_SPREAD: f64 = 127.5;

/// `build_metric_vector`: the columns of the weighted sum.
pub fn build_metric_vector(metrics: PhotoMetrics, category: Category) -> Vec<(&'static str, f64)> {
    let mut adjusted_sharpness = safe_float(metrics.tech_sharpness, 5.0, None, None);
    if let Some(iso) = metrics.iso.filter(|iso| *iso > 800.0) {
        adjusted_sharpness = (adjusted_sharpness + 0.5 * (iso / 800.0).log2()).min(10.0);
    }

    let mut effective_isolation = safe_float(metrics.isolation_bonus, 1.0, Some(1.0), None);
    if let Some(f_stop) = metrics.f_stop.filter(|f| *f <= 2.8) {
        let multiplier = if f_stop <= 2.0 { 1.5 } else { 1.3 };
        effective_isolation = (effective_isolation * multiplier).min(3.0);
    }
    let isolation_score = ((effective_isolation - 1.0) * 5.0).min(10.0);

    let dynamic_range_score = (safe_float(
        metrics.histogram_spread,
        0.0,
        Some(0.0),
        Some(MAX_HISTOGRAM_SPREAD),
    ) / 6.0)
        .min(10.0);

    let noise_sigma = safe_float(metrics.noise_sigma, 0.0, Some(0.0), None);
    let leading_lines = (safe_float(metrics.leading_lines_score, 0.0, None, None) * 1.77).min(10.0);
    let leading_lines_blend = 0.30;

    let mut color = safe_float(metrics.color_score, 5.0, None, None);
    if metrics.is_monochrome {
        color = 5.0;
    }
    let composition_raw = safe_float(metrics.comp_score, 5.0, None, None);
    let composition = if !matches!(category, Category::Portrait | Category::GroupPortrait)
        && leading_lines > 0.0
    {
        (composition_raw + leading_lines * leading_lines_blend).min(10.0)
    } else {
        composition_raw
    };

    let mut vector = vec![
        ("aesthetic", safe_float(metrics.aesthetic, 5.0, None, None)),
        ("face_quality", safe_float(metrics.face_quality, 5.0, None, None)),
        (
            "face_sharpness",
            safe_float(metrics.face_sharpness, 5.0, Some(0.0), None),
        ),
        (
            "eye_sharpness",
            safe_float(metrics.eye_sharpness, 5.0, None, None),
        ),
        ("tech_sharpness", adjusted_sharpness),
        ("composition", composition),
        (
            "power_point",
            safe_float(metrics.power_point_score, 5.0, None, None),
        ),
        ("leading_lines", leading_lines),
        ("exposure", safe_float(metrics.exposure_score, 5.0, None, None)),
        ("color", color),
        ("contrast", safe_float(metrics.contrast_score, 5.0, None, None)),
        ("dynamic_range", dynamic_range_score),
        (
            "saturation",
            (safe_float(metrics.mean_saturation, 0.5, Some(0.0), Some(1.0)) * 10.0).min(10.0),
        ),
        ("noise", (10.0 - noise_sigma * 0.7).clamp(0.0, 10.0)),
        ("isolation", isolation_score),
    ];
    // Facet adds these only when the metric is available; an absent model's
    // weight then contributes nothing rather than a neutral 5.0.
    for (name, value) in [
        ("aesthetic_iaa", metrics.aesthetic_iaa),
        ("liqe", metrics.liqe),
        ("face_quality_iqa", metrics.face_quality_iqa),
    ] {
        if let Some(value) = value {
            vector.push((name, safe_float(value, 5.0, Some(0.0), Some(10.0))));
        }
    }
    vector
}

/// `weighted_metric_contribution`.
pub fn weighted_metric_contribution(value: f64, weight: f64) -> f64 {
    value.clamp(0.0, 10.0) * weight
}

/// The scoring penalties `_calculate_scoring_penalties` derives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Penalties {
    pub noise_penalty: f64,
    pub noise_sigma: f64,
    pub oversaturation_penalty: f64,
    pub leading_lines: f64,
    pub leading_lines_blend: f64,
}

/// Facet's penalty block with the default thresholds from its configuration.
pub fn penalties(metrics: PhotoMetrics) -> Penalties {
    let noise_sigma = safe_float(metrics.noise_sigma, 0.0, Some(0.0), None);
    let noise_threshold = 4.0;
    let noise_penalty = if noise_sigma > noise_threshold {
        ((noise_sigma - noise_threshold) * 0.3).min(1.5)
    } else {
        0.0
    };

    let mean_saturation = safe_float(metrics.mean_saturation, 0.0, Some(0.0), Some(1.0));
    let oversaturation_penalty = if mean_saturation > 0.9 { 0.5 } else { 0.0 };

    let leading_lines = (safe_float(metrics.leading_lines_score, 0.0, None, None) * 1.77).min(10.0);

    Penalties {
        noise_penalty,
        noise_sigma,
        oversaturation_penalty,
        leading_lines,
        leading_lines_blend: 0.30,
    }
}

/// `calculate_aggregate_logic`: the final 0–10 score and the category it used.
pub fn aggregate(metrics: PhotoMetrics) -> (f64, Category) {
    aggregate_with(metrics, &[])
}

/// Facet's aggregate for a frame whose aesthetic value the caller could not
/// measure.
///
/// Facet's own model always supplies the aesthetic metric; this port's caller
/// may not (no weights, offline, an older system), and Facet's neutral 5.0 in
/// the largest weight block is a placeholder. With most of a default frame's
/// weight fixed at the midpoint every score lands near 5 — the app's 50/100
/// library. When `aesthetic` is `None` that block is dropped and the weights of
/// the metrics that were measured are rescaled to the block's total, so the
/// measured range decides the score. Category, bonus and every penalty stay
/// Facet's; with a value present this is exactly [`aggregate`].
pub fn aggregate_measured(metrics: PhotoMetrics, aesthetic: Option<f64>) -> (f64, Category) {
    match aesthetic {
        Some(value) => aggregate(PhotoMetrics { aesthetic: value, ..metrics }),
        None => aggregate_with(metrics, &["aesthetic"]),
    }
}

/// `calculate_aggregate_logic`, leaving the `absent` metrics out of the
/// weighted sum and rescaling the remaining weights to their total.
fn aggregate_with(metrics: PhotoMetrics, absent: &[&str]) -> (f64, Category) {
    let category = metrics.category();
    let weights = weights(category);

    let clipping_penalty = if metrics.is_silhouette {
        0.0
    } else {
        metrics.shadow_clipped as f64 * 0.5 + metrics.highlight_clipped as f64 * 1.0
    };

    let penalties = penalties(metrics);

    let apply_blink_penalty = weights
        .apply_blink_penalty
        .unwrap_or_else(|| category.is_face_category());
    let skip_clipping_penalty = weights
        .skip_clipping_penalty
        .unwrap_or(category == Category::Silhouette);
    let skip_oversaturation_penalty = weights
        .skip_oversaturation_penalty
        .unwrap_or(category == Category::Night);
    let clipping_multiplier = weights
        .clipping_multiplier
        .unwrap_or(if category == Category::Default { 1.5 } else { 1.0 });

    let mut weighted_sum = 0.0;
    let mut measured_weight = 0.0;
    for (name, value) in build_metric_vector(metrics, category) {
        if absent.contains(&name) {
            continue;
        }
        let weight = weights.get(name);
        if weight <= 0.0 {
            continue;
        }
        weighted_sum += weighted_metric_contribution(value, weight);
        measured_weight += weight;
    }
    if !absent.is_empty() && measured_weight > 0.0 {
        weighted_sum /= measured_weight;
    }
    let mut score: f64 = weighted_sum;

    if apply_blink_penalty && metrics.is_blink {
        score *= 0.5;
    }
    score += weights.bonus;

    if !skip_clipping_penalty {
        score -= clipping_penalty * clipping_multiplier;
    }
    score -= penalties.noise_penalty * weights.noise_tolerance_multiplier;
    if !skip_oversaturation_penalty {
        score -= penalties.oversaturation_penalty;
    }

    (score.clamp(crate::SCORE_MIN, crate::SCORE_MAX), category)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A default-category frame whose measured metrics are the only variable.
    fn frame(sharpness: f64, composition: f64, contrast: f64, spread: f64) -> PhotoMetrics {
        PhotoMetrics {
            tech_sharpness: sharpness,
            comp_score: composition,
            contrast_score: contrast,
            histogram_spread: spread,
            ..PhotoMetrics::default()
        }
    }

    #[test]
    fn a_missing_aesthetic_uses_the_measured_range() {
        let poor = frame(1.0, 1.0, 1.0, 0.0);
        let strong = frame(9.0, 9.0, 9.0, 120.0);
        let (poor_without, category) = aggregate_measured(poor, None);
        let (strong_without, _) = aggregate_measured(strong, None);
        assert_eq!(category, Category::Default);
        assert!(poor_without < 2.5, "a poor frame scored {poor_without}");
        assert!(strong_without > 7.5, "a strong frame scored {strong_without}");

        // With a value present the formula is Facet's, unchanged.
        let (poor_with, _) = aggregate_measured(poor, Some(5.5));
        let (strong_with, _) = aggregate_measured(strong, Some(6.5));
        assert_eq!(poor_with, aggregate(PhotoMetrics { aesthetic: 5.5, ..poor }).0);
        assert!(poor_with < strong_with);
    }

    #[test]
    fn the_neutral_aesthetic_block_would_compress_the_same_frames() {
        let poor = frame(1.0, 1.0, 1.0, 0.0);
        let strong = frame(9.0, 9.0, 9.0, 120.0);
        let compressed = aggregate(strong).0 - aggregate(poor).0;
        let measured = aggregate_measured(strong, None).0 - aggregate_measured(poor, None).0;
        // Facet's default weights leave 64% of the score on the placeholder, so
        // these frames can only travel a fraction of the range.
        assert!(compressed < 3.0, "the neutral block spread them {compressed}");
        assert!(measured > compressed * 2.5, "missing aesthetic spread {measured}");
    }
}
