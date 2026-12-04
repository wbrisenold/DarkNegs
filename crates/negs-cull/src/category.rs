//! Facet's `CategoryFilter`, ported from `config/category_filter.py`.
//!
//! A category matches when every filter it declares matches. Only the filters
//! that can be decided from measured pixels and EXIF are represented here:
//! face count/ratio, group portrait, monochrome, silhouette, mean luminance,
//! ISO, shutter speed, focal length and f-stop. Tag filters are parsed by Facet
//! from a VLM's tags; this port keeps the same rule (case-insensitive set
//! intersection) but callers without tags pass an empty string, exactly as the
//! Python filter does for a photo whose tag column is empty.

use crate::score::Category;

/// A photo's measurable attributes, as Facet's category filters read them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhotoAttributes {
    pub face_count: u32,
    pub face_ratio: f64,
    pub is_group_portrait: bool,
    pub is_monochrome: bool,
    pub is_silhouette: bool,
    pub mean_luminance: f64,
    pub iso: Option<f64>,
    pub shutter_speed: Option<f64>,
    pub focal_length: Option<f64>,
    pub f_stop: Option<f64>,
}

/// One category's filter block, in `(min, max)` pairs as Facet stores them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CategoryFilter {
    pub face_ratio_min: Option<f64>,
    pub face_ratio_max: Option<f64>,
    pub face_count_min: Option<f64>,
    pub face_count_max: Option<f64>,
    pub iso_min: Option<f64>,
    pub iso_max: Option<f64>,
    pub shutter_speed_min: Option<f64>,
    pub shutter_speed_max: Option<f64>,
    pub luminance_min: Option<f64>,
    pub luminance_max: Option<f64>,
    pub focal_length_min: Option<f64>,
    pub focal_length_max: Option<f64>,
    pub f_stop_min: Option<f64>,
    pub f_stop_max: Option<f64>,
    pub has_face: Option<bool>,
    pub is_monochrome: Option<bool>,
    pub is_silhouette: Option<bool>,
    pub is_group_portrait: Option<bool>,
}

impl CategoryFilter {
    /// `true` when every declared filter matches; an empty filter matches all.
    pub fn matches(&self, photo: &PhotoAttributes) -> bool {
        self.explain_mismatch(photo).is_none()
    }

    /// Facet's `explain_mismatch`: the first failing rule, or `None`.
    pub fn explain_mismatch(&self, photo: &PhotoAttributes) -> Option<&'static str> {
        macro_rules! range {
            ($field:expr, $min:expr, $max:expr, $name:literal) => {{
                if let Some(min) = $min {
                    match $field {
                        Some(value) if value >= min => {}
                        _ => return Some(concat!($name, "_min")),
                    }
                }
                if let Some(max) = $max {
                    match $field {
                        Some(value) if value <= max => {}
                        _ => return Some(concat!($name, "_max")),
                    }
                }
            }};
        }

        range!(
            Some(photo.face_ratio),
            self.face_ratio_min,
            self.face_ratio_max,
            "face_ratio"
        );
        range!(
            Some(photo.face_count as f64),
            self.face_count_min,
            self.face_count_max,
            "face_count"
        );
        range!(photo.iso, self.iso_min, self.iso_max, "iso");
        range!(
            photo.shutter_speed,
            self.shutter_speed_min,
            self.shutter_speed_max,
            "shutter_speed"
        );
        range!(
            Some(photo.mean_luminance),
            self.luminance_min,
            self.luminance_max,
            "luminance"
        );
        range!(
            photo.focal_length,
            self.focal_length_min,
            self.focal_length_max,
            "focal_length"
        );
        range!(photo.f_stop, self.f_stop_min, self.f_stop_max, "f_stop");

        if self
            .has_face
            .is_some_and(|required| (photo.face_count > 0) != required)
        {
            return Some("has_face");
        }
        if self
            .is_monochrome
            .is_some_and(|required| photo.is_monochrome != required)
        {
            return Some("is_monochrome");
        }
        if self
            .is_silhouette
            .is_some_and(|required| photo.is_silhouette != required)
        {
            return Some("is_silhouette");
        }
        if self
            .is_group_portrait
            .is_some_and(|required| photo.is_group_portrait != required)
        {
            return Some("is_group_portrait");
        }
        None
    }
}

