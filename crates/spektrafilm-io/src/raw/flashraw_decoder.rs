//! `FlashRaw`: the RAW developer every native build decodes with.
//!
//! It develops with its own validated demosaic (AHD on Bayer, edge-aware on
//! X-Trans), reconstructs clipped highlights, and applies no noise reduction,
//! so the film model still sees sensor noise. Its lens handling is opcode-based
//! (shading), never geometric, so lens corrections are reported unsupported.
//!
//! `FlashRaw` reads full frame and uses `HalfSize` demosaic when requested
//! (scale <= 0.5 or limit*2 <= long side), then resizes if needed. A reduced
//! read asks for 2x2 binning, which decodes no slower than full frame and
//! yields half resolution for editor previews.
use std::path::Path;

use anyhow::{Context, Result, bail};
use flashraw::{
    ColorSpace, DecodeOptions, FlashRaw, Highlights, NoiseReduction, OutputFormat, WhiteBalanceMode,
};
use spektrafilm_math::image::ImageBuf;

use super::{RawDecodeOptions, RawDecoder, RawImage};

/// Linear reference white used for highlight-range diagnostics.
const HIGHLIGHT_RANGE_CEILING: f32 = 1.0;
use crate::RawWhiteBalanceMode;

pub struct FlashRawDecoder;

impl RawDecoder for FlashRawDecoder {
    fn name(&self) -> &'static str {
        "flashraw"
    }

    fn decode(&self, path: &Path, options: RawDecodeOptions) -> Result<RawImage> {
        let raw = FlashRaw::open_path(path)
            .with_context(|| format!("opening {} with FlashRaw", path.display()))?;
        let (image, _, _) = develop(raw, options, &path.display().to_string())?;
        Ok(image)
    }
}

/// The same develop from a file already in memory, and the file's EXIF
/// orientation (1 to 8): the browser's and the CLI's byte routes.
pub fn decode_bytes(bytes: &[u8], options: RawDecodeOptions) -> Result<(RawImage, u16)> {
    let raw = FlashRaw::open(bytes.to_vec()).context("opening bytes with FlashRaw")?;
    let (image, orientation, _) = develop(raw, options, "bytes")?;
    Ok((image, orientation))
}

