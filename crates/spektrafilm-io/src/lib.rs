//! Image and camera-RAW loading shared by the GUI, the CLI and
//! `decode_raw_gui`.
//!
//! Every loader returns an [`ImageBuf`] in the engine's input representation:
//! linear light, unclamped, in sRGB (BT.709) primaries with a D65 white.
//! - RAW files use `FlashRaw` on native builds (scene-referred).
//! - JPEG, PNG and TIFF are read through their embedded profile or colour
//!   metadata, with documented fallbacks for untagged files ([`colour`]).
//!
//! [`load_image_colour`] also reports what the file was read as
//! ([`InputColour`]), and takes the input interpretation override.
//!
//! [`save_image`] writes the rendered result as TIFF/PNG/JPEG, carrying
//! over the source file's camera metadata read by [`read_metadata`].

// Reference numeric tables and image-format ports keep explicit casts and their
// source precision; the lints below are suppressed at crate scope on purpose.
#![expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::unreadable_literal,
    missing_docs,
    missing_debug_implementations,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::missing_assert_message,
    clippy::exhaustive_enums,
    reason = "bit-exact image/colour ports keep source casts, tables and closed enums"
)]
#![expect(
    clippy::default_trait_access,
    clippy::float_cmp,
    clippy::fn_params_excessive_bools,
    clippy::struct_excessive_bools,
    clippy::format_push_string,
    clippy::items_after_statements,
    clippy::many_single_char_names,
    clippy::match_same_arms,
    clippy::needless_for_each,
    clippy::needless_pass_by_value,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::trivially_copy_pass_by_ref,
    clippy::unnecessary_wraps,
    clippy::verbose_bit_mask,
    reason = "codec and geometry helpers follow ported reference shapes and lowercase format suffixes"
)]

pub mod border;
pub mod bounded;
pub mod brightness;
pub mod colour;
pub mod crop;
pub mod encoding;
pub mod export;
pub mod film35;
pub mod icc;
pub mod image_size;
pub mod metadata;
pub mod raw;
pub mod resize;
pub mod save;
mod white_balance;

pub use colour::{InputColour, InputInterpretation, InputMode};
pub use metadata::{ImageMetadata, read_metadata};
pub use raw::{LensCorrection, RawDecoderPreference};
/// X-Trans demosaic choice. Kept for the engine's public decode options; the
/// native `FlashRaw` decoder chooses its own edge-aware demosaic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum XTransDemosaic {
    #[default]
    Markesteijn3,
    Markesteijn,
    Bilinear,
}
pub use save::save_image;
pub use white_balance::{
    CanonR5WhiteBalancePreset, DarktableCameraWhiteBalance, DarktableCameraWhiteBalancePreset,
    DarktableCameraWhiteBalanceTuning, ItcwbEstimate, RawWhiteBalance, RawWhiteBalanceMethod,
    RawWhiteBalanceMode, darktable_camera_white_balance, estimate_itcwb,
    estimate_itcwb_with_method, estimate_neutral_white_balance,
};

/// Read the exact per-channel As Shot multipliers recorded in a RAW file.
/// These are camera values, not a guessed Kelvin/tint conversion.
use std::path::Path;

use anyhow::{Context, Result, bail};
use spektrafilm_math::image::ImageBuf;

/// Which non-RAW formats [`load_image`] accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formats {
    /// Any format the `image` crate can decode (GUI).
    Any,
    /// Only TIFF, PNG and camera RAW; anything else is an error (CLI).
    TiffPngRaw,
}

/// Lower-cased file extension of `path`, or `""` when it has none.
fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// True if `ext` (lower case, without the dot) is a camera RAW
/// extension. The list only decides when to use the RAW decoder.
pub fn is_raw_extension(ext: &str) -> bool {
    matches!(
        ext,
        "dng"
            | "cr2"
            | "cr3"
            | "nef"
            | "nrw"
            | "arw"
            | "srf"
            | "sr2"
            | "raf"
            | "orf"
            | "rw2"
            | "pef"
            | "ptx"
            | "srw"
            | "x3f"
            | "iiq"
            | "3fr"
            | "ari"
            | "bay"
            | "crw"
            | "dcr"
            | "drf"
            | "erf"
            | "fff"
            | "k25"
            | "kdc"
            | "mef"
            | "mos"
            | "mrw"
            | "rwl"
    )
}

/// Whether the file extension selects the RAW decoder (case-insensitive).
pub fn is_raw(path: &Path) -> bool {
    is_raw_extension(&extension(path))
}