impl Category {
    /// Facet's filter block for the categories this port ships, from
    /// `config/scoring_config.default.json`.
    pub fn filter(self) -> CategoryFilter {
        match self {
            Category::GroupPortrait => CategoryFilter {
                face_ratio_min: Some(0.05),
                has_face: Some(true),
                is_group_portrait: Some(true),
                ..CategoryFilter::default()
            },
            Category::Silhouette => CategoryFilter {
                is_silhouette: Some(true),
                has_face: Some(true),
                face_ratio_min: Some(0.01),
                ..CategoryFilter::default()
            },
            Category::HumanOthers => CategoryFilter {
                has_face: Some(true),
                face_ratio_max: Some(0.05),
                ..CategoryFilter::default()
            },
            Category::LongExposure => CategoryFilter {
                shutter_speed_min: Some(1.0),
                shutter_speed_max: Some(10.0),
                ..CategoryFilter::default()
            },
            Category::Portrait => CategoryFilter {
                face_ratio_min: Some(0.05),
                has_face: Some(true),
                is_silhouette: Some(false),
                is_group_portrait: Some(false),
                is_monochrome: Some(false),
                ..CategoryFilter::default()
            },
            Category::PortraitBw => CategoryFilter {
                face_ratio_min: Some(0.05),
                has_face: Some(true),
                is_monochrome: Some(true),
                is_silhouette: Some(false),
                is_group_portrait: Some(false),
                ..CategoryFilter::default()
            },
            Category::Night => CategoryFilter {
                luminance_max: Some(0.15),
                ..CategoryFilter::default()
            },
            Category::Monochrome => CategoryFilter {
                is_monochrome: Some(true),
                ..CategoryFilter::default()
            },
            Category::Default => CategoryFilter::default(),
        }
    }

    /// Categories in Facet's priority order; the first match wins.
    ///
    /// Facet ships 34 categories. The ones left out here need a VLM's tags
    /// (astro, concert, street, wildlife, landscape, …) or a PyIQA/VLM signal,
    /// so their filters fail when a caller has no tags, which is the same
    /// outcome Facet gives a photo with an empty tag field. The nine below are
    /// the ones decidable from measured pixels and EXIF.
    pub const PRIORITY: [Category; 9] = [
        Category::GroupPortrait,
        Category::Silhouette,
        Category::Portrait,
        Category::PortraitBw,
        Category::LongExposure,
        Category::Night,
        Category::Monochrome,
        Category::HumanOthers,
        Category::Default,
    ];

    /// Facet's `determine_category` for this port's subset.
    pub fn determine(photo: &PhotoAttributes) -> Category {
        Self::PRIORITY
            .into_iter()
            .find(|category| category.filter().matches(photo))
            .unwrap_or(Category::Default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silhouette_outranks_portrait() {
        let photo = PhotoAttributes {
            face_count: 1,
            face_ratio: 0.2,
            is_silhouette: true,
            ..PhotoAttributes::default()
        };
        assert_eq!(Category::determine(&photo), Category::Silhouette);
    }

    #[test]
    fn small_face_ratio_is_human_others() {
        let photo = PhotoAttributes {
            face_count: 2,
            face_ratio: 0.03,
            mean_luminance: 0.5,
            ..PhotoAttributes::default()
        };
        assert_eq!(Category::determine(&photo), Category::HumanOthers);
    }

    #[test]
    fn shutter_between_one_and_ten_seconds_is_long_exposure() {
        let photo = PhotoAttributes {
            mean_luminance: 0.6,
            shutter_speed: Some(2.0),
            ..PhotoAttributes::default()
        };
        assert_eq!(Category::determine(&photo), Category::LongExposure);
    }

    #[test]
    fn missing_shutter_speed_never_matches_long_exposure() {
        let photo = PhotoAttributes {
            mean_luminance: 0.6,
            ..PhotoAttributes::default()
        };
        assert_eq!(Category::determine(&photo), Category::Default);
    }
}
