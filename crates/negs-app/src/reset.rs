//! The global reset's kept groups and saved baseline (`ResetKeepGroup`,
//! `GlobalResetBaseline` in the Mac's `EditorModel`).
//!
//! Mac keeps them in UserDefaults. Linux keeps them in `Preferences`, the
//! same settings file as every other app preference. The baseline is one
//! blob: its groups and the values they preserve cannot drift apart.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::border::BorderSettings;
use crate::crop::CropSettings;
use crate::{json, state};

/// Adjustment families a global Reset can take from its saved baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResetKeepGroup {
    #[serde(rename = "Exposure")]
    Exposure,
    #[serde(rename = "Tone")]
    Tone,
    #[serde(rename = "White Balance")]
    WhiteBalance,
    #[serde(rename = "Color")]
    Color,
    #[serde(rename = "Camera")]
    Camera,
    #[serde(rename = "Film & Print")]
    FilmPrint,
    #[serde(rename = "Film Stock")]
    FilmStock,
    #[serde(rename = "Paper Stock")]
    PaperStock,
    #[serde(rename = "Look Transform")]
    LookTransform,
    #[serde(rename = "Input Transform")]
    Input,
    #[serde(rename = "Output")]
    Output,
}

impl ResetKeepGroup {
    /// The order the inspector lists them in, as on the Mac.
    pub const ALL: [ResetKeepGroup; 11] = [
        Self::Exposure,
        Self::Tone,
        Self::WhiteBalance,
        Self::Color,
        Self::Camera,
        Self::FilmPrint,
        Self::FilmStock,
        Self::PaperStock,
        Self::LookTransform,
        Self::Input,
        Self::Output,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Color => "Colour",
            _ => self.stored(),
        }
    }

    /// The name saved in preferences. `Color` keeps the Mac's spelling.
    pub fn stored(self) -> &'static str {
        match self {
            Self::Exposure => "Exposure",
            Self::Tone => "Tone",
            Self::WhiteBalance => "White Balance",
            Self::Color => "Color",
            Self::Camera => "Camera",
            Self::FilmPrint => "Film & Print",
            Self::FilmStock => "Film Stock",
            Self::PaperStock => "Paper Stock",
            Self::LookTransform => "Look Transform",
            Self::Input => "Input Transform",
            Self::Output => "Output",
        }
    }

    fn from_stored(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.stored() == value)
    }

    /// The groups a saved string names, in the inspector's order.
    /// `Exposure & Tone` is the older split and means both.
    pub fn selected(stored: &str) -> Vec<Self> {
        let mut chosen = Vec::new();
        let mut legacy = false;
        for value in stored.split('|').filter(|v| !v.is_empty()) {
            if value == "Exposure & Tone" {
                legacy = true;
            } else if let Some(group) = Self::from_stored(value) {
                chosen.push(group);
            }
        }
        if legacy {
            chosen.extend([Self::Exposure, Self::Tone]);
        }
        Self::ALL.into_iter().filter(|g| chosen.contains(g)).collect()
    }

    pub fn join(groups: &[Self]) -> String {
        groups.iter().map(|g| g.stored()).collect::<Vec<_>>().join("|")
    }

    /// Whether `path` is one of this family's parameters.
    pub fn keeps(self, path: &str) -> bool {
        match self {
            Self::Exposure => matches!(path, "prep.exposure_ev" | "camera.auto_exposure" | "camera.auto_exposure_method"),
            Self::Tone => [
                "prep.highlights",
                "prep.shadows",
                "prep.contrast",
                "prep.lift",
                "prep.gain",
                "prep.global_tone",
                "prep.black_point",
                "prep.white_point",
                "prep.expand",
            ]
            .contains(&path)
                || path.starts_with("post.film_expand."),
            Self::WhiteBalance => path.starts_with("io.raw_white_balance."),
            Self::Color => path.starts_with("prep.color_") || path == "prep.saturation" || path.starts_with("post.bhs_d6."),
            Self::Camera => path.starts_with("camera."),
            Self::FilmPrint => path.starts_with("film_render.") || path.starts_with("print_render."),
            Self::FilmStock | Self::PaperStock => false,
            Self::LookTransform => path == "io.render_look",
            Self::Input => path.starts_with("io.input"),
            Self::Output => path.starts_with("io.output_") || path == state::SIZE_TARGET,
        }
    }
}

/// The saved global reset: its groups and the values they keep. One blob,
/// as the Mac's versioned baseline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalResetBaseline {
    pub groups: Vec<ResetKeepGroup>,
    pub params: Value,
    pub film: String,
    pub paper: String,
    pub preview_space: String,
    pub crop: CropSettings,
    pub border: BorderSettings,
}

impl GlobalResetBaseline {
    pub fn keeps(&self, path: &str) -> bool {
        self.groups.iter().any(|g| g.keeps(path))
    }

