//! Image and camera-RAW loading shared by the GUI, the CLI and
//! `decode_raw_gui`.
//!
//! Every loader returns an [`ImageBuf`] in the engine's input representation:
//! linear light, unclamped, in sRGB (BT.709) primaries with a D65 white.
//! - RAW files use FlashRaw on native builds (scene-referred).
//! - JPEG, PNG and TIFF are read through their embedded profile or colour
//!   metadata, with documented fallbacks for untagged files ([`colour`]).
//!
//! [`load_image_colour`] also reports what the file was read as
//! ([`InputColour`]), and takes the input interpretation override.
//!
//! [`save_image`] writes the rendered result as TIFF/PNG/JPEG, carrying
//! over the source file's camera metadata read by [`read_metadata`].

pub mod border;
pub mod bounded;
pub mod brightness;
pub mod colour;
pub mod crop;
pub mod encoding;
pub mod export;
pub mod film35;
mod gain_map;
pub mod icc;
pub mod image_size;
pub mod lens;
pub mod metadata;
pub mod raw;
pub mod resize;
pub mod save;
mod white_balance;

pub use colour::{InputColour, InputInterpretation, InputMode};
pub use metadata::{ImageMetadata, read_metadata};
pub use raw::{LensCorrection, RawDecoderPreference};
pub use rawler::imgop::develop::XTransDemosaic;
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
use rayon::prelude::*;
use spektrafilm_math::image::ImageBuf;
use spektrafilm_math::precision::{Scalar, from_f32};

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
/// FlashRaw develops the whole frame and shrinks it, so a preview costs a
/// full develop; `decoder` is kept for saved edits and no longer selects a
/// backend.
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
                xtrans: if decode_scale >= 1.0 { XTransDemosaic::Markesteijn3 } else { XTransDemosaic::Markesteijn },
            },
            decoder,
        )?;
        let full_size = decoded
            .reduced_from
            .unwrap_or((decoded.image.width, decoded.image.height));
        return Ok(LoadedImage {
            image: decoded.image,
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
        as_shot_white_balance: None,
        colour,
        lens_correction_supported: false,
        full_size,
    })
}

