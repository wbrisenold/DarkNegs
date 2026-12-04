//! Scene preparation before film exposure, ported from Sawmill's Resolve 21.1
//! CameraRawAdjustFilter reconstruction. The recovered controls operate in
//! Rec.709 primaries / Rec.709 OETF; boundaries remain signed scene-linear RGB.
//! This is control-math parity, not decoder or complete Resolve-render parity.
//! The self-guided base needs the complete frame, never independently cropped tiles.
//! Arithmetic stays f32 in reference builds, matching Sawmill's recovered core.
//! From yosoyelchris's Negs fork (`prep-raw-scopes`, d2a144d); see docs/prep.md.
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use spektrafilm_math::{
    colorspace::{RgbColourspace, SRGB, icc_rgb_to_rgb, mat3_vec_f64},
    image::ImageBuf,
    precision::{from_f32, from_f64, to_f64},
};
mod guided;

/// Zero is an exact bypass. Exposure is scene placement in stops; Highlights
/// has Sawmill's extended negative travel and the other controls use -100..100.
///
/// Deserializing validates: params from the app, CLI, presets or the web
/// worker can't carry an out-of-range Prep into the render, where the film
/// exposure has no error path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, try_from = "UncheckedPrepParams")]
pub struct PrepParams {
    /// Absolute scene placement after camera metering/EV, before recovered
    /// controls. Unlike camera EV, this is excluded from print compensation.
    pub exposure_ev: f32,
    /// Scene-wide RAW-style tone change before the film, from -100 (darker)
    /// through 0 (off) to 100 (shadow lift).
    pub global_tone: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub contrast: f32,
    pub lift: f32,
    pub gain: f32,
    pub color_boost: f32,
    pub saturation: f32,
    pub midtone_detail: f32,
    /// Darktable-style shadow/highlight colour-board points as [hue degrees, strength percent].
    pub color_correction_shadows: [f32; 2],
    pub color_correction_highlights: [f32; 2],
    /// Global chroma offset wheel as [hue degrees, strength percent].
    pub color_correction_offset: [f32; 2],
    pub color_correction_saturation: f32,
}

/// [`PrepParams`] as read, before validation.
#[derive(Deserialize, Default)]
#[serde(default)]
struct UncheckedPrepParams {
    exposure_ev: f32,
    global_tone: f32,
    highlights: f32,
    shadows: f32,
    contrast: f32,
    lift: f32,
    gain: f32,
    color_boost: f32,
    saturation: f32,
    midtone_detail: f32,
    color_correction_shadows: [f32; 2],
    color_correction_highlights: [f32; 2],
    color_correction_offset: [f32; 2],
    color_correction_saturation: f32,
}

impl TryFrom<UncheckedPrepParams> for PrepParams {
    type Error = String;
    fn try_from(p: UncheckedPrepParams) -> Result<Self, String> {
        let params = PrepParams {
            exposure_ev: p.exposure_ev,
            global_tone: p.global_tone,
            highlights: p.highlights,
            shadows: p.shadows,
            contrast: p.contrast,
            lift: p.lift,
            gain: p.gain,
            color_boost: p.color_boost,
            saturation: p.saturation,
            midtone_detail: p.midtone_detail,
            color_correction_shadows: p.color_correction_shadows,
            color_correction_highlights: p.color_correction_highlights,
            color_correction_offset: p.color_correction_offset,
            color_correction_saturation: p.color_correction_saturation,
        };
        params.validate()?;
        Ok(params)
    }
}

impl PrepParams {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// Only the exposure differs from neutral: a uniform gain, which the GPU
    /// path folds into its front pass with the camera's exposure instead of
    /// preparing the frame on the CPU.
    pub fn is_exposure_only(&self) -> bool {
        self.exposure_ev != 0.0
            && (PrepParams {
                exposure_ev: 0.0,
                ..*self
            })
            .is_identity()
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.exposure_ev.is_finite() || !(-6.0..=6.0).contains(&self.exposure_ev) {
            return Err("Invalid Prep exposure_ev; expected a finite value from -6 to 6".into());
        }
        if !self.global_tone.is_finite() || !(-100.0..=100.0).contains(&self.global_tone) {
            return Err(
                "Invalid Prep global_tone; expected a finite value from -100 to 100".into(),
            );
        }
        for (name, value, min) in [
            ("highlights", self.highlights, -180.),
            ("shadows", self.shadows, -100.),
            ("contrast", self.contrast, -100.),
            ("lift", self.lift, -100.),
            ("gain", self.gain, -100.),
            ("color_boost", self.color_boost, -100.),
            ("saturation", self.saturation, -100.),
            ("midtone_detail", self.midtone_detail, -100.),
        ] {
            if !value.is_finite() || !(min..=100.).contains(&value) {
                return Err(format!(
                    "Invalid Prep {name}; expected a finite value from {min} to 100"
                ));
            }
        }
        for (name, point) in [
            ("color_correction_shadows", self.color_correction_shadows),
            (
                "color_correction_highlights",
                self.color_correction_highlights,
            ),
            ("color_correction_offset", self.color_correction_offset),
        ] {
            if !point[0].is_finite()
                || !(0.0..=360.0).contains(&point[0])
                || !point[1].is_finite()
                || !(0.0..=100.0).contains(&point[1])
            {
                return Err(format!(
                    "Invalid Prep {name}; expected hue 0–360 and strength 0–100"
                ));
            }
        }
        if !self.color_correction_saturation.is_finite()
            || !(-100.0..=100.0).contains(&self.color_correction_saturation)
        {
            return Err("Invalid Prep color_correction_saturation; expected a finite value from -100 to 100".into());
        }
        Ok(())
    }
}

