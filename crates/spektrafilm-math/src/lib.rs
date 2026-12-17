//! Numeric kernels shared by the film engine: colour spaces, spectral
//! upsampling, interpolation, image buffers and NumPy-compatible samplers.

// Reference numeric tables and bit-exact ports keep their source precision and
// explicit casts. Silencing these lints here is intentional: changing the casts
// or digit grouping must not alter render results.
#![expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::unreadable_literal,
    missing_docs,
    reason = "bit-exact numeric ports and reference tables keep explicit casts and source precision"
)]
// Ported kernels keep the reference signatures, short variable names and assert
// forms so they stay comparable with the Python implementation.
#![expect(
    clippy::fn_params_excessive_bools,
    clippy::many_single_char_names,
    clippy::missing_assert_message,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::similar_names,
    reason = "numeric ports keep reference implementation signatures and assertions"
)]

pub mod colorspace;
#[rustfmt::skip]
pub mod colorspace_data;
pub mod fft_conv;
pub mod gaussian;
pub mod image;
pub mod interp;
pub mod lut;
pub mod npy;
pub mod numpy_rng;
pub mod pchip3d;
pub mod precision;
pub mod spectral;
pub mod stats;
pub mod tetra3d;
pub mod vforce;

pub use precision::Scalar;