/// As [`load_image_colour_limited`], optionally bounding the kept working copy
/// to at most `max_pixels` pixels (0 disables the pixel cap and matches
/// [`load_image_colour_limited`] identically). A native RAW is developed by
/// FlashRaw and shrunk to both limits; [`LoadedImage::full_size`] still reports
/// the true upright photograph dimensions.
#[allow(clippy::too_many_arguments)]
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
    let (image, colour) = colour::convert(img, &info, interpretation, format == image::ImageFormat::Png)?;
    let full_size = (image.width, image.height);
    let target = bounded::kept_size(full_size.0, full_size.1, max_long_side, max_pixels as f64);
    let image = if target == full_size {
        image
    } else {
        bounded::downsample_reference(&image, target)
    };
    Ok(LoadedImage {
        image,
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
            info.cmyk |= open().ok().and_then(colour::tags::jpeg_components) == Some(4)
        }
        image::ImageFormat::Tiff if info.icc.is_none() => {
            info.icc = open().ok().and_then(colour::tags::tiff_icc)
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
/// FlashRaw produces unclamped linear sRGB: values above 1 and negative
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

/// A RAW developed by rawler's sensor pipeline (browser builds and tests),
/// and the lens corrections it carries.
#[cfg(target_arch = "wasm32")]
pub(crate) struct RawlerImage {
    pub image: ImageBuf,
    /// The EXIF orientation (1 to 8), applied or not.
    pub orientation: u16,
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
    xtrans: impl FnOnce(usize) -> XTransDemosaic,
) -> Result<(ImageBuf, u16)> {
    wb.validate()?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        // FlashRaw picks its own X-Trans demosaic.
        let _ = xtrans;
        raw_bytes_image(bytes, wb, false)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let src = rawler::rawsource::RawSource::new_from_slice(bytes);
        let raw = develop_rawler(&src, false, wb, LensCorrection::default(), xtrans)?;
        Ok((raw.image, raw.orientation))
    }
}

/// Bytes to the engine's frame: FlashRaw on native builds, rawler in the
/// browser, which has no FlashRaw.
fn raw_bytes_image(bytes: &[u8], wb: RawWhiteBalance, orient: bool) -> Result<(ImageBuf, u16)> {
    #[cfg(not(target_arch = "wasm32"))]
    {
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
    #[cfg(target_arch = "wasm32")]
    {
        let src = rawler::rawsource::RawSource::new_from_slice(bytes);
        let raw = develop_rawler(
            &src,
            orient,
            wb,
            LensCorrection::default(),
            |_| XTransDemosaic::default(),
        )?;
        Ok((raw.image, raw.orientation))
    }
}

#[cfg(target_arch = "wasm32")]
fn develop_rawler(
    src: &rawler::rawsource::RawSource,
    orient: bool,
    wb: RawWhiteBalance,
    lens_correction: LensCorrection,
    xtrans: impl FnOnce(usize) -> XTransDemosaic,
) -> Result<RawlerImage> {
    develop_rawler_with(src, orient, wb, lens_correction, xtrans)
}

#[cfg(target_arch = "wasm32")]
fn develop_rawler_with(
    src: &rawler::rawsource::RawSource,
    orient: bool,
    wb: RawWhiteBalance,
    lens_correction: LensCorrection,
    xtrans: impl FnOnce(usize) -> XTransDemosaic,
) -> Result<RawlerImage> {
    use rawler::decoders::RawDecodeParams;
    let decode_params = RawDecodeParams::default();
    let raw = rawler::decode(src, &decode_params)
        .map_err(|e| anyhow::anyhow!("RAW decode failed: {e:?}"))?;
    let gain_maps = gain_map::read_from(src);
    let area = lens_area(&raw);
    let demosaic = xtrans(raw.width * raw.height);
    let mut image = develop_decoded_with(raw, wb, demosaic, &gain_maps)?;
    let profile = lens::read_profile_from(src);
    if lens_correction.enabled && let Some(profile) = &profile {
        let area = area
            .filter(|a| a.developed == (image.width as usize, image.height as usize))
            .map(|a| a.area);
        lens::apply(&mut image, profile, area);
    }
    let orientation = raw_exif_orientation(src, &decode_params);
    if orient {
        image = image.oriented(orientation);
    }
    Ok(RawlerImage { image, orientation })
}

/// The active area (where DNG lens opcodes are defined) relative to the image
/// rawler develops: the default crop within it.
#[cfg(target_arch = "wasm32")]
struct LensArea {
    area: lens::Area,
    developed: (usize, usize),
}

#[cfg(target_arch = "wasm32")]
fn lens_area(raw: &rawler::RawImage) -> Option<LensArea> {
    let active = raw.active_area?;
    let crop = raw.crop_area.unwrap_or(active);
    if crop.p.x < active.p.x || crop.p.y < active.p.y {
        return None;
    }
    Some(LensArea {
        area: [
            active.p.x as f64 - crop.p.x as f64,
            active.p.y as f64 - crop.p.y as f64,
            active.d.w as f64,
            active.d.h as f64,
        ],
        developed: (crop.d.w, crop.d.h),
    })
}

/// Develop an already decoded sensor; shared with the opt-in bounded loader tests.
#[cfg(test)]
fn develop_decoded(raw: rawler::RawImage, wb: RawWhiteBalance) -> Result<ImageBuf> {
    develop_decoded_with(raw, wb, XTransDemosaic::default(), &[])
}

fn develop_decoded_with(
    mut raw: rawler::RawImage,
    wb: RawWhiteBalance,
    xtrans: XTransDemosaic,
    gain_maps: &[gain_map::GainMap],
) -> Result<ImageBuf> {
    use rawler::imgop::develop::{Intermediate, ProcessingStep, RawDevelop};
    let mut dev = RawDevelop {
        xtrans,
        ..RawDevelop::default()
    };
    // Our `calibrate` replaces rawler's, which clips (see there).
    dev.steps
        .retain(|s| !matches!(s, ProcessingStep::SRgb | ProcessingStep::Calibrate));
    let pre_gain = gain_map::has_pre_demosaic(gain_maps, &raw);
    if pre_gain {
        dev.steps.retain(|s| !matches!(s, ProcessingStep::Rescale));
    }
    // rawler guards `decode` against panics but not `develop_intermediate`,
    // which still has `panic!`/`unimplemented!`/`assert!` paths for unusual
    // files (e.g. Fuji SuperCCD with an active area, non-3x3 colour matrices
    // without a D65 entry). The GUI loads on its UI thread, so turn a panic
    // into an error instead of taking the app down.
    let intermediate = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_> {
        white_balance::prepare(&mut raw, wb)?;
        if pre_gain {
            raw.apply_scaling().map_err(|e| anyhow::anyhow!("{e:?}"))?;
            gain_map::apply_full(gain_maps, &mut raw);
        }
        // The develop consumes the sensor data, so it never holds a second
        // copy; the rest (the matrices, the white balance) calibrates.
        let meta = without_data(&mut raw);
        let mut intermediate = dev
            .develop_intermediate_owned(raw)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        if gain_map::has_post_demosaic_cfa(gain_maps, &meta)
            && meta.fuji_rotation_width.is_none()
            && let Intermediate::ThreeColor(ref mut pixels) = intermediate
        {
            let active = gain_map::active_rect(&meta);
            let crop = meta.crop_area.or(meta.active_area).unwrap_or(active);
            if pixels.width == crop.d.w && pixels.height == crop.d.h {
                gain_map::apply_cfa_post_demosaic(gain_maps, pixels, crop.p.x, crop.p.y, active);
            }
        }
        let mut intermediate = calibrate(&meta, intermediate);
        white_balance::finish(&mut intermediate, wb, white_balance::is_monochrome(&meta))?;
        Ok(intermediate)
    }))
    .map_err(|p| anyhow::anyhow!("RAW develop failed: panicked: {}", panic_message(&p)))?
    .context("RAW develop failed")?;
    Ok(intermediate_to_image_buf(intermediate))
}