/// Develop `raw`; also the EXIF orientation and the whole upright size.
fn develop(
    raw: FlashRaw<'_>,
    options: RawDecodeOptions,
    what: &str,
) -> Result<(RawImage, u16, (u32, u32))> {
    options.white_balance.validate()?;
    let mut decode = DecodeOptions::new(OutputFormat::LinearRgbF32);
    decode.white_balance = match options.white_balance.mode {
        // Camera presets read the camera's own balance. FlashRaw has no
        // darktable preset tables and does not expose camera-specific
        // multipliers, so we use AsShot and cannot return exact camera gains.
        RawWhiteBalanceMode::AsShot | RawWhiteBalanceMode::CameraPreset => WhiteBalanceMode::AsShot,
        _ => WhiteBalanceMode::Daylight,
    };
    decode.color_space = ColorSpace::Srgb;
    let metadata = raw.metadata();
    let full_size = (metadata.width, metadata.height);
    let half_size = half_size_read(
        metadata.width.max(metadata.height),
        options.decode_scale,
        options.max_long_side,
    );
    // Auto resolves to AHD on Bayer and edge-aware on X-Trans. Binning is
    // FlashRaw's fastest full-frame read; a preview that shows at most half
    // the sensor loses no visible detail, and exports keep the full demosaic.
    decode.demosaic = if half_size {
        flashraw::Demosaic::HalfSize
    } else {
        flashraw::Demosaic::Auto
    };
    decode.noise_reduction = NoiseReduction::Off;
    decode.luma_noise_reduction = 0.0;
    decode.chroma_noise_reduction = 0.0;
    // Keep FlashRaw highlight reconstruction in linear decode path. This
    // preserves decoder-native recovery before RGB values reach film stages.
    decode.highlights = Highlights::Reconstruct;
    decode.crop = true;
    let frame = raw
        .decode(decode)
        .with_context(|| format!("decoding {what} with FlashRaw"))?;
    let (width, height) = (frame.width(), frame.height());
    let count = (width as usize)
        .checked_mul(height as usize)
        .filter(|&n| n > 0 && n <= 200_000_000)
        .ok_or_else(|| anyhow::anyhow!("Invalid FlashRaw dimensions"))?;
    let pixels = frame
        .as_f32()
        .context("FlashRaw returned no single-precision pixels")?;
    ensure_size(pixels.len(), count)?;
    if !pixels.iter().all(|v| v.is_finite()) {
        bail!("FlashRaw returned non-finite RGB values");
    }
    let highlight_range_pixels = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|pixel| pixel.iter().any(|value| *value >= HIGHLIGHT_RANGE_CEILING))
        .count();
    let mut rgb = pixels.to_vec();
    crate::white_balance::finish_rgb(&mut rgb, options.white_balance, false)?;
    #[cfg(not(feature = "precision-f64"))]
    let data: Vec<spektrafilm_math::precision::Scalar> = rgb;
    #[cfg(feature = "precision-f64")]
    let data: Vec<spektrafilm_math::precision::Scalar> = {
        use rayon::prelude::*;
        use spektrafilm_math::precision::from_f32;
        rgb.into_par_iter().map(from_f32).collect()
    };
    // Linear output keeps the sensor orientation; apply the file's own EXIF
    // orientation here, as the engine expects an upright frame.
    let orientation = frame.orientation.exif() as u16;
    let pending = if options.apply_orientation {
        orientation
    } else {
        1
    };
    let image = ImageBuf::from_data(width, height, data).oriented(pending);
    // `reduced_from` is the whole frame upright, as the engine reports it.
    // A binned read is half the default crop, so FlashRaw's own crop size is
    // the photograph's; the x2 fallback covers a file that reports none.
    let full = if half_size {
        let (mut w, mut h) = full_size;
        if w == 0 || h == 0 {
            (w, h) = (image.width * 2, image.height * 2);
        }
        if pending >= 5 { (h, w) } else { (w, h) }
    } else {
        (image.width, image.height)
    };
    // FlashRaw reads the full frame; shrink the whole develop here when the
    // requested long side is smaller than the photograph.
    let long = full.0.max(full.1);
    let requested = if options.max_long_side > 0 {
        long.min(options.max_long_side)
    } else {
        long
    };
    let scaled = if options.decode_scale < 1.0 && options.decode_scale > 0.0 {
        ((f64::from(long) * f64::from(options.decode_scale)).round() as u32).max(1)
    } else {
        long
    };
    let target = requested.min(scaled);
    let size = if target < long {
        let ratio = f64::from(target) / f64::from(long);
        (
            ((f64::from(full.0) * ratio).round() as u32).max(1),
            ((f64::from(full.1) * ratio).round() as u32).max(1),
        )
    } else {
        (image.width, image.height)
    };
    // A binned read already is half size, so a half-size request needs no
    // resample of its own.
    let (image, reduced_from) = if size != (image.width, image.height) {
        (crate::resize::catmull_rom(&image, size), Some(full))
    } else if size != full {
        (image, Some(full))
    } else {
        (image, None)
    };
    Ok((
        RawImage {
            image,
            native_highlight_reconstruction: true,
            highlight_range_pixels,
            // FlashRaw does not expose camera-specific WB multipliers.
            as_shot_white_balance: None,
            reduced_from,
            lens_correction_supported: false,
            decoder_version: None,
        },
        orientation,
        full,
    ))
}

/// Whether a reduced read should ask for 2x2 binning: the target long side is
/// at most half the photograph's. `scale` is the requested fraction, `limit` an
/// optional long-side cap.
fn half_size_read(long: u32, scale: f32, limit: u32) -> bool {
    let long = long.max(1);
    let by_scale = scale > 0.0 && scale <= 0.5;
    let by_limit = limit > 0 && limit.saturating_mul(2) <= long;
    by_scale || by_limit
}