/// Everything [`crate::stages::filming::prepare_input`] reads besides the
/// pixels, bit for bit, and the frame size.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedKey {
    size: (u32, u32),
    input_cctf_decoding: bool,
    input_color_space: String,
    autoexposure_ev: u64,
    exposure_compensation_ev: u32,
    prep: [u32; 17],
    relight: [u64; 2],
}

impl PreparedKey {
    pub fn new(
        image: &ImageBuf,
        params: &crate::params::RuntimeParams,
        autoexposure_ev: f64,
    ) -> Self {
        let p = &params.prep;
        Self {
            size: (image.width, image.height),
            input_cctf_decoding: params.io.input_cctf_decoding,
            input_color_space: params.io.input_color_space.clone(),
            autoexposure_ev: autoexposure_ev.to_bits(),
            exposure_compensation_ev: params.camera.exposure_compensation_ev.to_bits(),
            prep: [
                p.exposure_ev,
                p.global_tone,
                p.highlights,
                p.shadows,
                p.contrast,
                p.lift,
                p.gain,
                p.color_boost,
                p.saturation,
                p.midtone_detail,
                p.color_correction_shadows[0],
                p.color_correction_shadows[1],
                p.color_correction_highlights[0],
                p.color_correction_highlights[1],
                p.color_correction_offset[0],
                p.color_correction_offset[1],
                p.color_correction_saturation,
            ]
            .map(f32::to_bits),
            relight: [
                params.relight.digest(),
                params
                    .relight_map
                    .as_deref()
                    .map(negs_relight::Map::digest)
                    .unwrap_or(0),
            ],
        }
    }
}

/// A caller's slot for one working frame's Prep output, shared by the
/// pipelines that render that frame
/// ([`crate::pipeline::Pipeline::with_prepared_frame`]).
#[derive(Clone, Default)]
pub struct PreparedFrame(std::sync::Arc<std::sync::Mutex<Option<Prepared>>>);
/// The output, and the image key that names its pixels to the GPU.
type Prepared = (PreparedKey, std::sync::Arc<ImageBuf>, u64);

/// Image keys for prepared frames, from the top half of `u64` so they never
/// meet a caller's source keys (which count up from 0).
static UPLOAD_KEYS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 63);