/// A copy of `raw` without its sensor data.
fn without_data(raw: &mut rawler::RawImage) -> rawler::RawImage {
    let data = std::mem::replace(
        &mut raw.data,
        rawler::rawimage::RawImageData::Integer(Vec::new()),
    );
    let meta = raw.clone();
    raw.data = data;
    meta
}

/// Text of a caught panic payload (`panic!` with a literal or a format).
fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    }
}

/// EXIF orientation tag (1..=8) of a RAW file, or 1 if it is missing or
/// unreadable. rawler only guards `decode` against panics, not the
/// metadata parsers. Orientation is best-effort (and the GUI calls this
/// on its UI thread), so a panic falls back to 1.
fn raw_exif_orientation(
    src: &rawler::rawsource::RawSource,
    params: &rawler::decoders::RawDecodeParams,
) -> u16 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rawler::get_decoder(src)
            .and_then(|d| d.raw_metadata(src, params))
            .ok()
            .and_then(|m| m.exif.orientation)
    }))
    .ok()
    .flatten()
    .unwrap_or(1)
}

/// Raw sensor values (white level 1) from which a pixel is desaturated toward
/// neutral, reaching neutral at the white level. See [`calibrate`].
const RAW_DESATURATE_FROM: f32 = 0.85;

use rawler::imgop::xyz::Illuminant;

/// Camera RGB → linear sRGB for a `ColorMatrix` given under `illuminant`.
///
/// The DNG matrix maps XYZ to camera, and the pipeline multiplies it by
/// sRGB→XYZ(D65), so it has to take **D65-referred** XYZ. A matrix stored for
/// another illuminant takes that illuminant's XYZ, and the same appearance
/// is `XYZ_illu = A(D65→illu) · XYZ_D65`, so it is post-multiplied by
/// `A(D65→illu)` — not by `A(illu→D65)`, which would expect illuminant-referred
/// input and double-adapt the hues (row normalisation then hides it at white).
fn camera_to_srgb_matrix(matrix: &[f32], illuminant: Illuminant) -> [[f32; 4]; 3] {
    use rawler::imgop::chromatic_adaption::bradford_adaption_matrix;
    use rawler::imgop::matrix::{multiply, normalize, pseudo_inverse};
    use rawler::imgop::xyz::SRGB_TO_XYZ_D65;
    let matrix = if illuminant == Illuminant::D65 || matrix.len() != 9 {
        matrix.to_vec()
    } else {
        let m: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| matrix[i * 3 + j]));
        multiply(&m, &bradford_adaption_matrix(&Illuminant::D65, &illuminant))
            .as_flattened()
            .to_vec()
    };
    let mut xyz2cam = [[0.0f32; 3]; 4];
    for (i, row) in matrix.as_chunks::<3>().0.iter().take(4).enumerate() {
        xyz2cam[i].copy_from_slice(row);
    }
    pseudo_inverse(normalize(multiply(&xyz2cam, &SRGB_TO_XYZ_D65)))
}