/// Load an image in the engine's representation, applying its EXIF
/// orientation. RAW extensions go to [`load_raw`] in both modes.
pub fn load_image(path: &Path, formats: Formats) -> Result<ImageBuf> {
    load_image_with_wb(path, formats, RawWhiteBalance::default())
}

/// [`load_image_colour`] with automatic input interpretation, without the report.
pub fn load_image_with_wb(path: &Path, formats: Formats, wb: RawWhiteBalance) -> Result<ImageBuf> {
    Ok(load_image_colour(
        path,
        formats,
        wb,
        LensCorrection::default(),
        &InputInterpretation::default(),
        RawDecoderPreference::Auto,
    )?
    .image)
}

/// An input in the engine's representation, and what it was read as.
pub struct LoadedImage {
    pub image: ImageBuf,
    pub native_highlight_reconstruction: bool,
    /// Post-reconstruction linear-RGB pixels at or above reference white.
    pub highlight_range_pixels: usize,
    pub as_shot_white_balance: Option<[Option<f32>; 4]>,
    pub colour: InputColour,
    /// A RAW whose decoder can apply [`LensCorrection`]; false for other files.
    pub lens_correction_supported: bool,
    /// The size of the whole photograph: `image`'s, unless a reduced read
    /// ([`load_image_colour_limited`]) returned less.
    pub full_size: (u32, u32),
}

/// Shared preview/export loader. RAW WB applies to RAW files only, and the
/// input interpretation to non-RAW files only: a RAW is always developed by
/// its decoder. A non-RAW file's white balance is already in its pixels, as
/// are its lens corrections. `decoder` is the caller's choice of RAW
/// backend ([`RawDecoderPreference`]); it is ignored for non-RAW files.
pub fn load_image_colour(
    path: &Path,
    formats: Formats,
    wb: RawWhiteBalance,
    lens: LensCorrection,
    interpretation: &InputInterpretation,
    decoder: RawDecoderPreference,
) -> Result<LoadedImage> {
    load_image_colour_scaled(path, formats, wb, lens, interpretation, 1.0, decoder)
}

/// As [`load_image_colour`], limiting native RAW development to this long side.
/// Other formats remain full size.
pub fn load_image_colour_limited(
    path: &Path,
    formats: Formats,
    wb: RawWhiteBalance,
    lens: LensCorrection,
    interpretation: &InputInterpretation,
    max_long_side: u32,
    decoder: RawDecoderPreference,
) -> Result<LoadedImage> {
    if is_raw(path) {
        let decoded = raw::decode_raw(
            path,
            raw::RawDecodeOptions {
                white_balance: wb,
                apply_orientation: true,
                lens_correction: lens,
                max_long_side,
                xtrans: XTransDemosaic::Markesteijn3,
                ..Default::default()
            },
            decoder,
        )?;
        let full_size = decoded
            .reduced_from
            .unwrap_or((decoded.image.width, decoded.image.height));
        return Ok(LoadedImage {
            image: decoded.image,
            native_highlight_reconstruction: decoded.native_highlight_reconstruction,
            highlight_range_pixels: decoded.highlight_range_pixels,
            as_shot_white_balance: decoded.as_shot_white_balance,
            colour: InputColour::raw(decoded.decoder),
            lens_correction_supported: decoded.lens_correction_supported,
            full_size,
        });
    }
    load_image_colour_scaled(path, formats, wb, lens, interpretation, 1.0, decoder)
}

