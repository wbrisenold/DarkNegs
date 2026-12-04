//! FlashRaw: a portable Rust RAW developer, selectable as a second opinion.
//!
//! It is never part of `Auto`: the default stays Apple RAW then rawler, so
//! changing the engine's input is an explicit choice. FlashRaw develops with
//! its own validated demosaic (AHD on Bayer, edge-aware on X-Trans), keeps
//! clipped highlights reconstructed, and applies no noise reduction, so the
//! film model still sees sensor noise. Its lens handling is opcode-based
//! (shading), never geometric, so lens corrections are reported unsupported.
//!
//! FlashRaw has no reduced read: `decode_scale` and `max_long_side` are
//! ignored and the whole frame is developed, then downsampled by the loader.

use std::path::Path;

use anyhow::{Context, Result, bail};
use flashraw::{
    ColorSpace, DecodeOptions, FlashRaw, Highlights, NoiseReduction, OutputFormat,
    WhiteBalanceMode,
};
use spektrafilm_math::image::ImageBuf;

use super::{RawDecodeOptions, RawDecoder, RawImage};
use crate::RawWhiteBalanceMode;

pub struct FlashRawDecoder;

impl RawDecoder for FlashRawDecoder {
    fn name(&self) -> &'static str {
        "flashraw"
    }

    fn decode(&self, path: &Path, options: RawDecodeOptions) -> Result<RawImage> {
        options.white_balance.validate()?;
        let raw = FlashRaw::open_path(path)
            .with_context(|| format!("opening {} with FlashRaw", path.display()))?;
        let frame = raw
            .decode(DecodeOptions {
                output: OutputFormat::LinearRgbF32,
                // Non-As Shot modes ask FlashRaw for the D65 neutral its
                // colour matrix defines, then the same backend-independent
                // adaptation the Apple path uses runs below.
                white_balance: match options.white_balance.mode {
                    RawWhiteBalanceMode::AsShot => WhiteBalanceMode::AsShot,
                    _ => WhiteBalanceMode::Daylight,
                },
                color_space: ColorSpace::Srgb,
                // Auto resolves to AHD on Bayer and edge-aware on X-Trans.
                demosaic: flashraw::Demosaic::Auto,
                noise_reduction: NoiseReduction::Off,
                luma_noise_reduction: 0.0,
                chroma_noise_reduction: 0.0,
                highlights: Highlights::Reconstruct,
                crop: true,
                ..Default::default()
            })
            .with_context(|| format!("decoding {} with FlashRaw", path.display()))?;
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
        let image = ImageBuf::from_data(width, height, data);
        // Linear output keeps the sensor orientation; apply the file's own
        // EXIF orientation here, as every backend does.
        let pending = if options.apply_orientation {
            frame.orientation.exif() as u16
        } else {
            1
        };
        Ok(RawImage {
            image: image.oriented(pending),
            as_shot_white_balance: None,
            reduced_from: None,
            lens_correction_supported: false,
            decoder_version: None,
        })
    }
}

fn ensure_size(len: usize, count: usize) -> Result<()> {
    if len != count * 3 {
        bail!("FlashRaw returned {len} values for {count} RGB pixels");
    }
    Ok(())
}