impl PreparedFrame {
    /// The kept output and its image key, if it was made with `key`; any
    /// other is dropped first, so it never lives beside the frame that
    /// replaces it.
    pub(crate) fn take(&self, key: &PreparedKey) -> Option<(std::sync::Arc<ImageBuf>, u64)> {
        let mut slot = self.0.lock().unwrap();
        slot.take()
            .filter(|(kept, ..)| kept == key)
            .map(|(_, image, upload)| (image, upload))
    }
    /// Keep `image`, under the image key `take` gave for it or a new one.
    pub(crate) fn put(
        &self,
        key: PreparedKey,
        image: std::sync::Arc<ImageBuf>,
        upload: Option<u64>,
    ) -> u64 {
        let upload = upload
            .unwrap_or_else(|| UPLOAD_KEYS.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        *self.0.lock().unwrap() = Some((key, image, upload));
        upload
    }
    pub fn clear(&self) {
        *self.0.lock().unwrap() = None;
    }
}

#[derive(Clone, Copy, Default)]
struct Settings {
    global_tone: f32,
    highlights: f32,
    shadows: f32,
    boost: f32,
    saturation: f32,
    lift: f32,
    gain: f32,
    contrast: f32,
    detail: f32,
    color_correction_shadows: [f32; 2],
    color_correction_highlights: [f32; 2],
    color_correction_offset: [f32; 2],
    color_correction_saturation: f32,
}
impl From<&PrepParams> for Settings {
    fn from(p: &PrepParams) -> Self {
        Self {
            global_tone: p.global_tone,
            highlights: p.highlights,
            shadows: p.shadows,
            boost: p.color_boost,
            saturation: p.saturation,
            lift: p.lift,
            gain: p.gain,
            contrast: p.contrast,
            detail: p.midtone_detail,
            color_correction_shadows: p.color_correction_shadows,
            color_correction_highlights: p.color_correction_highlights,
            color_correction_offset: p.color_correction_offset,
            color_correction_saturation: p.color_correction_saturation,
        }
    }
}

// Exact recovered Rec.709 gamma enum 2. Negative input follows the linear branch.
fn encode709(x: f32) -> f32 {
    if x <= 0.018 {
        4.5 * x
    } else {
        1.099 * x.powf(0.45) - 0.099
    }
}
fn decode709(x: f32) -> f32 {
    if x <= 0.081 {
        x / 4.5
    } else {
        ((x + 0.099) / 1.099).powf(1. / 0.45)
    }
}
fn luma(p: [f32; 3]) -> f32 {
    p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722
}

// 0x1063cf3cc: Catmull-Rom replacement in two bounded intervals of the tone table.
fn smooth_interval(lut: &mut [f32; 1024], start: usize, step: usize, p: [f32; 4]) {
    let a = (-0.5f32).mul_add(p[0], 0.5 * p[2]);
    let b = (-0.5f32).mul_add(p[3], 2f32.mul_add(p[2], (-2.5f32).mul_add(p[1], p[0])));
    let c = 0.5f32.mul_add(
        p[3],
        (-1.5f32).mul_add(p[2], (-0.5f32).mul_add(p[0], 1.5 * p[1])),
    );
    for j in 1..step {
        let t = j as f32 / step as f32;
        lut[start + j] = (c * t * t).mul_add(t, (b * t).mul_add(t, a.mul_add(t, p[1])));
    }
}
// 0x1063cf8e0, called with count1024, h=1.5*Highlights/100,
// s=1.5*Shadows/200, extent2, final boolean false in the RAW unpacker.
fn tone_lut(highlights: f32, shadows: f32) -> [f32; 1024] {
    let he = (1.5 * (highlights / 100.)).exp2();
    let se = (-(shadows / 200.) * 1.5).exp2();
    let denominator = 0.5f32.powf(se);
    let mut lut = [0.; 1024];
    let mut x = 0f32;
    let dx = 1. / 1023.;
    for v in &mut lut {
        let h = (1. - x).powf(he);
        let s = if x > 0.5 {
            x
        } else {
            0.5 * (x.powf(se) / denominator)
        };
        *v = s.mul_add(1. - x, x * (1. - h));
        x += dx;
    }
    let points = [lut[416], lut[480], lut[544], lut[608]];
    smooth_interval(&mut lut, 480, 64, points);
    let points = [lut[895], lut[959], lut[1023], lut[1023] + 64. / 1024.];
    smooth_interval(&mut lut, 959, 64, points);
    lut
}
// Normalized Metal linear texture coordinates, clamp-to-edge. The shader samples
// the 1024-entry texture at X directly; it does not use X*(N-1) addressing.
fn sample_lut(lut: &[f32; 1024], x: f32) -> f32 {
    let coordinate = (x * 1024. - 0.5).clamp(0., 1023.);
    let i = coordinate.floor() as usize;
    let j = (i + 1).min(1023);
    (lut[j] - lut[i]).mul_add(coordinate - i as f32, lut[i])
}
fn tone_sample(lut: &[f32; 1024], x: f32) -> f32 {
    if x > 1. {
        let y = sample_lut(lut, 1.);
        y + (y - sample_lut(lut, 0.875)) / 0.125 * (x - 1.)
    } else if x < 0. {
        let y = sample_lut(lut, 0.);
        y + (sample_lut(lut, 0.125) - y) / 0.125 * x
    } else {
        sample_lut(lut, x)
    }
}
// 0x1063cfa80. Lift and Gain are not an additive exposure surrogate.
fn affine(lift: f32, gain: f32) -> (f32, f32) {
    let top = 1. / 10f32.powf(gain / 100.).max(f32::from_bits(0x3a83126f));
    let lift = (2. * (lift / 100.)).min(f32::from_bits(0x3f7fbe77));
    let bottom = (lift / (lift - 1.)).min(top + f32::from_bits(0xbba3d70a));
    let span = top - bottom;
    (1. / span, -bottom / span)
}
fn core(
    rgb: [f32; 3],
    base: f32,
    s: Settings,
    lut: &[f32; 1024],
    affine: (f32, f32),
    contrast: f32,
) -> [f32; 3] {
    let p = rgb.map(|x| x * 0.5);
    let mut y = luma(p);
    let mut a = p[0] * 0.5 - p[1] * 0.25 - p[2] * 0.25;
    let mut b = p[1] * 0.433_012_7 - p[2] * 0.433_012_7;
    // The global wheel is an input-side color correction: apply it after
    // camera white balance and exposure, before tone controls and the film
    // scan. This keeps its behavior consistent with a WB-stage adjustment.
    if s.color_correction_offset[1] != 0.0 {
        let angle = s.color_correction_offset[0].to_radians();
        // Quadratic response leaves small values precise near neutral while
        // preserving the full correction range at 100%.
        let normalized_strength = s.color_correction_offset[1] / 100.0;
        let offset = 0.18 * normalized_strength * normalized_strength;
        a += offset * angle.cos();
        b += offset * angle.sin();
    }
    let mut c = (a * a + b * b).sqrt();
    let mut hue = b.atan2(a) / (2. * std::f32::consts::PI);
    if hue < 0. {
        hue += 1.;
    }
    let base = base * 0.5;
    let detail = y - base;
    let mut mapped = tone_sample(lut, base);
    if s.global_tone > 0.0 {
        let boost = s.global_tone / 100.0 * 2.0;
        mapped = mapped * (1.0 + boost) / (mapped + boost);
    } else if s.global_tone < 0.0 {
        // The positive Resolve-style curve lifts shadows and anchors white.
        // Its negative counterpart lowers the whole tone level, including
        // highlights, so the control has usable travel in both directions.
        mapped *= 2.0f32.powf(s.global_tone / 50.0);
    }
    let ratio = if base.abs() > 0.00001 {
        (mapped / base).clamp(1., 4.)
    } else {
        1.
    };
    y = mapped + ratio * detail;
    c *= ratio;
    y += detail * (s.detail / 100.) * (y * (1. - y)).max(0.) * 4.;
    let boost = s.boost / 100.;
    let weight = if boost >= 0. { 0.7 * boost } else { boost };
    // c is a length, never -0, and finite (the guided base rejects frames with
    // a non-finite pixel), so with no boost the term adds ±0 and leaves c's
    // bits unchanged: skip its powf.
    if weight != 0. {
        c = (c + c.powf(0.4) * weight * 0.25).max(0.);
    }
    c = (c * (1. + s.saturation / 100.) * (1. + s.color_correction_saturation / 100.)).max(0.);
    let shadows_weight = 1. - smoothstep(0.05, 0.62, y);
    let highlights_weight = smoothstep(0.38, 0.95, y);
    let shadow_angle = s.color_correction_shadows[0].to_radians();
    let highlight_angle = s.color_correction_highlights[0].to_radians();
    let color_scale = 0.18 / 100.;
    let a = c * (hue * 2. * std::f32::consts::PI).cos()
        + color_scale
            * (s.color_correction_shadows[1] * shadows_weight * shadow_angle.cos()
                + s.color_correction_highlights[1] * highlights_weight * highlight_angle.cos());
    let b = c * (hue * 2. * std::f32::consts::PI).sin()
        + color_scale
            * (s.color_correction_shadows[1] * shadows_weight * shadow_angle.sin()
                + s.color_correction_highlights[1] * highlights_weight * highlight_angle.sin());
    let mut out = [y; 3];
    if c > 0. || a != 0. || b != 0. {
        out = [
            y + a * 4. / 3.,
            y - a * 2. / 3. + b * 1.154_700_5,
            y - a * 2. / 3. - b * 1.154_700_5,
        ];
        let correction = y - luma(out);
        for x in &mut out {
            *x += correction;
        }
    }
    out.map(|v| ((2. * v - 0.5) * contrast + 0.5) * affine.0 + affine.1)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Reads a Relight surface map: an 8-byte little-endian `width`, `height`
/// header, then RGBA8 with the unit normal in RGB and the relative depth in
/// alpha. The same bytes the apps write and the helper loads.
pub fn read_relight_map(bytes: &[u8]) -> Result<negs_relight::Map, String> {
    if bytes.len() < 8 {
        return Err("Relight map is truncated".into());
    }
    let width = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    let height = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    negs_relight::Map::decode_rgba8(&bytes[8..], width, height)
        .ok_or_else(|| "Relight map has the wrong size".to_owned())
}

/// Multiplies the linear scene by the Relight gain.
///
/// Runs before Prep and the film model, in linear light, on the frame the
/// caller is about to prepare: exposure, tone, colour and print adjustments
/// then react to the added light as they react to the scene's own.
///
/// The surface map is a per-render artefact, not part of an edit: a command
/// that develops without one (a film-strip or stock `thumbnail`) renders
/// unlit instead of failing. A command that does shade — `render`, `process`
/// — checks for the map itself and reports the missing map to its caller.
pub fn apply_relight(
    image: &mut ImageBuf,
    params: &crate::params::RuntimeParams,
) -> Result<(), String> {
    let relight = &params.relight;
    if relight.is_identity() {
        return Ok(());
    }
    let Some(map) = params.relight_map.as_deref() else {
        return Ok(());
    };
    relight.validate()?;
    let (w, h) = (image.width as usize, image.height as usize);
    if w == 0 || h == 0 || image.data.len() != w * h * 3 {
        return Err("Invalid Relight image dimensions".into());
    }
    let gain = negs_relight::Gain::compute(relight, map, negs_relight::WORK_LONG_SIDE);
    let (inv_w, inv_h) = (1.0 / w as f32, 1.0 / h as f32);
    image
        .data
        .par_chunks_exact_mut(3)
        .enumerate()
        .try_for_each(|(index, px)| {
            let x = (index % w) as f32 + 0.5;
            let y = (index / w) as f32 + 0.5;
            let g = gain.at(x * inv_w, y * inv_h);
            for channel in 0..3 {
                // The gain is computed in f32; the pixel may be f64.
                px[channel] *= from_f32(g[channel]);
            }
            if px.iter().all(|v| v.is_finite()) {
                Ok(())
            } else {
                Err("Relight produced a non-finite pixel".to_owned())
            }
        })
}

/// Apply Prep to linear pixels in `input_color_space`, returning to that same
/// space. The bridge uses Bradford adaptation (e.g. D50 ProPhoto to D65 Rec.709)
/// and exact matrix inverses. No gamut clamp or display transform is applied.
/// Call after decoding the input transfer and exposure, before the film model.
/// Neutral settings do not allocate, convert, quantize, or change a single bit.
pub fn apply_linear(
    image: &mut ImageBuf,
    params: &PrepParams,
    input_color_space: &str,
) -> Result<(), String> {
    params.validate()?;
    if params.is_identity() {
        return Ok(());
    }
    let (w, h) = (image.width as usize, image.height as usize);
    if w == 0 || h == 0 || w.checked_mul(h).and_then(|n| n.checked_mul(3)) != Some(image.data.len())
    {
        return Err("Invalid Prep image dimensions".into());
    }
    if params.exposure_ev != 0.0 {
        let gain = from_f64((params.exposure_ev as f64).exp2());
        image.data.par_iter_mut().try_for_each(|v| {
            *v *= gain;
            if v.is_finite() {
                Ok(())
            } else {
                Err("Prep exposure produced a non-finite result".to_owned())
            }
        })?;
    }
    // Placement alone must not round-trip through the recovered f32 control
    // space: a uniform gain is exact in any linear RGB primaries.
    if (PrepParams {
        exposure_ev: 0.0,
        ..*params
    })
    .is_identity()
    {
        return Ok(());
    }
    let space = RgbColourspace::input(input_color_space);
    let to709 = icc_rgb_to_rgb(space, &SRGB);
    let from709 = icc_rgb_to_rgb(&SRGB, space);
    let same_space = space.name == SRGB.name;
    let encoded: Vec<[f32; 3]> = image
        .par_pixels()
        .map(|p| {
            let rgb = [to_f64(p[0]), to_f64(p[1]), to_f64(p[2])];
            let rgb = if same_space {
                rgb
            } else {
                mat3_vec_f64(&to709, rgb)
            };
            rgb.map(|v| encode709(v as f32))
        })
        .collect();
    let luminance: Vec<f32> = encoded.par_iter().copied().map(luma).collect();
    let base = guided::base_luma(&luminance, w, h, None)?;
    let s = Settings::from(params);
    let lut = tone_lut(s.highlights, s.shadows);
    let affine = affine(s.lift, s.gain);
    let contrast = 1.5f32.powf(s.contrast / 100.);
    let finite = image
        .data
        .par_chunks_mut(3 * w)
        .zip(encoded.par_chunks(w))
        .zip(base.par_chunks(w))
        .map(|((row, encoded), base)| {
            let mut finite = true;
            for ((p, &encoded), &base) in
                row.as_chunks_mut::<3>().0.iter_mut().zip(encoded).zip(base)
            {
                let rgb = core(encoded, base, s, &lut, affine, contrast).map(decode709);
                let result = if same_space {
                    rgb.map(from_f32)
                } else {
                    mat3_vec_f64(&from709, rgb.map(|v| v as f64)).map(from_f64)
                };
                finite &= result.iter().all(|v| v.is_finite());
                p.copy_from_slice(&result);
            }
            finite
        })
        .reduce(|| true, |a, b| a && b);
    if !finite {
        return Err("Prep adjustments produced a non-finite result".into());
    }
    Ok(())
}

/// Whole-frame Prep state for seamless tiled rendering: holds the precomputed
/// whole-frame guided-filter coefficients `(mean_a, mean_b)` on the `(w/4)×(h/4)`
/// grid so each tile produces bit-identical output to `prepare_input_from`.
pub struct TiledPrep {
    params: PrepParams,
    input_color_space: String,
    input_cctf_decoding: bool,
    autoexposure_ev: f64,
    exposure_compensation_ev: f32,
    base: guided::GuidedBase,
    s: Settings,
    lut: [f32; 1024],
    affine: (f32, f32),
    contrast: f32,
    to709: [[f64; 3]; 3],
    from709: [[f64; 3]; 3],
    same_space: bool,
    relight_gain: Option<negs_relight::Gain>,
    full: (u32, u32),
}

impl TiledPrep {
    /// Build whole-frame Prep state for a `(full_w, full_h)` image without
    /// materializing the full f32 RGB frame. `fill_band(y0, height)` returns
    /// an upright `full_w × height` RGB `ImageBuf` for rows `y0..y0+height`.
    pub fn build<E: std::fmt::Display>(
        full_w: u32,
        full_h: u32,
        runtime: &crate::params::RuntimeParams,
        autoexposure_ev: f64,
        mut fill_band: impl FnMut(u32, u32) -> Result<ImageBuf, E>,
    ) -> Result<Self, String> {
        let params = runtime.prep;
        params.validate()?;
        let (w, h) = (full_w as usize, full_h as usize);
        let (lw, lh, xs, ys) = guided::GuidedBase::grid(w, h);
        let space = RgbColourspace::input(&runtime.io.input_color_space);
        let to709 = icc_rgb_to_rgb(space, &SRGB);
        let from709 = icc_rgb_to_rgb(&SRGB, space);
        let same_space = space.name == SRGB.name;
        let cctf = space.cctf;
        let decode = runtime.io.input_cctf_decoding && cctf != spektrafilm_math::colorspace::Cctf::Linear;
        let ae_scale = (autoexposure_ev != 0.0).then(|| from_f64(autoexposure_ev.exp2()));
        let exp_comp = from_f32((runtime.camera.exposure_compensation_ev as f64).exp2() as f32);
        let prep_gain = (params.exposure_ev != 0.0).then(|| from_f64((params.exposure_ev as f64).exp2()));
        let relight_gain = if runtime.relight.is_identity() {
            None
        } else {
            let map = runtime
                .relight_map
                .as_deref()
                .ok_or_else(|| "Relight needs a surface map".to_owned())?;
            runtime.relight.validate()?;
            Some(negs_relight::Gain::compute(
                &runtime.relight,
                map,
                negs_relight::WORK_LONG_SIDE,
            ))
        };

        let linear_of = |p: &[spektrafilm_math::precision::Scalar]| -> Result<[f64; 3], String> {
            let mut rgb = [0.0f64; 3];
            for c in 0..3 {
                let mut v = if decode { from_f64(cctf.decode(to_f64(p[c]))) } else { p[c] };
                if let Some(s) = ae_scale {
                    v *= s;
                }
                v *= exp_comp;
                if let Some(g) = prep_gain {
                    v *= g;
                }
                if !v.is_finite() {
                    return Err("Prep exposure produced a non-finite result".to_owned());
                }
                rgb[c] = to_f64(v);
            }
            Ok(rgb)
        };
        let luma_of = |p: &[spektrafilm_math::precision::Scalar], x: usize, y: usize| -> Result<f32, String> {
            let rgb = linear_of(p)?;
            let rgb = match &relight_gain {
                None => rgb,
                Some(gain) => {
                    let g = gain.at((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                    [rgb[0] * g[0] as f64, rgb[1] * g[1] as f64, rgb[2] * g[2] as f64]
                }
            };
            let rgb = if same_space { rgb } else { mat3_vec_f64(&to709, rgb) };
            Ok(luma(rgb.map(|v| encode709(v as f32))))
        };

        // Process in horizontal strips of `lh` rows so only a small band of
        // source rows is live at once (matching `guided::resize` bit for bit).
        const STRIP_SMALL_ROWS: usize = 32;
        let mut small = vec![0.0_f32; lw * lh];
        let mut sy0 = 0;
        while sy0 < lh {
            let sy1 = (sy0 + STRIP_SMALL_ROWS).min(lh);
            let src_y0 = ys[sy0].lo;
            let src_y1 = ys[sy1 - 1].hi + 1;
            let band = fill_band(src_y0 as u32, (src_y1 - src_y0) as u32)
                .map_err(|e| e.to_string())?;
            let bw = band.width as usize;
            let band_luma: Vec<f32> = band
                .data
                .par_chunks_exact(3)
                .enumerate()
                .map(|(index, p)| luma_of(p, index % bw, src_y0 + index / bw))
                .collect::<Result<_, _>>()?;
            drop(band);
            small[sy0 * lw..sy1 * lw]
                .par_chunks_mut(lw)
                .zip(&ys[sy0..sy1])
                .for_each(|(out_row, &y_axis)| {
                    let y_rel = guided::Axis {
                        lo: y_axis.lo - src_y0,
                        hi: y_axis.hi - src_y0,
                        t: y_axis.t,
                    };
                    for (out, &x_axis) in out_row.iter_mut().zip(&xs) {
                        *out = guided::bilinear(&band_luma, bw, x_axis, y_rel);
                    }
                });
            sy0 = sy1;
        }

        let base = guided::GuidedBase::from_small(&small, w, h)?;
        let s = Settings::from(&params);
        let lut = tone_lut(s.highlights, s.shadows);
        let affine = affine(s.lift, s.gain);
        let contrast = 1.5f32.powf(s.contrast / 100.);
        Ok(Self {
            params,
            input_color_space: runtime.io.input_color_space.clone(),
            input_cctf_decoding: runtime.io.input_cctf_decoding,
            autoexposure_ev,
            exposure_compensation_ev: runtime.camera.exposure_compensation_ev,
            base,
            s,
            lut,
            affine,
            contrast,
            to709,
            from709,
            same_space,
            relight_gain,
            full: (full_w, full_h),
        })
    }

    /// The Relight gain of one linear pixel, in the full frame's coordinates.
    fn lit(&self, rgb: [f64; 3], x: usize, y: usize) -> [f64; 3] {
        match &self.relight_gain {
            None => rgb,
            Some(gain) => {
                let u = (x as f32 + 0.5) / self.full.0 as f32;
                let v = (y as f32 + 0.5) / self.full.1 as f32;
                let g = gain.at(u, v);
                [
                    rgb[0] * g[0] as f64,
                    rgb[1] * g[1] as f64,
                    rgb[2] * g[2] as f64,
                ]
            }
        }
    }

    /// Apply input CCTF decoding, camera/auto exposure, and Prep in place on
    /// a tile whose top-left pixel is at `(origin_x, origin_y)` in the full
    /// photograph. Matches `stages::filming::prepare_input_from` bit for bit.
    pub fn apply_tile(&self, tile: &mut ImageBuf, origin_x: u32, origin_y: u32) -> Result<(), String> {
        let tw = tile.width as usize;
        let space = RgbColourspace::input(&self.input_color_space);
        let cctf = space.cctf;
        let decode = self.input_cctf_decoding && cctf != spektrafilm_math::colorspace::Cctf::Linear;
        let ae_scale = (self.autoexposure_ev != 0.0).then(|| from_f64(self.autoexposure_ev.exp2()));
        let exp_comp = from_f32((self.exposure_compensation_ev as f64).exp2() as f32);
        let prep_gain = (self.params.exposure_ev != 0.0).then(|| from_f64((self.params.exposure_ev as f64).exp2()));
        let ox = origin_x as usize;
        let oy = origin_y as usize;
        let finite = tile
            .data
            .par_chunks_exact_mut(tw * 3)
            .enumerate()
            .try_fold(
                || true,
                |mut finite, (ly, row)| {
                    let gy = oy + ly;
                    for (lx, p) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                        let mut rgb = [0.0f64; 3];
                        for c in 0..3 {
                            let mut v = if decode { from_f64(cctf.decode(to_f64(p[c]))) } else { p[c] };
                            if let Some(s) = ae_scale {
                                v *= s;
                            }
                            v *= exp_comp;
                            if let Some(g) = prep_gain {
                                v *= g;
                            }
                            if !v.is_finite() {
                                return Err("Prep exposure produced a non-finite result".to_owned());
                            }
                            rgb[c] = to_f64(v);
                        }
                        let rgb = self.lit(rgb, ox + lx, gy);
                        let enc = (if self.same_space { rgb } else { mat3_vec_f64(&self.to709, rgb) })
                            .map(|v| encode709(v as f32));
                        let base = self.base.eval(ox + lx, gy, luma(enc));
                        let out = core(enc, base, self.s, &self.lut, self.affine, self.contrast).map(decode709);
                        let result = if self.same_space {
                            out.map(from_f32)
                        } else {
                            mat3_vec_f64(&self.from709, out.map(|v| v as f64)).map(from_f64)
                        };
                        finite &= result.iter().all(|v| v.is_finite());
                        p.copy_from_slice(&result);
                    }
                    Ok::<bool, String>(finite)
                },
            )
            .try_reduce(|| true, |a, b| Ok(a && b))?;
        if !finite {
            return Err("Prep adjustments produced a non-finite result".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Generated from the unchanged shipped shader core, compiled as an independent
    // C++ oracle. See rawcontrols-trace-oracle.py and its provenance receipt.
    #[test]
    fn deserializing_rejects_invalid_values() {
        let ok: PrepParams = serde_json::from_str(r#"{"highlights": -180}"#).unwrap();
        assert_eq!(ok.highlights, -180.0);
        assert!(serde_json::from_str::<PrepParams>(r#"{"gain": 101}"#).is_err());
        assert!(serde_json::from_str::<PrepParams>(r#"{"exposure_ev": 6.5}"#).is_err());
        assert!(
            serde_json::from_str::<crate::params::RuntimeParams>(r#"{"prep": {"lift": -101}}"#)
                .is_err()
        );
    }

    #[test]
    fn controls_match_shipped_source_goldens() {
        let cases: [([f32; 8], [f32; 3]); 16] = [
            (
                [-70_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.074_550_03_f32, 0.49454987_f32, 1.254_549_9_f32],
            ),
            (
                [70_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.141_301_69_f32, 0.635_856_3_f32, 1.530_764_8_f32],
            ),
            (
                [0_f32, -70_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.014_912_099_f32, 0.434_911_88_f32, 1.194_911_8_f32],
            ),
            (
                [0_f32, 70_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.147_525_9_f32, 0.663_865_3_f32, 1.598_194_1_f32],
            ),
            (
                [0_f32, 0_f32, -70_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.271_212_07_f32, 0.525_894_34_f32, 0.986_748_16_f32],
            ),
            (
                [0_f32, 0_f32, 70_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.013_204_128_f32, 0.548_926_23_f32, 1.518_328_5_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, -70_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [0.389_348_54_f32, 0.515_348_5_f32, 0.743_348_5_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 70_f32, 0_f32, 0_f32, 0_f32, 0_f32],
                [-0.150_463_28_f32, 0.563_536_47_f32, 1.855_536_5_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, -70_f32, 0_f32, 0_f32, 0_f32],
                [-1.1133374_f32, -0.105_337_86_f32, 1.718_661_8_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 70_f32, 0_f32, 0_f32, 0_f32],
                [0.999_119_46_f32, 0.999_539_43_f32, 1.000_299_5_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 0_f32, -70_f32, 0_f32, 0_f32],
                [0.023_831_952_f32, 0.107_632_94_f32, 0.259_272_84_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 70_f32, 0_f32, 0_f32],
                [0.598_631_56_f32, 2.703_617_f32, 6.512_639_5_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, -70_f32, 0_f32],
                [0.213_479_19_f32, 0.529_696_2_f32, 1.101_898_6_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 70_f32, 0_f32],
                [-0.005_456_626_4_f32, 0.552_387_65_f32, 1.561_820_4_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, -70_f32],
                [0.079_498_77_f32, 0.499_498_58_f32, 1.259_498_5_f32],
            ),
            (
                [0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 0_f32, 70_f32],
                [0.159_386_6_f32, 0.579_386_4_f32, 1.339_386_3_f32],
            ),
        ];
        for (p, expected) in cases {
            let s = Settings {
                global_tone: 0.0,
                highlights: p[0],
                shadows: p[1],
                boost: p[2],
                saturation: p[3],
                lift: p[4],
                gain: p[5],
                contrast: p[6],
                detail: p[7],
                color_correction_shadows: [0.0; 2],
                color_correction_highlights: [0.0; 2],
                color_correction_offset: [0.0; 2],
                color_correction_saturation: 0.0,
            };
            let lut = tone_lut(s.highlights, s.shadows);
            let actual = core(
                [0.12, 0.54, 1.3],
                0.43,
                s,
                &lut,
                affine(s.lift, s.gain),
                1.5f32.powf(s.contrast / 100.),
            );
            for i in 0..3 {
                assert!(
                    (actual[i] - expected[i]).abs() <= 3e-6 * expected[i].abs().max(1.0),
                    "settings {p:?}, channel {i}: {} != {}",
                    actual[i],
                    expected[i]
                );
            }
        }
    }

    #[test]
    fn tiled_prep_is_bit_identical_to_whole_frame_prepare() {
        let (w, h) = (380u32, 260u32);
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                let r = ((x as f32 / w as f32) * 0.9 + 0.05) * (1.0 + 0.2 * (y as f32 / h as f32));
                let g = ((y as f32 / h as f32) * 0.8 + 0.1) * (1.0 + 0.1 * ((x ^ y) % 7) as f32 / 7.0);
                let b = ((x + y) as f32 / (w + h) as f32) * 0.7 + 0.05;
                data.extend_from_slice(&[from_f32(r), from_f32(g), from_f32(b)]);
            }
        }
        let source = ImageBuf::from_data(w, h, data);
        let mut runtime = crate::params::RuntimeParams::default();
        runtime.io.input_cctf_decoding = false;
        runtime.camera.exposure_compensation_ev = 0.35;
        runtime.prep = PrepParams {
            exposure_ev: 0.45,
            highlights: -65.0,
            shadows: 40.0,
            contrast: 25.0,
            lift: -10.0,
            gain: 15.0,
            color_boost: 30.0,
            saturation: -12.0,
            midtone_detail: 45.0,
            ..PrepParams::default()
        };
        let ae_ev = -0.25;
        let expected = crate::stages::filming::prepare_input_from(&source, &runtime, ae_ev).unwrap();
        let tiled = TiledPrep::build(w, h, &runtime, ae_ev, |y0, bh| -> Result<ImageBuf, String> {
            let start = y0 as usize * w as usize * 3;
            let end = (y0 + bh) as usize * w as usize * 3;
            Ok(ImageBuf::from_data(w, bh, source.data[start..end].to_vec()))
        })
        .unwrap();

        let (tw, th) = (130u32, 110u32);
        for ty in (0..h).step_by(97) {
            for tx in (0..w).step_by(113) {
                let mut tile_data = vec![from_f32(0.0); (tw * th * 3) as usize];
                for ly in 0..th {
                    let gy = (ty + ly).min(h - 1);
                    for lx in 0..tw {
                        let gx = (tx + lx).min(w - 1);
                        let p = source.get(gx, gy);
                        let i = (ly * tw + lx) as usize * 3;
                        tile_data[i..i + 3].copy_from_slice(&p);
                    }
                }
                let mut tile = ImageBuf::from_data(tw, th, tile_data);
                tiled.apply_tile(&mut tile, tx, ty).unwrap();
                for ly in 0..th {
                    let gy = (ty + ly).min(h - 1);
                    for lx in 0..tw {
                        let gx = (tx + lx).min(w - 1);
                        let got = tile.get(lx, ly);
                        let want = expected.get(gx, gy);
                        for c in 0..3 {
                            assert!(
                                (got[c] - want[c]).abs() <= 3e-6 * want[c].abs().max(1.0),
                                "tile ({tx},{ty}) at ({lx},{ly}) ch {c}: {} != {}",
                                got[c],
                                want[c]
                            );
                        }
                    }
                }
            }
        }
    }
}
