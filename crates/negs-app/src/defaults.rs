//! One canonical global-defaults source and precedence.
//!
//! Order, low to high: engine defaults, Settings new-photo defaults, saved
//! global reset baseline. Baseline wins for groups it keeps; conflicts name
//! each Settings value it overrides.

use serde_json::Value;

use crate::json;
use crate::reset::{GlobalResetBaseline, ResetKeepGroup};

/// Resolution order, low to high.
pub const PRECEDENCE: [&str; 3] = [
    "engine defaults",
    "Settings new-photo defaults",
    "saved global reset baseline",
];

/// Settings › Defaults' new-photograph choices.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPhotoDefaults {
    pub film: String,
    pub paper: String,
    pub film_format_mm: f64,
    pub spectral: String,
    pub render_look: String,
}

/// A Settings value the saved global reset baseline overrides.
#[derive(Clone, Debug, PartialEq)]
pub struct DefaultConflict {
    pub path: String,
    pub settings: Value,
    pub baseline: Value,
}

/// Resolved global defaults: parameters, film/paper, and overrides found.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalDefaults {
    pub params: Value,
    pub film: String,
    pub paper: String,
    pub conflicts: Vec<DefaultConflict>,
}

impl GlobalDefaults {
    /// Resolve one canonical default set.
    pub fn resolve(
        engine: &Value,
        engine_film: &str,
        engine_paper: &str,
        settings: &NewPhotoDefaults,
        baseline: Option<&GlobalResetBaseline>,
    ) -> Self {
        let mut params = engine.clone();
        let settings_values = [
            ("camera.film_format_mm", json::num(settings.film_format_mm)),
            ("settings.rgb_to_raw_method", Value::String(settings.spectral.clone())),
            ("io.render_look", Value::String(settings.render_look.clone())),
        ];
        for (path, value) in &settings_values {
            json::set(&mut params, path, value.clone());
        }
        let mut film = if settings.film.is_empty() { engine_film.to_string() } else { settings.film.clone() };
        let mut paper = if settings.paper.is_empty() { engine_paper.to_string() } else { settings.paper.clone() };
        let mut conflicts = Vec::new();
        if let Some(baseline) = baseline {
            baseline.restore(&mut params);
            for (path, value) in &settings_values {
                if baseline.keeps(path) {
                    let kept = baseline.param(path);
                    if !json::same(value, kept) {
                        conflicts.push(DefaultConflict {
                            path: (*path).to_string(),
                            settings: value.clone(),
                            baseline: kept.clone(),
                        });
                    }
                }
            }
            if baseline.groups.contains(&ResetKeepGroup::FilmStock) {
                if settings.film != baseline.film {
                    conflicts.push(DefaultConflict {
                        path: "film".into(),
                        settings: Value::String(settings.film.clone()),
                        baseline: Value::String(baseline.film.clone()),
                    });
                }
                if !baseline.film.is_empty() {
                    film = baseline.film.clone();
                }
            }
            if baseline.groups.contains(&ResetKeepGroup::PaperStock) {
                if settings.paper != baseline.paper {
                    conflicts.push(DefaultConflict {
                        path: "paper".into(),
                        settings: Value::String(settings.paper.clone()),
                        baseline: Value::String(baseline.paper.clone()),
                    });
                }
                if !baseline.paper.is_empty() {
                    paper = baseline.paper.clone();
                }
            }
        }
        Self { params, film, paper, conflicts }
    }

    /// One-line note naming each Settings value the baseline overrides.
    pub fn conflict_note(&self) -> Option<String> {
        (!self.conflicts.is_empty()).then(|| {
            let names: Vec<&str> = self.conflicts.iter().map(|c| c.path.as_str()).collect();
            format!("Saved Global Reset defaults override Settings for: {}.", names.join(", "))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::border::BorderSettings;
    use crate::crop::CropSettings;

    fn settings() -> NewPhotoDefaults {
        NewPhotoDefaults {
            film: "kodak_portra_400".into(),
            paper: "kodak_endura_premier".into(),
            film_format_mm: 56.0,
            spectral: "mallett2019".into(),
            render_look: "off".into(),
        }
    }

    fn baseline(groups: Vec<ResetKeepGroup>, params: Value) -> GlobalResetBaseline {
        GlobalResetBaseline {
            groups,
            params,
            film: "kodak_gold_200".into(),
            paper: "kodak_portra_endura".into(),
            preview_space: "sRGB".into(),
            crop: CropSettings::default(),
            border: BorderSettings::default(),
        }
    }

    #[test]
    fn settings_override_engine_defaults_without_a_baseline() {
        let engine = serde_json::json!({
            "camera": {"film_format_mm": 35.0},
            "settings": {"rgb_to_raw_method": "hanatos2025"},
            "io": {"render_look": "off"},
        });
        let gd = GlobalDefaults::resolve(&engine, "engine_film", "engine_paper", &settings(), None);
        assert_eq!(json::number(json::get(&gd.params, "camera.film_format_mm")), 56.0);
        assert_eq!(json::string(json::get(&gd.params, "settings.rgb_to_raw_method")), "mallett2019");
        assert_eq!((gd.film.as_str(), gd.paper.as_str()), ("kodak_portra_400", "kodak_endura_premier"));
        assert!(gd.conflicts.is_empty());
        assert_eq!(gd.conflict_note(), None);
    }

    #[test]
    fn baseline_wins_for_kept_groups_and_reports_each_conflict() {
        let engine = serde_json::json!({
            "camera": {"film_format_mm": 35.0},
            "settings": {"rgb_to_raw_method": "hanatos2025"},
            "io": {"render_look": "off"},
        });
        let base = baseline(
            vec![ResetKeepGroup::LookTransform, ResetKeepGroup::FilmStock],
            serde_json::json!({"io": {"render_look": "referent_agx"}}),
        );
        let gd = GlobalDefaults::resolve(&engine, "engine_film", "engine_paper", &settings(), Some(&base));
        assert_eq!(json::string(json::get(&gd.params, "io.render_look")), "referent_agx");
        assert_eq!(json::string(json::get(&gd.params, "settings.rgb_to_raw_method")), "mallett2019");
        assert_eq!(gd.film, "kodak_gold_200");
        let paths: Vec<&str> = gd.conflicts.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(paths, ["io.render_look", "film"]);
        let note = gd.conflict_note().unwrap();
        assert!(note.contains("io.render_look") && note.contains("film"));
    }

    #[test]
    fn equal_settings_and_baseline_have_no_conflict() {
        let engine = serde_json::json!({"io": {"render_look": "off"}});
        let base = baseline(vec![ResetKeepGroup::LookTransform], serde_json::json!({"io": {"render_look": "off"}}));
        let gd = GlobalDefaults::resolve(&engine, "engine_film", "engine_paper", &settings(), Some(&base));
        assert!(gd.conflicts.is_empty());
    }
}
