//! Export: the settings an app or the CLI asks for, the finished file's
//! geometry, and the names its files take.
//!
//! Writing the pixels is in [`crate::save`]; this module decides what is
//! written and where. A social canvas is the fixed-aspect posting canvas of
//! the reference app: 1 : 1, 4 : 5 or 9 : 16 with a 5% white margin, the
//! photograph fitted whole inside it.

pub mod geometry;
pub mod naming;
pub mod settings;

pub use geometry::{
    ExportGeometry, MAX_DIMENSION, border_thickness, compute_export_geometry,
    compute_export_output_size, pad_target, resize_target, social_canvas_size,
};
pub use naming::{CaptureTime, DEFAULT_TEMPLATE, TOKENS};
pub use settings::{
    BorderBasis, BorderOptions, ConflictAction, ExportPreset, ExportSettings, HdrOutput,
    MetadataPolicy, OutputColourSpace, OutputFormat, PadOptions, ResizeMode, ResizeOptions,
    SocialCanvas, TextWatermark, TiffBitDepth, WatermarkAnchor, WatermarkSettings, WatermarkSource,
};