fn ensure_size(len: usize, count: usize) -> Result<()> {
    if len != count * 3 {
        bail!("FlashRaw returned {len} values for {count} RGB pixels");
    }
    Ok(())
}

/// One embedded preview found by `FlashRaw` from the file's header.
pub struct PreviewJpeg {
    pub bytes: Vec<u8>,
    /// As stored, before orientation.
    pub width: u32,
    pub height: u32,
    /// EXIF orientation (1 to 8) to apply to the stored pixels.
    pub orientation: u16,
}

/// The smallest embedded JPEG at least `max_long_side` on its long side and of
/// the largest preview's shape, else the largest. `None` when the file has no
/// JPEG preview `FlashRaw` can find.
pub fn preview_jpeg(path: &Path, max_long_side: u32) -> Option<PreviewJpeg> {
    let raw = FlashRaw::open_path(path).ok()?;
    let previews = raw.previews();
    let largest = previews
        .iter()
        .max_by_key(|p| (u64::from(p.width) * u64::from(p.height), p.length))?;
    let ratio = |w: u32, h: u32| f64::from(w) / f64::from(h.max(1));
    let shape = ratio(largest.width, largest.height);
    let shaped =
        |p: &&flashraw::PreviewInfo| ((ratio(p.width, p.height) - shape) / shape).abs() <= 0.015;
    let chosen = previews
        .iter()
        .filter(shaped)
        .filter(|p| p.width.max(p.height) >= max_long_side)
        .min_by_key(|p| (p.width.max(p.height), p.length))
        .or_else(|| {
            previews
                .iter()
                .filter(shaped)
                .max_by_key(|p| p.width.max(p.height))
        })
        .unwrap_or(largest);
    let bytes = raw.preview_bytes(chosen).ok()?.to_vec();
    Some(PreviewJpeg {
        bytes,
        width: chosen.width,
        height: chosen.height,
        orientation: chosen.orientation.exif() as u16,
    })
}

/// Shape read from a file's header, keyed by path, size and modification
/// time: a rewritten file misses.
type ShapeKey = (std::path::PathBuf, u64, Option<std::time::SystemTime>);

type ShapeCache = std::sync::Mutex<std::collections::HashMap<ShapeKey, Option<(u16, f64)>>>;

/// Shapes read so far. Strip and grid ask for one photograph more than once;
/// each version of the file is opened once.
fn shape_cache() -> &'static ShapeCache {
    static SHAPES: std::sync::OnceLock<ShapeCache> = std::sync::OnceLock::new();
    SHAPES.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Above this the cache starts again: bounded memory on a huge tree.
const SHAPE_CACHE_LIMIT: usize = 8192;

/// The photograph's shape as shown upright, from the largest preview and the
/// file's orientation: `(orientation, width ÷ height)`. Cached by path, size
/// and modification time.
pub fn preview_shape(path: &Path) -> Option<(u16, f64)> {
    let Some(key) = std::fs::metadata(path)
        .ok()
        .map(|meta| (path.to_path_buf(), meta.len(), meta.modified().ok()))
    else {
        return preview_shape_uncached(path);
    };
    if let Some(shape) = shape_cache()
        .lock()
        .expect("lock poisoned")
        .get(&key)
        .copied()
    {
        return shape;
    }
    let shape = preview_shape_uncached(path);
    let mut cache = shape_cache().lock().expect("lock poisoned");
    if cache.len() >= SHAPE_CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(key, shape);
    shape
}

/// `preview_shape` without the cache: one `FlashRaw` open for the header.
fn preview_shape_uncached(path: &Path) -> Option<(u16, f64)> {
    let raw = FlashRaw::open_path(path).ok()?;
    let largest = raw
        .previews()
        .iter()
        .max_by_key(|p| (u64::from(p.width) * u64::from(p.height), p.length))?;
    let orientation = largest.orientation.exif() as u16;
    let turned = orientation >= 5;
    let ratio = if turned {
        f64::from(largest.height) / f64::from(largest.width.max(1))
    } else {
        f64::from(largest.width) / f64::from(largest.height.max(1))
    };
    Some((orientation, ratio))
}