/// rawler 0.8's Calibrate step (white balance, then camera RGB → linear
/// sRGB through the camera's D65 matrix, Bradford-adapted when it has
/// none), without its final `clip_euclidean_norm_avg`. That clip floored
/// negative channels (colours outside sRGB) and rescaled every pixel with a
/// channel above 1, whether or not the sensor had clipped there, so bright
/// but unclipped highlights lost their linearity and saturation. Here the
/// result stays linear and unclamped, and there is no highlight
/// reconstruction: a pixel that reaches the white level is blended toward
/// the neutral of the same luminance — not at all below
/// [`RAW_DESATURATE_FROM`] of the white level, fully at it.
fn calibrate(
    raw: &rawler::RawImage,
    intermediate: rawler::imgop::develop::Intermediate,
) -> rawler::imgop::develop::Intermediate {
    use rawler::imgop::develop::Intermediate;
    let (illuminant, matrix) = raw
        .color_matrix_find_first([
            Illuminant::D65,
            Illuminant::A,
            Illuminant::B,
            Illuminant::C,
            Illuminant::D50,
            Illuminant::D55,
            Illuminant::D75,
            Illuminant::Daylight,
            Illuminant::Flash,
        ])
        .unwrap_or((
            Illuminant::D65,
            vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        ));
    let cam2rgb = camera_to_srgb_matrix(&matrix, illuminant);
    let wb = if raw.wb_coeffs[0].is_nan() {
        [1.0; 4]
    } else {
        raw.wb_coeffs
    };
    let luma = [0.2126f32, 0.7152, 0.0722];
    let develop = |cam: &[f32]| -> [f32; 3] {
        let mut rgb = [0.0f32; 3];
        for (c, &v) in cam.iter().enumerate() {
            for (i, out) in rgb.iter_mut().enumerate() {
                *out += cam2rgb[i][c] * v * wb[c];
            }
        }
        let peak = cam.iter().copied().fold(0.0f32, f32::max);
        let t = ((peak - RAW_DESATURATE_FROM) / (1.0 - RAW_DESATURATE_FROM)).clamp(0.0, 1.0);
        if t > 0.0 {
            let t = t * t * (3.0 - 2.0 * t);
            let y = luma[0] * rgb[0] + luma[1] * rgb[1] + luma[2] * rgb[2];
            rgb = rgb.map(|v| v + (y - v) * t);
        }
        rgb
    };
    match intermediate {
        Intermediate::ThreeColor(mut pixels) => {
            pixels.data.par_iter_mut().for_each(|p| *p = develop(p));
            Intermediate::ThreeColor(pixels)
        }
        Intermediate::FourColor(pixels) => {
            let mut data: Vec<[f32; 3]> =
                pixels.data.iter().map(|p| [p[0], p[1], p[2]]).collect();
            data.par_iter_mut().for_each(|p| *p = develop(p));
            Intermediate::ThreeColor(rawler::pixarray::Color2D::new_with(
                data,
                pixels.width,
                pixels.height,
            ))
        }
        mono @ Intermediate::Monochrome(_) => mono,
    }
}

