//! Film simulation engine: scanning, printing, stages and tiled export.
//!
//! Ports keep reference numeric precision, casts and parameter shapes.

#![expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::unreadable_literal,
    clippy::exhaustive_enums,
    missing_docs,
    missing_debug_implementations,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::missing_assert_message,
    reason = "film-engine ports keep source casts, tables and closed engine enum sets"
)]
#![expect(
    clippy::clone_on_ref_ptr,
    clippy::default_trait_access,
    clippy::float_cmp,
    clippy::fn_params_excessive_bools,
    clippy::items_after_statements,
    clippy::many_single_char_names,
    clippy::needless_pass_by_value,
    clippy::rc_buffer,
    clippy::return_self_not_must_use,
    clippy::similar_names,
    clippy::struct_excessive_bools,
    clippy::too_many_lines,
    clippy::unwrap_used,
    reason = "pipeline helpers mirror reference shapes, shared buffers and validated invariants"
)]

pub mod agx_blender;
pub mod bases;
pub mod catalog;
pub mod color_filters;
pub mod color_reference;
pub mod color_shaping;
pub mod convert;
pub mod couplers_presets;
pub mod data;
pub mod data_fs;
pub mod enlarger;
pub mod exposure_placement;
pub mod film_edge;
pub mod flat_field;
pub mod gamut_compression;
pub mod grain;
pub mod illuminants;
pub mod image_size;
pub mod input_gamut;
pub mod lut;
pub mod lut_export;
pub mod negative;
pub mod neutral_filters;
pub mod params;
pub mod pipeline;
pub mod post;
pub mod prep;
pub mod presets;
pub mod print_balance;
pub mod print_morph;
pub mod profile;
pub mod referent;
pub mod spectral_service;
pub mod stages;
pub mod tone_curve;

pub mod preview;
pub mod tiled_export;