/// As `load_image_colour`, with a reduced decode for interactive previews.
/// Non-RAW formats and the default full-resolution decode are unchanged.
/// A RAW preview uses `FlashRaw`'s 2x2 binning, then shrinks the half-size
/// frame; `decoder` is kept for saved edits and no longer selects a backend.
pub fn load_image_colour_scaled(
    path: &Path,
    formats: Formats,
    wb: RawWhiteBalance,
    lens: LensCorrection,
    interpretation: &InputInterpretation,
    decode_scale: f32,
    decoder: RawDecoderPreference,
) -> Result<LoadedImage> {
    let ext = extension(path);
    if is_raw_extension(&ext) {
        let decoded = raw::decode_raw(
            path,
            raw::RawDecodeOptions {
                white_balance: wb,
                apply_orientation: true,
                lens_correction: lens,
                decode_scale,
                max_long_side: 0,
                // A settled render gets the slower three-pass X-Trans demosaic;
                // an interactive frame gets one pass.
                xtrans: if decode_scale >= 1.0 {
                    XTransDemosaic::Markesteijn3
                } else {
                    XTransDemosaic::Markesteijn
                },
            },
            decoder,
        )?;
        let full_size = decoded
            .reduced_from
            .unwrap_or((decoded.image.width, decoded.image.height));
        return Ok(LoadedImage {
            image: decoded.image,
            native_highlight_reconstruction: decoded.native_highlight_reconstruction,
            highlight_range_pixels: decoded.highlight_range_pixels,
            as_shot_white_balance: decoded.as_shot_white_balance,
            colour: InputColour::raw(decoded.decoder),
            lens_correction_supported: decoded.lens_correction_supported,
            full_size,
        });
    }
    if formats == Formats::TiffPngRaw && !matches!(ext.as_str(), "tif" | "tiff" | "png") {
        bail!("unsupported image format: .{ext} (supported: tiff, png, raw)");
    }
    let (img, info, format) = decode_no_limits(path)?;
    let (image, colour) = colour::convert(
        img,
        &info,
        interpretation,
        format == image::ImageFormat::Png,
    )?;
    let full_size = (image.width, image.height);
    Ok(LoadedImage {
        image,
        native_highlight_reconstruction: false,
        highlight_range_pixels: 0,
        as_shot_white_balance: None,
        colour,
        lens_correction_supported: false,
        full_size,
    })
}

/// As [`load_image_colour_limited`], optionally bounding the kept working copy
/// to at most `max_pixels` pixels (0 disables the pixel cap and matches
/// [`load_image_colour_limited`] identically). A native RAW is developed by
/// `FlashRaw` and shrunk to both limits; [`LoadedImage::full_size`] still reports
/// the true upright photograph dimensions.
#[expect(
    clippy::too_many_arguments,
    reason = "loader accepts the full documented option set"
)]
pub fn load_image_colour_bounded(
    path: &Path,
    formats: Formats,
    wb: RawWhiteBalance,
    lens: LensCorrection,
    interpretation: &InputInterpretation,
    max_long_side: u32,
    max_pixels: usize,
    decoder: RawDecoderPreference,
) -> Result<LoadedImage> {
    if max_pixels == 0 {
        return load_image_colour_limited(
            path,
            formats,
            wb,
            lens,
            interpretation,
            max_long_side,
            decoder,
        );
    }
    let ext = extension(path);
    if is_raw_extension(&ext) {
        let mut loaded = load_image_colour_limited(
            path,
            formats,
            wb,
            lens,
            interpretation,
            max_long_side,
            decoder,
        )?;
        let target = bounded::kept_size(
            loaded.full_size.0,
            loaded.full_size.1,
            max_long_side,
            max_pixels as f64,
        );
        if target != (loaded.image.width, loaded.image.height) {
            loaded.image = bounded::downsample_reference(&loaded.image, target);
        }
        return Ok(loaded);
    }
    if formats == Formats::TiffPngRaw && !matches!(ext.as_str(), "tif" | "tiff" | "png") {
        bail!("unsupported image format: .{ext} (supported: tiff, png, raw)");
    }
    let (img, info, format) = decode_no_limits(path)?;
    let (image, colour) = colour::convert(
        img,
        &info,
        interpretation,
        format == image::ImageFormat::Png,
    )?;
    let full_size = (image.width, image.height);
    let target = bounded::kept_size(full_size.0, full_size.1, max_long_side, max_pixels as f64);
    let image = if target == full_size {
        image
    } else {
        bounded::downsample_reference(&image, target)
    };
    Ok(LoadedImage {
        image,
        native_highlight_reconstruction: false,
        highlight_range_pixels: 0,
        as_shot_white_balance: None,
        colour,
        lens_correction_supported: false,
        full_size,
    })
}