/// Convert rawler's developed output to RGB, unclamped. Monochrome is copied
/// into all three channels; FourColor (only without calibration) drops the
/// fourth channel.
fn intermediate_to_image_buf(intermediate: rawler::imgop::develop::Intermediate) -> ImageBuf {
    use rawler::imgop::develop::Intermediate;

    let (w, h, scalars): (usize, usize, Vec<Scalar>) = match intermediate {
        Intermediate::Monochrome(pixels) => {
            let mut out = vec![from_f32(0.0); pixels.width * pixels.height * 3];
            out.par_chunks_exact_mut(3)
                .zip(pixels.data.par_iter())
                .for_each(|(dst, &v)| dst.fill(from_f32(v)));
            (pixels.width, pixels.height, out)
        }
        // The same f32s, in their buffer.
        #[cfg(not(feature = "precision-f64"))]
        Intermediate::ThreeColor(pixels) => (pixels.width, pixels.height, flatten_rgb(pixels.data)),
        #[cfg(feature = "precision-f64")]
        Intermediate::ThreeColor(pixels) => {
            let mut out = vec![from_f32(0.0); pixels.width * pixels.height * 3];
            out.par_chunks_exact_mut(3)
                .zip(pixels.data.par_iter())
                .for_each(|(dst, src)| {
                    dst.copy_from_slice(&[from_f32(src[0]), from_f32(src[1]), from_f32(src[2])]);
                });
            (pixels.width, pixels.height, out)
        }
        Intermediate::FourColor(pixels) => {
            let mut out = vec![from_f32(0.0); pixels.width * pixels.height * 3];
            out.par_chunks_exact_mut(3)
                .zip(pixels.data.par_iter())
                .for_each(|(dst, src)| {
                    dst.copy_from_slice(&[from_f32(src[0]), from_f32(src[1]), from_f32(src[2])]);
                });
            (pixels.width, pixels.height, out)
        }
    };
    ImageBuf::from_data(w as u32, h as u32, scalars)
}

/// RGB pixels as their channels, without a copy.
#[cfg(not(feature = "precision-f64"))]
fn flatten_rgb(pixels: Vec<[f32; 3]>) -> Vec<f32> {
    let mut pixels = std::mem::ManuallyDrop::new(pixels);
    let (ptr, len, capacity) = (pixels.as_mut_ptr(), pixels.len(), pixels.capacity());
    // SAFETY: [f32; 3] is three f32s with f32's alignment, so the allocation
    // is one of `capacity * 3` f32s, `len * 3` of them initialised.
    unsafe { Vec::from_raw_parts(ptr.cast::<f32>(), len * 3, capacity * 3) }
}