    /// The baseline's value at `path`; null when it has none.
    pub fn param(&self, path: &str) -> &Value {
        json::get(&self.params, path)
    }

    /// Only the leaves `groups` keep, so the preferences file does not carry
    /// masks or unkept values.
    pub fn capture(params: &Value, groups: &[ResetKeepGroup]) -> Value {
        let mut out = Value::Object(serde_json::Map::new());
        copy_kept(params, "", groups, &mut out);
        out
    }

    /// Writes each kept leaf of the saved parameters into `out`. Objects are
    /// walked; arrays and scalars are leaves.
    pub fn restore(&self, out: &mut Value) {
        restore(&self.params, "", &self.groups, out);
    }
}

fn copy_kept(saved: &Value, path: &str, groups: &[ResetKeepGroup], out: &mut Value) {
    if let Value::Object(map) = saved {
        for (key, child) in map {
            let child_path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            copy_kept(child, &child_path, groups, out);
        }
    } else if groups.iter().any(|g| g.keeps(path)) {
        json::set(out, path, saved.clone());
    }
}

fn restore(saved: &Value, path: &str, groups: &[ResetKeepGroup], out: &mut Value) {
    if let Value::Object(map) = saved {
        for (key, child) in map {
            let child_path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            restore(child, &child_path, groups, out);
        }
    } else if groups.iter().any(|g| g.keeps(path)) {
        json::set(out, path, saved.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_groups_round_trip_and_the_old_split_reads_as_both() {
        let groups = ResetKeepGroup::selected("Tone|White Balance|Color");
        assert_eq!(groups, [ResetKeepGroup::Tone, ResetKeepGroup::WhiteBalance, ResetKeepGroup::Color]);
        assert_eq!(ResetKeepGroup::join(&groups), "Tone|White Balance|Color");
        assert_eq!(ResetKeepGroup::selected("Exposure & Tone"), [ResetKeepGroup::Exposure, ResetKeepGroup::Tone]);
        assert!(ResetKeepGroup::selected("nonsense").is_empty());
        assert_eq!(ResetKeepGroup::Color.title(), "Colour");
    }

    #[test]
    fn a_group_keeps_its_own_parameters_only() {
        assert!(ResetKeepGroup::Tone.keeps("prep.shadows"));
        assert!(ResetKeepGroup::Tone.keeps("post.film_expand.0"));
        assert!(!ResetKeepGroup::Tone.keeps("prep.saturation"));
        assert!(ResetKeepGroup::Color.keeps("prep.saturation"));
        assert!(ResetKeepGroup::Color.keeps("post.bhs_d6.exposure"));
        assert!(ResetKeepGroup::Color.keeps("post.bhs_d6.keep_brightness"));
        assert!(ResetKeepGroup::Output.keeps(crate::state::SIZE_TARGET));
        assert!(!ResetKeepGroup::FilmStock.keeps("film_render.grain.width"));
    }

    #[test]
    fn the_baseline_captures_only_the_kept_leaves() {
        let params = serde_json::json!({
            "prep": {"shadows": 25.0, "saturation": -40.0},
            "post": {"background_masks": [{"mask_png_base64": "big"}], "bhs_d6": {"exposure": 1.5, "keep_brightness": false}},
        });
        let captured = GlobalResetBaseline::capture(&params, &[ResetKeepGroup::Tone]);
        assert_eq!(crate::json::number(crate::json::get(&captured, "prep.shadows")), 25.0);
        assert!(crate::json::get(&captured, "prep.saturation").is_null());
        assert!(crate::json::get(&captured, "post.background_masks").is_null());
        assert_eq!(crate::json::number(crate::json::get(&captured, "post.bhs_d6.exposure")), 1.5);
    }

    #[test]
    fn the_baseline_restores_kept_leaves_and_leaves_the_rest() {
        let baseline = GlobalResetBaseline {
            groups: vec![ResetKeepGroup::Tone, ResetKeepGroup::Color],
            params: serde_json::json!({"prep": {"shadows": 25.0, "saturation": -40.0}, "post": {"bhs_d6": {"exposure": 1.5}}}),
            film: String::new(),
            paper: String::new(),
            preview_space: "sRGB".into(),
            crop: CropSettings::default(),
            border: BorderSettings::default(),
        };
        let mut out = serde_json::json!({"prep": {"shadows": 0.0, "saturation": 0.0}, "post": {"bhs_d6": {"exposure": 0.0}}});
        baseline.restore(&mut out);
        assert_eq!(crate::json::number(crate::json::get(&out, "prep.shadows")), 25.0);
        assert_eq!(crate::json::number(crate::json::get(&out, "prep.saturation")), -40.0);
        assert_eq!(crate::json::number(crate::json::get(&out, "post.bhs_d6.exposure")), 1.5);
        assert_eq!(crate::json::number(baseline.param("prep.shadows")), 25.0);
    }
}
