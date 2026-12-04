//! Facet's `PercentileNormalizer`, ported from
//! `config/percentile_normalizer.py`.
//!
//! A raw metric's value at the configured percentile maps to 10.0:
//! `normalized = clamp(raw / p * 10, 0, 10)`. Facet computes `p` from the
//! library (optionally per category, only above a minimum sample count) and
//! stores it as a snapshot; this port takes the values so the caller owns the
//! storage.

use std::collections::BTreeMap;

/// Metrics Facet normalizes per category. Its `normalize_with_category`
/// ignores a category percentile for any other metric.
pub const CATEGORY_NORMALIZED_METRICS: [&str; 4] = [
    "raw_sharpness_variance",
    "raw_color_entropy",
    "histogram_spread",
    "raw_eye_sharpness",
];

/// The normalizer's settings and measured percentiles.
#[derive(Debug, Clone, PartialEq)]
pub struct PercentileNormalizer {
    pub target_percentile: f64,
    pub per_category: bool,
    pub category_min_samples: usize,
    /// Metric name to its percentile value.
    pub percentiles: BTreeMap<String, f64>,
    /// `(metric, category)` to its percentile value.
    pub category_percentiles: BTreeMap<(String, String), f64>,
    /// How many photos each category contributed, for the minimum-sample rule.
    pub category_samples: BTreeMap<String, usize>,
}

impl Default for PercentileNormalizer {
    fn default() -> Self {
        Self {
            // Facet's default configuration ships percentile_target 90.
            target_percentile: 90.0,
            per_category: true,
            category_min_samples: 50,
            percentiles: BTreeMap::new(),
            category_percentiles: BTreeMap::new(),
            category_samples: BTreeMap::new(),
        }
    }
}

/// `p` from a value list: the element at `int(len * target / 100)`, clamped to
/// the last element. Facet reads the values already ordered by the metric.
pub fn percentile_of(values: &[f64], target_percentile: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut ordered = values.to_vec();
    ordered.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let index = ((ordered.len() as f64 * target_percentile / 100.0) as usize)
        .min(ordered.len() - 1);
    Some(ordered[index])
}

impl PercentileNormalizer {
    /// `compute_percentiles`: the global p for every metric supplied.
    pub fn compute(&mut self, metric: &str, values: &[f64]) {
        if let Some(value) = percentile_of(values, self.target_percentile) {
            self.percentiles.insert(metric.to_string(), value);
        }
    }

    /// `compute_percentiles_per_category`, honouring `category_min_samples`.
    pub fn compute_per_category(&mut self, metric: &str, category: &str, values: &[f64]) {
        self.category_samples
            .insert(category.to_string(), values.len());
        if values.len() < self.category_min_samples {
            return;
        }
        if let Some(value) = percentile_of(values, self.target_percentile) {
            self.category_percentiles
                .insert((metric.to_string(), category.to_string()), value);
        }
    }

    /// `normalize_with_category`: category percentile first, global second.
    pub fn normalize_with_category(
        &self,
        metric: &str,
        raw_value: f64,
        category: Option<&str>,
    ) -> f64 {
        let category_value = category
            .filter(|_| self.per_category)
            .filter(|_| CATEGORY_NORMALIZED_METRICS.contains(&metric))
            .and_then(|category| {
                self.category_percentiles
                    .get(&(metric.to_string(), category.to_string()))
                    .copied()
            });
        match category_value.or_else(|| self.percentiles.get(metric).copied()) {
            Some(percentile) if percentile != 0.0 => {
                (raw_value / percentile * 10.0).clamp(0.0, 10.0)
            }
            _ => raw_value,
        }
    }

    /// `normalize`: the global percentile only.
    pub fn normalize(&self, metric: &str, raw_value: f64) -> f64 {
        match self.percentiles.get(metric).copied() {
            Some(percentile) if percentile != 0.0 => {
                (raw_value / percentile * 10.0).clamp(0.0, 10.0)
            }
            _ => raw_value,
        }
    }
}