#[cfg(test)]
mod wb_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_extension_list() {
        for ext in ["nef", "dng", "cr3", "arw", "raf", "orf", "rwl"] {
            assert!(is_raw_extension(ext), "{ext}");
        }
        for ext in ["png", "tif", "jpg", "NEF", ""] {
            assert!(!is_raw_extension(ext), "{ext}");
        }
    }

    // No real camera file reliably reaches every `Intermediate` variant:
    // with rawler 0.8's default steps, Calibrate always turns FourColor
    // into ThreeColor (falling back to an identity matrix), and Monochrome
    // needs a true monochrome sensor. So test the conversion on synthetic
    // data. 3 px wide x 2 px high so width/height mixups show.
    mod intermediate {
        use super::super::intermediate_to_image_buf;
        use rawler::imgop::develop::Intermediate;
        use rawler::pixarray::{Color2D, PixF32};
        use spektrafilm_math::precision::{Scalar, from_f32};

        fn s(v: &[f32]) -> Vec<Scalar> {
            v.iter().copied().map(from_f32).collect()
        }

        #[test]
        fn monochrome_is_copied_into_rgb_unclamped() {
            let px = vec![0.25, -0.5, 1.5, 0.0, -0.0, 0.125];
            let img =
                intermediate_to_image_buf(Intermediate::Monochrome(PixF32::new_with(px, 3, 2)));
            assert_eq!((img.width, img.height), (3, 2));
            #[rustfmt::skip]
            let want = s(&[
                0.25, 0.25, 0.25,  -0.5, -0.5, -0.5,  1.5, 1.5, 1.5,
                0.0, 0.0, 0.0,     -0.0, -0.0, -0.0,  0.125, 0.125, 0.125,
            ]);
            assert_eq!(img.data, want);
        }

        #[test]
        fn three_color_keeps_channel_order_unclamped() {
            let px = vec![
                [0.1, 0.2, 0.3],
                [-1.0, 0.5, 2.0],
                [0.0, -0.25, 0.75],
                [1.0, 1.0, -1.0],
                [0.4, 0.5, 0.6],
                [0.7, 0.8, 0.9],
            ];
            let img =
                intermediate_to_image_buf(Intermediate::ThreeColor(Color2D::new_with(px, 3, 2)));
            assert_eq!((img.width, img.height), (3, 2));
            #[rustfmt::skip]
            let want = s(&[
                0.1, 0.2, 0.3,  -1.0, 0.5, 2.0,  0.0, -0.25, 0.75,
                1.0, 1.0, -1.0,  0.4, 0.5, 0.6,  0.7, 0.8, 0.9,
            ]);
            assert_eq!(img.data, want);
        }

        #[test]
        fn four_color_drops_fourth_channel_and_clamps() {
            let px = vec![
                [0.1, 0.2, 0.3, 9.0],
                [-1.0, 0.5, 2.0, 9.0],
                [0.0, -0.25, 0.75, -9.0],
                [1.0, 1.0, -1.0, 9.0],
                [0.4, 0.5, 0.6, 9.0],
                [0.7, 0.8, 0.9, 9.0],
            ];
            let img =
                intermediate_to_image_buf(Intermediate::FourColor(Color2D::new_with(px, 3, 2)));
            assert_eq!((img.width, img.height), (3, 2));
            #[rustfmt::skip]
            let want = s(&[
                0.1, 0.2, 0.3,  -1.0, 0.5, 2.0,  0.0, -0.25, 0.75,
                1.0, 1.0, -1.0,  0.4, 0.5, 0.6,  0.7, 0.8, 0.9,
            ]);
            assert_eq!(img.data, want);
        }
    }

    /// A camera's matrix for one illuminant is the same matrix for D65 after
    /// the adaptation, so recovering D65 must land on the D65 matrix. The old
    /// direction (`A(illu→D65)`) missed it by ~0.3 to 7 in matrix elements.
    #[test]
    fn illuminant_matrix_is_adapted_towards_d65_not_away_from_it() {
        use rawler::imgop::chromatic_adaption::adapt_bradford;
        use rawler::imgop::xyz::Illuminant;
        use super::camera_to_srgb_matrix;
        // Nikon Z f, `ColorMatrix1` of the DNGs in `web/sample` (D65).
        let m65: [[f32; 3]; 3] = [
            [1.1607, -0.4491, -0.0977],
            [-0.4522, 1.2460, 0.2304],
            [-0.0458, 0.1519, 0.7616],
        ];
        // The same camera's matrix as a D50-tagged file would carry it.
        let m50 = adapt_bradford(&Illuminant::D50, &Illuminant::D65, &m65);
        let from_d65 = camera_to_srgb_matrix(m65.as_flattened(), Illuminant::D65);
        let from_d50 = camera_to_srgb_matrix(m50.as_flattened(), Illuminant::D50);
        for i in 0..3 {
            for j in 0..3 {
                let diff = (from_d65[i][j] - from_d50[i][j]).abs();
                assert!(diff < 1e-4, "[{i}][{j}]: D65 {from_d65:?} vs D50 {from_d50:?}");
            }
        }
    }

    #[test]
    fn panic_message_reads_str_and_string_payloads() {
        // libtest captures the panic output, so no need to touch the
        // (process-global) panic hook.
        let quiet = |f: fn()| panic_message(&std::panic::catch_unwind(f).unwrap_err());
        assert_eq!(quiet(|| panic!("literal")), "literal");
        assert_eq!(quiet(|| panic!("formatted {}", 42)), "formatted 42");
        assert_eq!(quiet(|| std::panic::panic_any(7u8)), "unknown panic");
    }

    #[test]
    fn cli_mode_rejects_other_formats() {
        let err = load_image(Path::new("does-not-matter.jpg"), Formats::TiffPngRaw).unwrap_err();
        assert_eq!(
            err.to_string(),
            "unsupported image format: .jpg (supported: tiff, png, raw)"
        );
    }
}
