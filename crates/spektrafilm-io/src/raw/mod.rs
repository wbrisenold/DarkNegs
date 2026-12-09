//! Platform-independent RAW development contract. Backends return upright (or
//! explicitly unoriented), scene-linear sRGB, without an upper clamp or
//! photographic tone curve. Interactive previews may request a reduced RAW
//! decode; settled renders and exports use full resolution.
//!
//! FlashRaw develops every RAW on native builds. The browser has no FlashRaw
//! and keeps rawler (`crate::bounded`). The saved `io.raw_decoder` names are
//! still read so older edits open, but every one of them develops with
//! FlashRaw.

use std::{fmt, path::Path, str::FromStr};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use spektrafilm_math::image::ImageBuf;

use crate::{RawWhiteBalance, XTransDemosaic};

mod dng;
pub use dng::is_dng;
#[cfg(not(target_arch = "wasm32"))]
pub use dng::is_dng_file;

#[cfg(not(target_arch = "wasm32"))]
mod flashraw_decoder;
#[cfg(not(target_arch = "wasm32"))]
pub use flashraw_decoder::{
    FlashRawDecoder, PreviewJpeg, decode_bytes, preview_jpeg, preview_shape, thumbnail_rgba,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RawDecoderPreference {
    #[default]
    Auto,
    /// Legacy saved values, kept so older edits open. Every one of them is
    /// developed by FlashRaw; there is no second decoder to select.
    Apple,
    Apple9,
    Apple8,
    FlashRaw,
    Rawler,
    LibRaw,
    LibRawOnly,
}

impl FromStr for RawDecoderPreference {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "auto" => Ok(Self::Auto),
            "apple" => Ok(Self::Apple),
            "apple9" => Ok(Self::Apple9),
            "apple8" => Ok(Self::Apple8),
            "flashraw" => Ok(Self::FlashRaw),
            "rawler" => Ok(Self::Rawler),
            "libraw" => Ok(Self::LibRaw),
            "librawonly" => Ok(Self::LibRawOnly),
            _ => bail!("Unknown RAW decoder {value:?}; every RAW file is developed by FlashRaw"),
        }
    }
}

/// The lens corrections the camera maker recorded in the RAW (distortion and
/// vignetting), applied by the decoder where it supports the file. Off keeps
/// the lens's own projection; see docs/lens-corrections-plan.md.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LensCorrection {
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct RawDecodeOptions {
    pub white_balance: RawWhiteBalance,
    pub apply_orientation: bool,
    pub lens_correction: LensCorrection,
    /// Linear scale for a disposable interactive decode; 1 keeps full RAW resolution.
    pub decode_scale: f32,
    /// Optional upper bound for a reduced read, in pixels on the long side.
    pub max_long_side: u32,
    /// Fuji X-Trans demosaic effort: one pass for an interactive frame, three
    /// for a final render. Other sensors ignore it.
    pub xtrans: XTransDemosaic,
}

impl Default for RawDecodeOptions {
    fn default() -> Self {
        Self {
            white_balance: RawWhiteBalance::default(),
            apply_orientation: true,
            lens_correction: LensCorrection::default(),
            decode_scale: 1.0,
            max_long_side: 0,
            xtrans: XTransDemosaic::default(),
        }
    }
}

/// A decoder may decline an unsupported format or a file it cannot render.
/// I/O, allocation and unsafe image dimensions remain fatal errors.
#[derive(Debug)]
pub struct UnsupportedRaw(pub String);

impl fmt::Display for UnsupportedRaw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for UnsupportedRaw {}

/// Implement this trait for future platform/vendor decoders. Keep native
/// dependencies and sensor development inside the backend, not the film engine.
pub trait RawDecoder: Send + Sync {
    fn name(&self) -> &'static str;
    fn decode(&self, path: &Path, options: RawDecodeOptions) -> Result<RawImage>;
}

pub struct RawImage {
    pub image: ImageBuf,
    /// Camera-reported RAW WB gains in R/G1/B/G2 order, when available.
    pub as_shot_white_balance: Option<[Option<f32>; 4]>,
    /// The size of the whole read, upright as `image`, when this is a reduced
    /// one ([`RawDecodeOptions::max_long_side`]); None when it is the whole.
    pub reduced_from: Option<(u32, u32)>,
    /// The decoder can apply [`LensCorrection`] to this file, whether or not
    /// it was requested.
    pub lens_correction_supported: bool,
    /// Actual decoder identifier, including the DNG suffix where used.
    pub decoder_version: Option<String>,
}

pub struct DecodedRaw {
    pub image: ImageBuf,
    pub as_shot_white_balance: Option<[Option<f32>; 4]>,
    /// As [`RawImage::reduced_from`].
    pub reduced_from: Option<(u32, u32)>,
    pub decoder: &'static str,
    pub lens_correction_supported: bool,
    pub decoder_version: Option<String>,
}

impl DecodedRaw {
    fn new(raw: RawImage, decoder: &dyn RawDecoder) -> Self {
        Self {
            image: raw.image,
            as_shot_white_balance: raw.as_shot_white_balance,
            reduced_from: raw.reduced_from,
            decoder: decoder.name(),
            lens_correction_supported: raw.lens_correction_supported,
            decoder_version: raw.decoder_version,
        }
    }
}

/// Every native RAW file is developed by FlashRaw. `preference` is the saved
/// edit's name and no longer selects a backend.
pub fn decode_raw(
    path: &Path,
    options: RawDecodeOptions,
    _preference: RawDecoderPreference,
) -> Result<DecodedRaw> {
    options.white_balance.validate()?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let decoder = FlashRawDecoder;
        return decoder
            .decode(path, options)
            .map(|raw| DecodedRaw::new(raw, &decoder));
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        let _ = options;
        bail!("RAW decoding requires a native build")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_saved_decoder_name_reads_and_develops_with_flashraw() {
        for name in ["auto", "apple", "apple9", "apple8", "flashraw", "rawler", "libraw"] {
            assert!(name.parse::<RawDecoderPreference>().is_ok(), "{name}");
        }
        assert!("apple7".parse::<RawDecoderPreference>().is_err());
    }

    #[test]
    fn invalid_white_balance_is_rejected_before_any_file_is_opened() {
        let options = RawDecodeOptions {
            white_balance: crate::RawWhiteBalance {
                mode: crate::RawWhiteBalanceMode::Custom,
                temperature: f64::NAN,
                tint: 1.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let error = decode_raw(Path::new("absent.nef"), options, RawDecoderPreference::Auto)
            .err()
            .unwrap();
        assert!(error.to_string().contains("temperature"));
    }
}
