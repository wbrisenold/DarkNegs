//! Facet's default `cull_profiles`, from `config/scoring_config.default.json`.
//!
//! These are the settings an auto-cull pass reads: how strictly a frame is kept,
//! the eyes-closed and expression cut-offs, how many frames a group must keep,
//! and the similarity threshold that decides what a group is. The port keeps the
//! data 1:1; the pass that consumes it lives with the caller.

/// One cull profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CullProfile {
    pub strictness: f64,
    pub eyes_closed_max: f64,
    pub poor_expression_min: f64,
    pub keep_min_per_group: usize,
    pub similarity_threshold: f64,
}

/// `cull_profiles.profiles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileName {
    Balanced,
    Wedding,
    Sports,
    Concert,
    Wildlife,
}

impl ProfileName {
    pub const ALL: [ProfileName; 5] = [
        ProfileName::Balanced,
        ProfileName::Wedding,
        ProfileName::Sports,
        ProfileName::Concert,
        ProfileName::Wildlife,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ProfileName::Balanced => "balanced",
            ProfileName::Wedding => "wedding",
            ProfileName::Sports => "sports",
            ProfileName::Concert => "concert",
            ProfileName::Wildlife => "wildlife",
        }
    }

    pub fn profile(self) -> CullProfile {
        match self {
            ProfileName::Balanced => CullProfile {
                strictness: 50.0,
                eyes_closed_max: 4.0,
                poor_expression_min: 4.0,
                keep_min_per_group: 1,
                similarity_threshold: 85.0,
            },
            ProfileName::Wedding => CullProfile {
                strictness: 35.0,
                eyes_closed_max: 5.0,
                poor_expression_min: 5.0,
                keep_min_per_group: 2,
                similarity_threshold: 90.0,
            },
            ProfileName::Sports => CullProfile {
                strictness: 85.0,
                eyes_closed_max: 2.0,
                poor_expression_min: 0.0,
                keep_min_per_group: 1,
                similarity_threshold: 80.0,
            },
            ProfileName::Concert => CullProfile {
                strictness: 55.0,
                eyes_closed_max: 2.0,
                poor_expression_min: 0.0,
                keep_min_per_group: 1,
                similarity_threshold: 85.0,
            },
            ProfileName::Wildlife => CullProfile {
                strictness: 70.0,
                eyes_closed_max: 0.0,
                poor_expression_min: 0.0,
                keep_min_per_group: 1,
                similarity_threshold: 82.0,
            },
        }
    }
}

/// `cull_profiles.default`.
pub const DEFAULT_PROFILE: ProfileName = ProfileName::Balanced;
