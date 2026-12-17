//! Film-model kernels: grain, halation, couplers, glare and illuminants.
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
    clippy::missing_panics_doc,
    clippy::missing_assert_message,
    reason = "film-model ports keep source casts, tables and closed engine enum sets"
)]
#![expect(
    clippy::float_cmp,
    clippy::fn_params_excessive_bools,
    clippy::items_after_statements,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "ported film kernels mirror reference signatures, constants and loop shapes"
)]

pub mod couplers;
pub mod density_curves;
pub mod diffusion;
pub mod emulsion;
pub mod glare;
pub mod grain;
pub mod illuminants;
