//! Deterministic shortlist ranking for album and scene review.

/// Normalized quality signals for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RankMetrics {
    /// Sharpness quality, `0..=1`.
    pub sharpness: f64,
    /// Exposure quality, `0..=1`.
    pub exposure_quality: f64,
    /// Optional subject-versus-background focus quality, `0..=1`.
    pub subject_focus: Option<f64>,
    /// Whether any detected face has closed eyes.
    pub closed_eyes: bool,
}

/// Frame and grouping key supplied by an app adapter.
#[derive(Clone, Debug, PartialEq)]
pub struct RankItem<T> {
    /// App-owned frame key.
    pub key: T,
    /// Folder or scene identifier.
    pub group: String,
    /// Frame quality signals.
    pub metrics: RankMetrics,
}

/// Weighted quality score, normalized to `0..=1`.
pub fn score(metrics: RankMetrics) -> f64 {
    let focus = metrics.subject_focus.unwrap_or(metrics.sharpness);
    let eyes = if metrics.closed_eyes { 0.0 } else { 1.0 };
    (metrics.sharpness.clamp(0.0, 1.0) * 0.40
        + metrics.exposure_quality.clamp(0.0, 1.0) * 0.25
        + focus.clamp(0.0, 1.0) * 0.25
        + eyes * 0.10)
        .clamp(0.0, 1.0)
}

/// Return top `count` frames independently for each group.
pub fn top_per_group<T: Clone>(items: &[RankItem<T>], count: usize) -> Vec<RankItem<T>> {
    if count == 0 {
        return Vec::new();
    }
    let mut groups: std::collections::BTreeMap<&str, Vec<&RankItem<T>>> =
        std::collections::BTreeMap::new();
    for item in items {
        groups.entry(item.group.as_str()).or_default().push(item);
    }
    let mut result = Vec::new();
    for group in groups.values_mut() {
        group.sort_by(|a, b| score(b.metrics).total_cmp(&score(a.metrics)));
        result.extend(group.iter().take(count).map(|item| (*item).clone()));
    }
    result
}

/// Return top `percent` frames independently for each group, rounding up.
pub fn top_percent_per_group<T: Clone>(items: &[RankItem<T>], percent: f64) -> Vec<RankItem<T>> {
    let percent = percent.clamp(0.0, 100.0) / 100.0;
    let mut groups: std::collections::BTreeMap<&str, Vec<&RankItem<T>>> =
        std::collections::BTreeMap::new();
    for item in items {
        groups.entry(item.group.as_str()).or_default().push(item);
    }
    let mut result = Vec::new();
    for group in groups.values_mut() {
        let count = ((group.len() as f64 * percent).ceil() as usize).min(group.len());
        group.sort_by(|a, b| score(b.metrics).total_cmp(&score(a.metrics)));
        result.extend(group.iter().take(count).map(|item| (*item).clone()));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(key: u8, group: &str, sharpness: f64) -> RankItem<u8> {
        RankItem {
            key,
            group: group.into(),
            metrics: RankMetrics {
                sharpness,
                exposure_quality: 1.0,
                ..Default::default()
            },
        }
    }
    #[test]
    fn top_count_is_independent_per_scene() {
        let items = vec![
            item(1, "a", 0.2),
            item(2, "a", 0.9),
            item(3, "b", 0.1),
            item(4, "b", 0.8),
        ];
        let got: Vec<_> = top_per_group(&items, 1)
            .into_iter()
            .map(|item| item.key)
            .collect();
        assert_eq!(got, vec![2, 4]);
    }
    #[test]
    fn percentage_rounds_up_for_small_scenes() {
        let items = vec![item(1, "a", 0.2), item(2, "a", 0.9), item(3, "b", 0.1)];
        assert_eq!(top_percent_per_group(&items, 25.0).len(), 2);
    }
}