/// A full `FlashRaw` develop, display-ready sRGB RGBA8, oriented and no larger
/// than `max_long_side`: the fallback when a RAW has no embedded JPEG.
pub fn thumbnail_rgba(path: &Path, max_long_side: u32) -> Result<(Vec<u8>, u32, u32)> {
    let raw = FlashRaw::open_path(path)
        .with_context(|| format!("opening {} with FlashRaw", path.display()))?;
    let mut decode = DecodeOptions::new(OutputFormat::Rgba8);
    decode.noise_reduction = NoiseReduction::Off;
    decode.highlights = Highlights::Reconstruct;
    let frame = raw
        .decode(decode)
        .with_context(|| format!("decoding {} with FlashRaw", path.display()))?;
    // FlashRaw returns the frame as stored; turn it upright as the engine's
    // own preview decode does, or a portrait RAW shows sideways.
    let orientation = frame.orientation.exif() as u16;
    let (width, height) = (frame.width(), frame.height());
    let rgba = frame
        .as_u8()
        .context("FlashRaw returned no 8-bit pixels")?
        .to_vec();
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        bail!(
            "FlashRaw returned {} values for {} RGBA pixels",
            rgba.len(),
            expected
        );
    }
    let (rgba, width, height) = shrink_rgba(rgba, width, height, max_long_side)?;
    Ok(orient_rgba(rgba, width, height, orientation))
}

/// `rgba` turned upright by its EXIF orientation (1 to 8), with its new size.
fn orient_rgba(rgba: Vec<u8>, width: u32, height: u32, orientation: u16) -> (Vec<u8>, u32, u32) {
    if orientation <= 1 || orientation > 8 {
        return (rgba, width, height);
    }
    let Some(image) = image::RgbaImage::from_raw(width, height, rgba) else {
        return (Vec::new(), 0, 0);
    };
    let image = image::DynamicImage::ImageRgba8(image);
    let turned = match orientation {
        2 => image.fliph(),
        3 => image.rotate180(),
        4 => image.flipv(),
        5 => image.rotate90().fliph(),
        6 => image.rotate90(),
        7 => image.rotate270().fliph(),
        _ => image.rotate270(),
    };
    let rgba = turned.to_rgba8();
    let (width, height) = rgba.dimensions();
    (rgba.into_raw(), width, height)
}

fn shrink_rgba(
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    max_long_side: u32,
) -> Result<(Vec<u8>, u32, u32)> {
    if max_long_side == 0 || width.max(height) <= max_long_side {
        return Ok((rgba, width, height));
    }
    let image = image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| anyhow::anyhow!("FlashRaw preview buffer is short"))?;
    let ratio = f64::from(max_long_side) / f64::from(width.max(height));
    let size = (
        ((f64::from(width) * ratio).round() as u32).max(1),
        ((f64::from(height) * ratio).round() as u32).max(1),
    );
    let shrunk = image::imageops::resize(
        &image,
        size.0,
        size.1,
        image::imageops::FilterType::Triangle,
    );
    Ok((shrunk.into_raw(), size.0, size.1))
}

#[cfg(test)]
mod tests {
    use super::half_size_read;

    #[test]
    fn half_size_read_requests_half_size_demosaic_when_scale_or_limit_is_half_or_less() {
        assert!(half_size_read(6000, 0.27, 0));
        assert!(half_size_read(6000, 0.5, 0));
        assert!(half_size_read(6000, 1.0, 1080));
        assert!(half_size_read(6000, 1.0, 3000));
        assert!(!half_size_read(6000, 1.0, 0));
        assert!(!half_size_read(6000, 0.9, 0));
        assert!(!half_size_read(6000, 1.0, 3001));
        assert!(!half_size_read(6000, f32::NAN, 0));
        assert!(!half_size_read(0, 1.0, 0));
    }
}