/// Decode with the `image` crate's memory limits disabled and apply the
/// EXIF/TIFF orientation tag, keeping what the file says about its colour.
/// The default 512 MiB cap rejects large float TIFFs (a 60 MP 32-bit RGB
/// frame alone is ~720 MiB). Local files are trusted.
fn decode_no_limits(
    path: &Path,
) -> Result<(image::DynamicImage, colour::FileColour, image::ImageFormat)> {
    let mut reader = image::ImageReader::open(path)
        .with_context(|| format!("opening image: {}", path.display()))?
        .with_guessed_format()
        .with_context(|| format!("detecting image format: {}", path.display()))?;
    reader.no_limits();
    let format = reader
        .format()
        .with_context(|| format!("unknown image format: {}", path.display()))?;
    let mut decoder = reader
        .into_decoder()
        .with_context(|| format!("decoding image: {}", path.display()))?;
    use image::ImageDecoder;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let open = || std::fs::File::open(path).map(std::io::BufReader::new);
    let mut info = colour::FileColour {
        icc: decoder.icc_profile().ok().flatten(),
        exif: decoder.exif_metadata().ok().flatten(),
        cmyk: matches!(
            decoder.original_color_type(),
            image::ExtendedColorType::Cmyk8 | image::ExtendedColorType::Cmyk16
        ),
        ..Default::default()
    };
    match format {
        image::ImageFormat::Png => info.png = open().ok().and_then(colour::tags::png_chunks),
        image::ImageFormat::Jpeg => {
            info.cmyk |= open().ok().and_then(colour::tags::jpeg_components) == Some(4);
        }
        image::ImageFormat::Tiff if info.icc.is_none() => {
            info.icc = open().ok().and_then(colour::tags::tiff_icc);
        }
        _ => {}
    }
    let mut img = image::DynamicImage::from_decoder(decoder)
        .with_context(|| format!("decoding image: {}", path.display()))?;
    img.apply_orientation(orientation);
    info.float = matches!(
        img,
        image::DynamicImage::ImageRgb32F(_) | image::DynamicImage::ImageRgba32F(_)
    );
    info.gray = !img.color().has_color();
    Ok((img, info, format))
}

/// Decode a camera RAW file to **linear** sRGB primaries, with its EXIF
/// orientation applied.
///
/// `FlashRaw` produces unclamped linear sRGB: values above 1 and negative
/// (outside-sRGB) coordinates are kept.
pub fn load_raw(path: &Path) -> Result<ImageBuf> {
    load_raw_with_wb(path, RawWhiteBalance::default())
}

/// Like [`load_raw`], using the selected input white balance. As shot uses
/// the camera white balance through the selected platform backend.
pub fn load_raw_with_wb(path: &Path, wb: RawWhiteBalance) -> Result<ImageBuf> {
    load_raw_impl(path, true, wb)
}

/// Same as [`load_raw`], but without applying the EXIF orientation.
/// The output keeps the sensor's native layout.
pub fn load_raw_unoriented(path: &Path) -> Result<ImageBuf> {
    load_raw_impl(path, false, RawWhiteBalance::default())
}

fn load_raw_impl(path: &Path, orient: bool, wb: RawWhiteBalance) -> Result<ImageBuf> {
    Ok(raw::decode_raw(
        path,
        raw::RawDecodeOptions {
            white_balance: wb,
            apply_orientation: orient,
            ..Default::default()
        },
        raw::RawDecoderPreference::Auto,
    )?
    .image)
}

/// [`load_raw_with_wb`] from the file's bytes: for browsers, which have no
/// files, and for callers already holding the bytes.
pub fn load_raw_bytes(bytes: &[u8], wb: RawWhiteBalance) -> Result<ImageBuf> {
    wb.validate()?;
    Ok(raw_bytes_image(bytes, wb, true)?.0)
}

/// [`load_raw_bytes`] without turning the image upright, and the EXIF
/// orientation (1 to 8) that would: for a caller that shrinks it first,
/// which then turns a smaller copy.
pub fn load_raw_bytes_unoriented(bytes: &[u8], wb: RawWhiteBalance) -> Result<(ImageBuf, u16)> {
    load_raw_bytes_unoriented_with(bytes, wb, |_| XTransDemosaic::default())
}

/// [`load_raw_bytes_unoriented`], demosaicing a Fuji X-Trans sensor as
/// `xtrans` says for its pixel count (the whole sensor's, before any crop).
/// Every other sensor ignores it.
pub fn load_raw_bytes_unoriented_with(
    bytes: &[u8],
    wb: RawWhiteBalance,
    _xtrans: impl FnOnce(usize) -> XTransDemosaic,
) -> Result<(ImageBuf, u16)> {
    wb.validate()?;
    raw_bytes_image(bytes, wb, false)
}

fn raw_bytes_image(bytes: &[u8], wb: RawWhiteBalance, orient: bool) -> Result<(ImageBuf, u16)> {
    let (raw, orientation) = raw::decode_bytes(
        bytes,
        raw::RawDecodeOptions {
            white_balance: wb,
            apply_orientation: orient,
            ..Default::default()
        },
    )?;
    Ok((raw.image, orientation))
}
