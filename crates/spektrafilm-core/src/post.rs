//! Post adjustments: finishing edits on the scanned photograph, as an editor
//! would make them to a lab scan. They run on the scan clipped to [0, 1]
//! (`pipeline::clip_to_display`), as an integer file holds it, so they shape
//! the tones the film produced but cannot recover a clipped highlight; that
//! belongs to camera and print exposure.
//!
//! Pixels are decoded with the output space's own transfer function and
//! luminance is that space's Y, so the same settings make the same change in
//! every output space. Tones are shaped on that luminance in sRGB-encoded
//! (perceptual) space, and each pixel keeps its colour ratios, so contrast
//! doesn't shift the film's hues.
//!
//! The arithmetic is f32 even in the f64 build: the tables already limit
//! accuracy to about 2e-7, far below a 16-bit output step, and the f64
//! build's purpose, parity with the Python reference, doesn't cover Post.
use crate::color_shaping::{
    self, ColorContext, ElasticColorParams, HueShaperParams, SplitToneParams,
};
use base64::Engine as _;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use spektrafilm_math::colorspace::{self, RgbColourspace};
use spektrafilm_math::image::ImageBuf;
use spektrafilm_math::precision::{from_f32, to_f32};

/// Each control runs from -100 to 100; 0 leaves the photograph unchanged.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PostParams {
    /// Lifts or darkens the midtones, keeping black and white.
    #[serde(default)]
    pub brightness: f32,
    /// An S-curve about middle grey.
    #[serde(default)]
    pub contrast: f32,
    /// Moves the white point: up clips the brightest tones to white, down dims white.
    #[serde(default)]
    pub whites: f32,
    /// Moves the black point: down crushes the darkest tones, up lifts black.
    #[serde(default)]
    pub blacks: f32,
    /// Scales colourfulness at constant luminance; -100 is monochrome.
    #[serde(default)]
    pub saturation: f32,
    /// BHS Pro D6 exposure and balance correction.
    #[serde(default)]
    pub bhs_d6: BhsD6Params,
    /// Mono Shaper style skin hue and luminance shaping controls.
    #[serde(default)]
    pub skin_shaper: SkinShaperParams,
    /// PNG-encoded grayscale subject mask (base64), from the editor's Vision
    /// subject selection. When it is set, the skin shaper's hue and luminance
    /// selection is multiplied by the subject's coverage, so skin-like
    /// colours outside the subject are left alone.
    #[serde(default)]
    pub skin_subject_mask_png_base64: String,
    /// ME deSatch cone-space density controls from `SpektraFilm` Studio.
    #[serde(default)]
    pub color_density: ColorDensityParams,
    /// Elastic Colour: colours near a target are pulled toward it.
    #[serde(default)]
    pub elastic_color: ElasticColorParams,
    /// Hue Shaper (Derin): six hue anchors with shift, saturation and density.
    #[serde(default)]
    pub hue_shaper: HueShaperParams,
    /// Split Tone (Viraj): per-channel shadow, midtone and highlight offsets.
    #[serde(default)]
    pub split_tone: SplitToneParams,
    /// PNG-encoded grayscale background mask, base64 encoded for sidecar portability.
    #[serde(default)]
    pub background_mask_png_base64: String,
    /// What Vision selected when it generated the saved mask.
    #[serde(default = "default_background_mask_selection")]
    pub background_mask_selection: String,
    /// Independent AI selections, each with its own adjustments.
    #[serde(default)]
    pub background_masks: Vec<BackgroundMaskLayer>,
    #[serde(default)]
    pub background_exposure_ev: f32,
    #[serde(default)]
    pub background_temperature: f32,
    #[serde(default)]
    pub background_tint: f32,
    #[serde(default)]
    pub background_saturation: f32,
    #[serde(default)]
    pub film_compression: FilmCompressionParams,
    #[serde(default)]
    pub film_expand: FilmExpandParams,
}

/// BHS Pro D6 controls. Zero values leave image unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BhsD6Params {
    #[serde(default = "default_bhs_working_space")]
    pub working_space: String,
    #[serde(default)]
    pub exposure: f32,
    #[serde(default)]
    pub temperature: f32,
    #[serde(default)]
    pub tint: f32,
    #[serde(default)]
    pub red_printer_light: f32,
    #[serde(default)]
    pub green_printer_light: f32,
    #[serde(default)]
    pub blue_printer_light: f32,
    #[serde(default)]
    pub flare: f32,
    #[serde(default = "default_true")]
    pub keep_brightness: bool,
}

impl Default for BhsD6Params {
    fn default() -> Self {
        Self {
            working_space: default_bhs_working_space(),
            exposure: 0.0,
            temperature: 0.0,
            tint: 0.0,
            red_printer_light: 0.0,
            green_printer_light: 0.0,
            blue_printer_light: 0.0,
            flare: 0.0,
            keep_brightness: true,
        }
    }
}

impl BhsD6Params {
    pub(crate) fn is_identity(&self) -> bool {
        self.exposure == 0.0
            && self.temperature == 0.0
            && self.tint == 0.0
            && self.red_printer_light == 0.0
            && self.green_printer_light == 0.0
            && self.blue_printer_light == 0.0
            && self.flare == 0.0
    }
}

fn default_bhs_working_space() -> String {
    "rec709".into()
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug)]
enum BhsD6Space {
    Rec709,
    DaVinci,
    AcesCct,
}

impl BhsD6Space {
    fn from_key(key: &str) -> Self {
        match key {
            "davinci_wide_gamut" => Self::DaVinci,
            "acescct" => Self::AcesCct,
            _ => Self::Rec709,
        }
    }

    fn colourspace(self) -> &'static RgbColourspace {
        match self {
            Self::Rec709 => &spektrafilm_math::colorspace::SRGB,
            Self::DaVinci => {
                RgbColourspace::find("DaVinci Wide Gamut").expect("DaVinci Wide Gamut exists")
            }
            Self::AcesCct => RgbColourspace::find("ACEScg").expect("ACEScg exists"),
        }
    }
}

struct BhsD6 {
    params: BhsD6Params,
    space: BhsD6Space,
    to_working: [[f64; 3]; 3],
    from_working: [[f64; 3]; 3],
    output_space: &'static RgbColourspace,
    encoded: bool,
}

impl BhsD6 {
    fn new(params: &BhsD6Params, encoded: bool, output_color_space: &str) -> Self {
        let space = BhsD6Space::from_key(&params.working_space);
        let working = space.colourspace();
        let output_space = RgbColourspace::output(output_color_space);
        Self {
            params: params.clone(),
            space,
            to_working: colorspace::icc_rgb_to_rgb(output_space, working),
            from_working: colorspace::icc_rgb_to_rgb(working, output_space),
            output_space,
            encoded,
        }
    }

    fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        if self.params.is_identity() {
            return rgb;
        }
        let linear = rgb.map(|v| {
            if self.encoded {
                Transfer(self.output_space).decode(f64::from(v)) as f32
            } else {
                v
            }
        });
        let working_linear =
            colorspace::mat3_vec_f64(&self.to_working, linear.map(f64::from)).map(|v| v as f32);
        let working = working_linear.map(|v| bhs_encode_working(v, self.space));
        let result = bhs_d6_transform(working, &self.params, self.space);
        let result_linear = result.map(|v| bhs_decode_working(v, self.space));
        let output_linear =
            colorspace::mat3_vec_f64(&self.from_working, result_linear.map(f64::from));
        output_linear.map(|v| {
            if self.encoded {
                Transfer(self.output_space).encode(v) as f32
            } else {
                v as f32
            }
        })
    }
}

fn bhs_g24_decode(v: f32) -> f32 {
    if v < 0.0 {
        -(-v).powf(2.4)
    } else {
        v.powf(2.4)
    }
}

fn bhs_g24_encode(v: f32) -> f32 {
    if v < 0.0 {
        -(-v).powf(1.0 / 2.4)
    } else {
        v.powf(1.0 / 2.4)
    }
}

fn bhs_di_encode(v: f32) -> f32 {
    if v > 0.002_624_09 {
        ((v + 0.0075).log2() + 7.0) * 0.073_292_48
    } else {
        v * (10.444_268_55_f64 as f32)
    }
}

fn bhs_di_decode(v: f32) -> f32 {
    if v > 0.027_406_68 {
        (v / 0.073_292_48 - 7.0).exp2() - 0.0075
    } else {
        v / (10.444_268_55_f64 as f32)
    }
}

fn bhs_cct_encode(v: f32) -> f32 {
    if v > 0.007_812_5 {
        (v.log2() + 9.72) / 17.52
    } else {
        10.540_238 * v + 0.072_905_53
    }
}

fn bhs_cct_decode(v: f32) -> f32 {
    if v > 0.155_251_15 {
        (v * 17.52 - 9.72).exp2()
    } else {
        (v - 0.072_905_53) / 10.540_238
    }
}

fn bhs_roll(v: f32) -> f32 {
    if v <= 0.0 {
        v * 0.75
    } else if v >= 28.0 {
        1.0 + (v - 28.0) / 588.0
    } else {
        1.05 * v / (v + 1.4)
    }
}

fn bhs_unroll(v: f32) -> f32 {
    if v <= 0.0 {
        v * 1.333_333_4
    } else if v >= 1.0 {
        28.0 + (v - 1.0) * 588.0
    } else {
        1.4 * v / (1.05 - v)
    }
}

fn bhs_encode_working(v: f32, space: BhsD6Space) -> f32 {
    match space {
        BhsD6Space::Rec709 => bhs_g24_encode(v),
        BhsD6Space::DaVinci => bhs_di_encode(v),
        BhsD6Space::AcesCct => bhs_cct_encode(v),
    }
}

fn bhs_decode_working(v: f32, space: BhsD6Space) -> f32 {
    match space {
        BhsD6Space::Rec709 => bhs_g24_decode(v),
        BhsD6Space::DaVinci => bhs_di_decode(v),
        BhsD6Space::AcesCct => bhs_cct_decode(v),
    }
}

fn bhs_d6_transform(rgb: [f32; 3], params: &BhsD6Params, space: BhsD6Space) -> [f32; 3] {
    let original = match space {
        BhsD6Space::Rec709 => rgb.map(|v| bhs_di_encode(bhs_unroll(bhs_decode_working(v, space)))),
        BhsD6Space::DaVinci => {
            let [r, g, b] = rgb.map(bhs_di_decode);
            [
                1.898_614_9 * r - 0.792_176_2 * g - 0.106_438_72 * b,
                -0.168_948_79 * r + 1.488_975_8 * g - 0.320_026_97 * b,
                -0.121_539_16 * r - 0.315_675_85 * g + 1.437_215 * b,
            ]
            .map(bhs_di_encode)
        }
        BhsD6Space::AcesCct => {
            let [r, g, b] = rgb.map(bhs_cct_decode);
            [
                1.705_051 * r - 0.621_792_14 * g - 0.083_258_87 * b,
                -0.130_256_43 * r + 1.140_804_8 * g - 0.010_548_32 * b,
                -0.024_003_36 * r - 0.128_968_98 * g + 1.152_972_3 * b,
            ]
            .map(bhs_di_encode)
        }
    };
    let src = original.map(|v| bhs_di_decode(v.max(0.0)));
    let temperature = params.temperature.clamp(-1.0, 1.0);
    let tint = params.tint.clamp(-1.0, 1.0);
    let mut gain = [
        (temperature * 0.45 + tint * 0.12 + params.red_printer_light.clamp(-12.0, 12.0) / 12.0)
            .exp2(),
        (-tint * 0.25 + params.green_printer_light.clamp(-12.0, 12.0) / 12.0).exp2(),
        (-temperature * 0.55 + tint * 0.12 + params.blue_printer_light.clamp(-12.0, 12.0) / 12.0)
            .exp2(),
    ];
    if params.keep_brightness {
        let normalization = 1.0 / (0.2126 * gain[0] + 0.7152 * gain[1] + 0.0722 * gain[2]);
        gain = gain.map(|v| v * normalization);
    }
    let exposure = params.exposure.clamp(-5.0, 5.0).exp2();
    let flare = params.flare.clamp(-1.0, 1.0) * 0.006;
    let adjusted: [f32; 3] =
        std::array::from_fn(|i| bhs_di_encode((src[i] * gain[i] * exposure + flare).max(0.0)));
    let linear = std::array::from_fn(|i| bhs_di_decode(adjusted[i] + original[i].min(0.0)));
    match space {
        BhsD6Space::Rec709 => linear.map(|v| bhs_g24_encode(bhs_roll(v))),
        BhsD6Space::DaVinci => [
            0.562_767_46 * linear[0] + 0.323_516_6 * linear[1] + 0.113_715_96 * linear[2],
            0.077_754_64 * linear[0] + 0.749_577_34 * linear[1] + 0.172_668_02 * linear[2],
            0.064_669_2 * linear[0] + 0.191_998_69 * linear[1] + 0.743_332_1 * linear[2],
        ]
        .map(bhs_di_encode),
        BhsD6Space::AcesCct => [
            0.613_097_4 * linear[0] + 0.339_523_14 * linear[1] + 0.047_379_45 * linear[2],
            0.070_193_72 * linear[0] + 0.916_353_9 * linear[1] + 0.013_452_4 * linear[2],
            0.020_615_59 * linear[0] + 0.109_569_77 * linear[1] + 0.869_814_63 * linear[2],
        ]
        .map(bhs_cct_encode),
    }
}

fn default_background_mask_selection() -> String {
    "background".to_owned()
}

fn default_luminance_range() -> [f32; 2] {
    [0.0, 1.0]
}

fn default_hue_range() -> [f32; 2] {
    [0.0, 360.0]
}

fn default_luminance_softness() -> f32 {
    0.05
}

fn default_hue_softness() -> f32 {
    12.0
}

fn default_hue_min_chroma() -> f32 {
    0.03
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BackgroundMaskLayer {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_background_mask_selection")]
    pub selection: String,
    #[serde(default)]
    pub mask_png_base64: String,
    #[serde(default)]
    pub exposure_ev: f32,
    #[serde(default)]
    pub temperature: f32,
    #[serde(default)]
    pub tint: f32,
    #[serde(default)]
    pub saturation: f32,
    /// Edge softness, in mask pixels, 0..50.
    #[serde(default)]
    pub feather: f32,
    /// Grows (positive) or shrinks (negative) the mask, -50..50 mask pixels.
    #[serde(default)]
    pub expand: f32,
    /// Luminance band on 0..1 encoded luma; full range leaves it open.
    #[serde(default = "default_luminance_range")]
    pub luminance_range: [f32; 2],
    /// Hue band in degrees 0..360; low > high wraps across 0°.
    #[serde(default = "default_hue_range")]
    pub hue_range: [f32; 2],
    /// Soft edge width of the luminance band, in luma units.
    #[serde(default = "default_luminance_softness")]
    pub luminance_softness: f32,
    /// Soft edge width of the hue band, in degrees.
    #[serde(default = "default_hue_softness")]
    pub hue_softness: f32,
    /// Minimum chroma for the hue band.
    #[serde(default = "default_hue_min_chroma")]
    pub hue_min_chroma: f32,
    /// `LaMa`'s repaired crop, kept as an editable patch in this mask layer.
    #[serde(default)]
    pub inpaint_patch_png_base64: String,
    /// Normalized top-left x, y, width, height in the source frame.
    #[serde(default)]
    pub inpaint_bounds: [f32; 4],
    /// Colour space used to develop the input given to `LaMa`.
    #[serde(default)]
    pub inpaint_color_space: String,
    /// Brush strokes that made the repair patch, kept so an export reruns the
    /// fill at its own size instead of upscaling a preview crop.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub erase_strokes: Vec<EraseStroke>,
}

/// One engine fill: points and radius as fractions of the frame, the same
/// units `remove` takes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EraseStroke {
    #[serde(default)]
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ColorDensityParams {
    #[serde(default)]
    pub master: f32,
    #[serde(default)]
    pub red: f32,
    #[serde(default)]
    pub yellow: f32,
    #[serde(default)]
    pub green: f32,
    #[serde(default)]
    pub cyan: f32,
    #[serde(default)]
    pub blue: f32,
    #[serde(default)]
    pub magenta: f32,
}

impl ColorDensityParams {
    pub fn is_identity(self) -> bool {
        self.master == 0.0
            && self.red == 0.0
            && self.yellow == 0.0
            && self.green == 0.0
            && self.cyan == 0.0
            && self.blue == 0.0
            && self.magenta == 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilmCompressionParams {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub impact: f32,
    #[serde(default = "compression_white_default")]
    pub white_point: f32,
    #[serde(default = "compression_range_default")]
    pub range: f32,
    #[serde(default)]
    pub color_density: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilmExpandParams {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub blacks: f32,
    #[serde(default)]
    pub whites: f32,
    #[serde(default = "expand_mode_default")]
    pub mode: FilmExpandMode,
    #[serde(default = "expand_impact_default")]
    pub impact: f32,
}

fn compression_white_default() -> f32 {
    100.0
}
fn compression_range_default() -> f32 {
    50.0
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum FilmExpandMode {
    #[default]
    Luminance,
    #[serde(rename = "RGB")]
    Rgb,
}

fn expand_mode_default() -> FilmExpandMode {
    FilmExpandMode::Luminance
}
fn expand_impact_default() -> f32 {
    1.0
}

impl Default for FilmCompressionParams {
    fn default() -> Self {
        Self {
            enabled: false,
            impact: 0.0,
            white_point: 100.0,
            range: 50.0,
            color_density: 50.0,
        }
    }
}
impl Default for FilmExpandParams {
    fn default() -> Self {
        Self {
            enabled: false,
            blacks: 0.0,
            whites: 100.0,
            mode: expand_mode_default(),
            impact: 1.0,
        }
    }
}

/// Skin shaper controls shared by the CPU post pass and resident display shader.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SkinShaperParams {
    #[serde(default)]
    pub global_sat: f32,
    #[serde(default)]
    pub global_dens: f32,
    #[serde(default)]
    pub hue_rotate: f32,
    #[serde(default)]
    pub hue_center: f32,
    #[serde(default = "default_skin_hue_range")]
    pub hue_range: f32,
    #[serde(default = "default_skin_luma_center")]
    pub sigmoid_shift: f32,
    #[serde(default = "default_skin_luma_range")]
    pub bellcurve_width: f32,
    #[serde(default)]
    pub phighlighter: bool,
}

fn default_skin_hue_range() -> f32 {
    40.0
}
fn default_skin_luma_center() -> f32 {
    0.5
}
fn default_skin_luma_range() -> f32 {
    1.0
}

impl Default for SkinShaperParams {
    fn default() -> Self {
        Self {
            global_sat: 0.0,
            global_dens: 0.0,
            hue_rotate: 0.0,
            hue_center: 0.0,
            hue_range: 40.0,
            sigmoid_shift: 0.5,
            bellcurve_width: 1.0,
            phighlighter: false,
        }
    }
}

impl SkinShaperParams {
    fn is_identity(self) -> bool {
        self.global_sat == 0.0
            && self.global_dens == 0.0
            && self.hue_rotate == 0.0
            && !self.phighlighter
    }
}

fn density_control(value: f32) -> f32 {
    value.clamp(-1.0, 0.0)
}

/// GPL-3.0 adaptation of `ME_Desatch.dctl`'s RGB→cone→RGB transfer. Keep its
/// spherical radius, hue, and polar coordinate intact; only density radius
/// changes. See `docs/ME_Desatch_NOTICE.md`.
fn apply_color_density(rgb: [f32; 3], settings: ColorDensityParams) -> [f32; 3] {
    const TAU: f32 = std::f32::consts::TAU;
    const HUE_RADIUS: f32 = 0.1666;
    let rtr = rgb[0] * 0.81649658 - rgb[1] * 0.40824829 - rgb[2] * 0.40824829;
    let rtg = (rgb[1] - rgb[2]) * std::f32::consts::FRAC_1_SQRT_2;
    let rtb = (rgb[0] + rgb[1] + rgb[2]) * 0.57735027;
    let theta = rtg.atan2(rtr).rem_euclid(TAU);
    let phi = (rtr.hypot(rtg)).atan2(rtb);
    let hue = theta / TAU;
    let polar = phi * 1.046_773_4;
    let mut factor = 1.0 + density_control(settings.master) * polar;
    for (center, raw) in [
        (0.0, settings.red),
        (0.1666, settings.yellow),
        (0.3330, settings.green),
        (0.4999, settings.cyan),
        (0.6660, settings.blue),
        (0.8333, settings.magenta),
    ] {
        let direct = (hue - center).abs();
        let distance = if center == 0.0 {
            direct.min(1.0 - direct)
        } else {
            direct
        };
        if raw != 0.0 && distance <= HUE_RADIUS {
            factor *= 1.0 + density_control(raw) * (1.0 - distance / HUE_RADIUS) * polar;
        }
    }
    let sat_magnitude = |theta: f32, phi: f32| {
        let base_phi = 0.615_479_7_f32;
        let corner_phi = std::f32::consts::FRAC_PI_4;
        let hue_coef1 = 1.0 / (2.0 - corner_phi / base_phi);
        let sector = theta.rem_euclid(std::f32::consts::FRAC_PI_3);
        let hue_coef2 =
            2.0 * phi * ((2.0 * std::f32::consts::PI / 3.0) - sector).sin() / 1.732_050_8;
        let hue_magnitude = ((3.0 * theta + std::f32::consts::PI).cos().acos()
            / (std::f32::consts::PI * hue_coef1)
            + (corner_phi / base_phi - 1.0))
            * hue_coef2;
        (hue_magnitude + base_phi).sin()
    };
    let radius = rtr.hypot(rtg).hypot(rtb) * sat_magnitude(theta, phi) * factor;
    let phi = polar / 1.046_773_4;
    let spherical_radius =
        radius / sat_magnitude(theta, phi).abs().max(1.0e-12) * sat_magnitude(theta, phi).signum();
    let sin_phi = phi.sin();
    let x = spherical_radius * sin_phi * theta.cos();
    let y = spherical_radius * sin_phi * theta.sin();
    let z = spherical_radius * phi.cos();
    [
        x * 0.81649658 + z * 0.57735027,
        x * -0.40824829 + y * std::f32::consts::FRAC_1_SQRT_2 + z * 0.57735027,
        x * -0.40824829 - y * std::f32::consts::FRAC_1_SQRT_2 + z * 0.57735027,
    ]
    .map(|v| v.clamp(0.0, 1.0))
}

fn decode_mask_png(encoded: &str) -> Option<image::GrayImage> {
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
        .and_then(|png| image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok())
        .map(|mask| mask.to_luma8())
        .filter(|mask| mask.width() > 0 && mask.height() > 0)
}

fn decode_patch_png(encoded: &str) -> Option<image::RgbImage> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    let patch = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .ok()?
        .to_rgb8();
    (patch.width() > 0 && patch.height() > 0).then_some(patch)
}

/// A layer changes the render when a slider is off zero or it carries a repair.
fn repaints(layer: &BackgroundMaskLayer) -> bool {
    layer.exposure_ev != 0.0
        || layer.temperature != 0.0
        || layer.tint != 0.0
        || layer.saturation != 0.0
        || !layer.inpaint_patch_png_base64.is_empty()
}

impl PostParams {
    /// The first background mask layer that would repaint the frame whose
    /// stored mask or repair PNG cannot be read, named for the screen. A layer
    /// that paints nothing, or changes nothing, stays quiet: the render loses
    /// nothing until the layer is used.
    pub fn unreadable_mask_reason(&self) -> Option<String> {
        for (index, layer) in self.background_masks.iter().enumerate() {
            if !repaints(layer) || layer.mask_png_base64.is_empty() {
                continue;
            }
            let mask_reads = decode_mask_png(&layer.mask_png_base64).is_some();
            let patch_reads = layer.inpaint_patch_png_base64.is_empty()
                || decode_patch_png(&layer.inpaint_patch_png_base64).is_some();
            if !mask_reads || !patch_reads {
                let name = if layer.id.trim().is_empty() {
                    (index + 1).to_string()
                } else {
                    layer.id.clone()
                };
                return Some(format!("Mask layer {name} could not be read."));
            }
        }
        None
    }

    pub fn is_identity(&self) -> bool {
        self.brightness == 0.0
            && self.contrast == 0.0
            && self.whites == 0.0
            && self.blacks == 0.0
            && self.saturation == 0.0
            && self.bhs_d6.is_identity()
            && self.skin_shaper.is_identity()
            && self.color_density.is_identity()
            && self.elastic_color.is_identity()
            && self.hue_shaper.is_identity()
            && self.split_tone.is_identity()
            && (self.background_mask_png_base64.is_empty()
                || (self.background_exposure_ev == 0.0
                    && self.background_temperature == 0.0
                    && self.background_tint == 0.0
                    && self.background_saturation == 0.0))
            && self.background_masks.iter().all(|mask| {
                mask.exposure_ev == 0.0
                    && mask.temperature == 0.0
                    && mask.tint == 0.0
                    && mask.saturation == 0.0
                    && mask.inpaint_patch_png_base64.is_empty()
            })
            && !self.film_compression.enabled
            && !self.film_expand.enabled
    }
}

fn rgb_to_hsl(rgb: [f32; 3]) -> [f32; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let delta = max - min;
    let lightness = f32::midpoint(max, min);
    if delta <= 1e-6 {
        return [0.0, 0.0, lightness];
    }
    let saturation = if lightness < 0.5 {
        delta / (max + min).max(1e-6)
    } else {
        delta / (2.0 - max - min).max(1e-6)
    };
    let mut hue = if max == rgb[0] {
        (rgb[1] - rgb[2]) / delta
    } else if max == rgb[1] {
        2.0 + (rgb[2] - rgb[0]) / delta
    } else {
        4.0 + (rgb[0] - rgb[1]) / delta
    };
    hue *= 60.0;
    if hue < 0.0 {
        hue += 360.0;
    }
    [hue, saturation, lightness]
}

fn hue_distance(a: f32, b: f32) -> f32 {
    let distance = (a - b).rem_euclid(360.0);
    distance.min(360.0 - distance)
}

fn hsl_to_rgb(hsl: [f32; 3]) -> [f32; 3] {
    let [hue, saturation, lightness] = hsl;
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let match_value = lightness - chroma * 0.5;
    let rgb = if sector < 1.0 {
        [chroma, x, 0.0]
    } else if sector < 2.0 {
        [x, chroma, 0.0]
    } else if sector < 3.0 {
        [0.0, chroma, x]
    } else if sector < 4.0 {
        [0.0, x, chroma]
    } else if sector < 5.0 {
        [x, 0.0, chroma]
    } else {
        [chroma, 0.0, x]
    };
    rgb.map(|v| (v + match_value).clamp(0.0, 1.0))
}

/// Skin shaping is one display-referred stage: the hue and luminance masks,
/// six-color density map, saturation, hue rotation and highlight view travel
/// together through this small parameter interface. `subject` is the saved
/// subject mask's coverage at this pixel (1 without one), so detection runs
/// inside the subject the mask found.
fn apply_skin_shaper(rgb: [f32; 3], p: SkinShaperParams, subject: f32) -> [f32; 3] {
    let hsl = rgb_to_hsl(rgb);
    let target_hue = (20.0 - p.hue_center.clamp(-30.0, 30.0)).rem_euclid(360.0);
    let hue_distance = hue_distance(hsl[0], target_hue);
    let hue_width = p.hue_range.clamp(15.0, 65.0).max(1e-6);
    let hue_mask = (-(hue_distance * hue_distance) / (hue_width * hue_width)).exp();
    let luma_width = (0.4 * p.bellcurve_width.clamp(0.25, 1.75)).max(1e-6);
    let luma_distance = (hsl[2] - p.sigmoid_shift.clamp(0.0, 1.0)).abs();
    let luma_mask = (-(luma_distance * luma_distance) / (luma_width * luma_width)).exp();
    let mask = hue_mask * luma_mask * subject.clamp(0.0, 1.0);

    let global_density = -p.global_dens.clamp(-1.0, 1.0);
    let sat = p.global_sat.clamp(-1.0, 0.999);
    let red = [
        1.0 + global_density,
        -sat + global_density,
        -sat + global_density,
    ];
    let green = [
        -sat + global_density,
        1.0 + global_density,
        -sat + global_density,
    ];
    let blue = [
        -sat + global_density,
        -sat + global_density,
        1.0 + global_density,
    ];
    let cyan_density = global_density * 0.8;
    let magenta_density = global_density * 0.8;
    let yellow_density = global_density * 0.6;
    let cyan = [-sat + cyan_density, 1.0 + cyan_density, 1.0 + cyan_density];
    let magenta = [
        1.0 + magenta_density,
        -sat + magenta_density,
        1.0 + magenta_density,
    ];
    let yellow = [
        1.0 + yellow_density,
        1.0 + yellow_density,
        -sat + yellow_density,
    ];
    let adjusted: [f32; 3] = if rgb[0] > rgb[1] {
        if rgb[1] > rgb[2] {
            std::array::from_fn(|i| {
                rgb[0] * red[i] + rgb[1] * (yellow[i] - red[i]) + rgb[2] * (1.0 - yellow[i])
            })
        } else if rgb[0] > rgb[2] {
            std::array::from_fn(|i| {
                rgb[0] * red[i] + rgb[1] * (1.0 - magenta[i]) + rgb[2] * (magenta[i] - red[i])
            })
        } else {
            std::array::from_fn(|i| {
                rgb[0] * (magenta[i] - blue[i]) + rgb[1] * (1.0 - magenta[i]) + rgb[2] * blue[i]
            })
        }
    } else if rgb[2] > rgb[1] {
        std::array::from_fn(|i| {
            rgb[0] * (1.0 - cyan[i]) + rgb[1] * (cyan[i] - blue[i]) + rgb[2] * blue[i]
        })
    } else if rgb[2] > rgb[0] {
        std::array::from_fn(|i| {
            rgb[0] * (1.0 - cyan[i]) + rgb[1] * green[i] + rgb[2] * (cyan[i] - green[i])
        })
    } else {
        std::array::from_fn(|i| {
            rgb[0] * (yellow[i] - green[i]) + rgb[1] * green[i] + rgb[2] * (1.0 - yellow[i])
        })
    };
    let mut shaped_hsl = rgb_to_hsl(adjusted.map(|v| v.clamp(0.0, 1.0)));
    shaped_hsl[0] = (shaped_hsl[0] - p.hue_rotate.clamp(-60.0, 60.0)).rem_euclid(360.0);
    let shaped = hsl_to_rgb(shaped_hsl);
    let base = if p.phighlighter {
        let luminance = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        [luminance * 0.1 + 0.18; 3]
    } else {
        rgb
    };
    std::array::from_fn(|i| (base[i] + (shaped[i] - base[i]) * mask).clamp(0.0, 1.0))
}

/// sRGB-encoded middle grey (18% reflectance), the contrast pivot.
const PIVOT: f64 = 0.461_356;
/// How far Whites and Blacks at ±100 move their end point.
const LEVELS_RANGE: f64 = 0.15;
const LUT_SIZE: usize = 4096;

/// Luminance weights of an output colour space: the Y row of its RGB → XYZ
/// matrix. Unknown names fall back to sRGB, as the scan's output does.
fn luminance_weights(color_space: &str) -> [f32; 3] {
    RgbColourspace::output(color_space).rgb_to_xyz[1].map(|v| v as f32)
}

fn srgb_encode(x: f64) -> f64 {
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_decode(x: f64) -> f64 {
    if x <= 0.040_45 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// An output space's transfer function, with sRGB's exactly as before.
struct Transfer(&'static RgbColourspace);

impl Transfer {
    fn decode(&self, v: f64) -> f64 {
        if self.0.name == "sRGB" {
            srgb_decode(v)
        } else {
            self.0.cctf.decode(v)
        }
    }
    fn encode(&self, v: f64) -> f64 {
        if self.0.name == "sRGB" {
            srgb_encode(v)
        } else {
            self.0.cctf.encode(v)
        }
    }
}

/// The tone curve on encoded luminance, [0, 1] → [0, 1], non-decreasing.
fn tone(params: &PostParams, mut e: f64) -> f64 {
    // Brightness: a rational curve with finite slope at both ends, so lifting
    // the midtones doesn't amplify the grain in the deepest shadows.
    let k = 2f64.powf(1.25 * f64::from(params.brightness) / 100.0);
    e = k * e / (1.0 + (k - 1.0) * e);
    // Contrast: blend toward (or away from) a quadratic S-curve that keeps
    // black and white. The slope at the pivot is 1 + a, so a ≥ -0.75 keeps
    // the curve rising.
    let c = f64::from(params.contrast) / 100.0;
    let a = if c < 0.0 { 0.75 * c } else { c };
    let s = if e < PIVOT {
        PIVOT * (e / PIVOT).powi(2)
    } else {
        1.0 - (1.0 - PIVOT) * ((1.0 - e) / (1.0 - PIVOT)).powi(2)
    };
    e += a * (s - e);
    // Whites and blacks: levels on the end points.
    let black = -LEVELS_RANGE * f64::from(params.blacks) / 100.0;
    let white = 1.0 - LEVELS_RANGE * f64::from(params.whites) / 100.0;
    ((e - black) / (white - black)).clamp(0.0, 1.0)
}

/// Linear interpolation in a table sampled on [0, 1].
fn lookup(table: &[f32], x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0) * (table.len() - 1) as f32;
    let i = (t as usize).min(table.len() - 2);
    let f = t - i as f32;
    table[i] + (table[i + 1] - table[i]) * f
}

/// Post adjustments prepared for per-pixel use. Every curve is tabulated, so
/// applying them costs a few lookups per pixel.
pub struct PostProcess {
    bhs_d6: BhsD6,
    saturation: f32,
    /// The output space's luminance weights.
    luma: [f32; 3],
    /// Whether pixels arrive, and leave, encoded with the output space's
    /// transfer function rather than linear.
    encoded: bool,
    /// Encoded → linear.
    decode: Vec<f32>,
    /// Linear → encoded, sampled on √x for resolution near black.
    encode: Vec<f32>,
    /// Linear luminance → adjusted linear luminance, sampled on √Y.
    tone: Vec<f32>,
    skin_shaper: SkinShaperParams,
    skin_subject_mask: Option<image::GrayImage>,
    color_density: ColorDensityParams,
    elastic_color: ElasticColorParams,
    hue_shaper: HueShaperParams,
    split_tone: SplitToneParams,
    color: ColorContext,
    film_compression: FilmCompressionParams,
    film_expand: FilmExpandParams,
    background_masks: Vec<BackgroundMaskData>,
}

struct BackgroundMaskData {
    mask: image::GrayImage,
    adjustment: [f32; 4],
    luminance_range: [f32; 2],
    hue_range: [f32; 2],
    luminance_softness: f32,
    hue_softness: f32,
    hue_min_chroma: f32,
    inpaint: Option<InpaintData>,
}

/// Separable sliding-window box operation, radius in pixels.
fn box_pass(src: &[f32], width: usize, height: usize, radius: usize, max: bool) -> Vec<f32> {
    if radius == 0 || width == 0 || height == 0 {
        return src.to_vec();
    }
    let mut across = vec![0.0f32; src.len()];
    let pick = |a: f32, b: f32| if max { a.max(b) } else { a.min(b) };
    for y in 0..height {
        for x in 0..width {
            let mut value = src[y * width + x];
            let lo = x.saturating_sub(radius);
            let hi = (x + radius).min(width - 1);
            for xx in lo..=hi {
                value = pick(value, src[y * width + xx]);
            }
            across[y * width + x] = value;
        }
    }
    let mut out = vec![0.0f32; src.len()];
    for y in 0..height {
        let lo = y.saturating_sub(radius);
        let hi = (y + radius).min(height - 1);
        for x in 0..width {
            let mut value = across[lo * width + x];
            for yy in lo + 1..=hi {
                value = pick(value, across[yy * width + x]);
            }
            out[y * width + x] = value;
        }
    }
    out
}

/// Separable box blur, radius in pixels, applied three times for a smooth edge.
fn blur_pass(src: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || width == 0 || height == 0 {
        return src.to_vec();
    }
    let mut current = src.to_vec();
    for _ in 0..3 {
        let mut across = vec![0.0f32; current.len()];
        for y in 0..height {
            for x in 0..width {
                let lo = x.saturating_sub(radius);
                let hi = (x + radius).min(width - 1);
                let sum: f32 = current[y * width + lo..=y * width + hi].iter().sum();
                across[y * width + x] = sum / (hi - lo + 1) as f32;
            }
        }
        let mut out = vec![0.0f32; current.len()];
        for y in 0..height {
            let lo = y.saturating_sub(radius);
            let hi = (y + radius).min(height - 1);
            for x in 0..width {
                let sum: f32 = (lo..=hi).map(|yy| across[yy * width + x]).sum();
                out[y * width + x] = sum / (hi - lo + 1) as f32;
            }
        }
        current = out;
    }
    current
}

/// Grows, shrinks and softens a mask, with radii in mask pixels.
pub fn shape_mask(mask: &image::GrayImage, feather: f32, expand: f32) -> image::GrayImage {
    let (width, height) = (mask.width() as usize, mask.height() as usize);
    if width == 0 || height == 0 {
        return mask.clone();
    }
    let expand = expand.clamp(-50.0, 50.0);
    let feather = feather.clamp(0.0, 50.0);
    let expand_radius = expand.abs().round() as usize;
    let feather_radius = feather.round() as usize;
    if expand_radius == 0 && feather_radius == 0 {
        return mask.clone();
    }
    let mut values: Vec<f32> = mask
        .pixels()
        .map(|pixel| f32::from(pixel.0[0]) / 255.0)
        .collect();
    if expand_radius > 0 {
        values = box_pass(&values, width, height, expand_radius.min(50), expand > 0.0);
    }
    if feather_radius > 0 {
        values = blur_pass(&values, width, height, feather_radius.min(50));
    }
    let mut out = image::GrayImage::new(mask.width(), mask.height());
    for (index, value) in values.iter().enumerate() {
        let level = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.put_pixel(
            (index % width) as u32,
            (index / width) as u32,
            image::Luma([level]),
        );
    }
    out
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    if edge1 <= edge0 {
        return if value < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much a colour falls inside the luma and hue bands, with the user's
/// softness and saturation threshold. Hue low > high wraps across 0°.
fn range_coverage(
    rgb: [f32; 3],
    luminance_range: [f32; 2],
    hue_range: [f32; 2],
    luminance_softness: f32,
    hue_softness: f32,
    hue_min_chroma: f32,
) -> f32 {
    let luma = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).clamp(0.0, 1.0);
    let [low, high] = luminance_range;
    let luma_gate = if low <= 0.0 && high >= 1.0 {
        1.0
    } else {
        let soft = luminance_softness.max(0.001);
        smoothstep(low - soft, low, luma) * (1.0 - smoothstep(high, high + soft, luma))
    };
    if luma_gate <= 0.0 {
        return 0.0;
    }
    let [hue_low, hue_high] = hue_range;
    if hue_low <= 0.0 && hue_high >= 360.0 {
        return luma_gate;
    }
    let chroma = rgb[0].max(rgb[1]).max(rgb[2]) - rgb[0].min(rgb[1]).min(rgb[2]);
    let chroma_gate = if hue_min_chroma <= 0.0 {
        1.0
    } else {
        smoothstep(0.0, hue_min_chroma, chroma)
    };
    if chroma <= 1e-6 {
        return 0.0;
    }
    let hue = rgb_to_hsl(rgb)[0];
    let width = if hue_high >= hue_low {
        hue_high - hue_low
    } else {
        360.0 - hue_low + hue_high
    };
    let offset = (hue - hue_low).rem_euclid(360.0);
    let distance = if offset <= width {
        0.0
    } else {
        (offset - width).min(360.0 - offset)
    };
    let hue_gate = 1.0 - smoothstep(0.0, hue_softness.max(0.01), distance);
    luma_gate * hue_gate * chroma_gate
}

struct InpaintData {
    patch: image::RgbImage,
    bounds: [f32; 4],
    source_space: &'static RgbColourspace,
    target_space: &'static RgbColourspace,
    to_target: Option<[[f64; 3]; 3]>,
}

/// Bilinearly sample a repaired crop at the output pixel's normalized source
/// coordinate. The repair is stored in the mask layer so every render path
/// applies it at the same stage and resolution.
fn sample_inpaint(
    data: &InpaintData,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    encoded: bool,
) -> Option<[f32; 3]> {
    let [bx, by, bw, bh] = data.bounds;
    if ![bx, by, bw, bh].iter().all(|v| v.is_finite()) || bw <= 0.0 || bh <= 0.0 {
        return None;
    }
    let u = (x as f32 + 0.5) / width.max(1) as f32;
    let v = (y as f32 + 0.5) / height.max(1) as f32;
    let lx = (u - bx) / bw;
    let ly = (v - by) / bh;
    if !(0.0..=1.0).contains(&lx) || !(0.0..=1.0).contains(&ly) {
        return None;
    }
    let patch = &data.patch;
    let gx = (lx * patch.width() as f32 - 0.5).clamp(0.0, (patch.width() - 1) as f32);
    let gy = (ly * patch.height() as f32 - 0.5).clamp(0.0, (patch.height() - 1) as f32);
    let x0 = gx.floor() as u32;
    let y0 = gy.floor() as u32;
    let x1 = (x0 + 1).min(patch.width() - 1);
    let y1 = (y0 + 1).min(patch.height() - 1);
    let fx = gx - x0 as f32;
    let fy = gy - y0 as f32;
    let rgb: [f64; 3] = std::array::from_fn(|c| {
        let p00 = f32::from(patch.get_pixel(x0, y0)[c]) / 255.0;
        let p10 = f32::from(patch.get_pixel(x1, y0)[c]) / 255.0;
        let p01 = f32::from(patch.get_pixel(x0, y1)[c]) / 255.0;
        let p11 = f32::from(patch.get_pixel(x1, y1)[c]) / 255.0;
        let top = p00 + (p10 - p00) * fx;
        let bottom = p01 + (p11 - p01) * fx;
        f64::from(top + (bottom - top) * fy)
    });
    let linear = rgb.map(|channel| data.source_space.cctf.decode(channel));
    let converted = data
        .to_target
        .as_ref()
        .map_or(linear, |matrix| colorspace::mat3_vec_f64(matrix, linear));
    Some(converted.map(|channel| {
        let value = if encoded {
            data.target_space.cctf.encode(channel)
        } else {
            channel
        };
        value.clamp(0.0, 1.0) as f32
    }))
}

impl PostProcess {
    /// `encoded` and `color_space` describe the scan's output, as
    /// `io.output_cctf_encoding` and `io.output_color_space`.
    pub fn new(params: &PostParams, encoded: bool, color_space: &str) -> Self {
        let space = Transfer(RgbColourspace::output(color_space));
        let samples = |f: &dyn Fn(f64) -> f64| -> Vec<f32> {
            (0..LUT_SIZE)
                .map(|i| f(i as f64 / (LUT_SIZE - 1) as f64) as f32)
                .collect()
        };
        let decode_mask = |encoded: &str| {
            decode_mask_png(encoded).map(|mask| {
                let longest = mask.width().max(mask.height());
                if longest > 4096 {
                    let scale = 4096.0 / longest as f32;
                    image::imageops::resize(
                        &mask,
                        ((mask.width() as f32 * scale).round() as u32).max(1),
                        ((mask.height() as f32 * scale).round() as u32).max(1),
                        image::imageops::FilterType::Triangle,
                    )
                } else {
                    mask
                }
            })
        };
        let target_space = RgbColourspace::output(color_space);
        let decode_patch = |layer: &BackgroundMaskLayer| {
            let patch = decode_patch_png(&layer.inpaint_patch_png_base64)?;
            let source_space = if layer.inpaint_color_space.is_empty() {
                target_space
            } else {
                RgbColourspace::find(&layer.inpaint_color_space).unwrap_or(target_space)
            };
            let to_target = (source_space.name != target_space.name)
                .then(|| colorspace::icc_rgb_to_rgb(source_space, target_space));
            Some(InpaintData {
                patch,
                bounds: layer.inpaint_bounds,
                source_space,
                target_space,
                to_target,
            })
        };
        let mut background_masks: Vec<_> = params
            .background_masks
            .iter()
            .filter_map(|layer| {
                decode_mask(&layer.mask_png_base64).map(|mask| BackgroundMaskData {
                    mask: shape_mask(&mask, layer.feather, layer.expand),
                    adjustment: [
                        layer.exposure_ev,
                        layer.temperature,
                        layer.tint,
                        layer.saturation,
                    ],
                    luminance_range: layer.luminance_range,
                    hue_range: layer.hue_range,
                    luminance_softness: layer.luminance_softness,
                    hue_softness: layer.hue_softness,
                    hue_min_chroma: layer.hue_min_chroma,
                    inpaint: decode_patch(layer),
                })
            })
            .collect();
        // Read pre-layer sidecars without changing their established behavior.
        if background_masks.is_empty()
            && let Some(mask) = decode_mask(&params.background_mask_png_base64)
        {
            background_masks.push(BackgroundMaskData {
                mask,
                adjustment: [
                    params.background_exposure_ev,
                    params.background_temperature,
                    params.background_tint,
                    params.background_saturation,
                ],
                luminance_range: default_luminance_range(),
                hue_range: default_hue_range(),
                luminance_softness: default_luminance_softness(),
                hue_softness: default_hue_softness(),
                hue_min_chroma: default_hue_min_chroma(),
                inpaint: None,
            });
        }
        let skin_subject_mask = decode_mask(&params.skin_subject_mask_png_base64);
        let decode = samples(&|v| space.decode(v));
        let encode = samples(&|s| space.encode(s * s));
        let mid_encoded = lookup(&encode, 0.18_f32.sqrt());
        Self {
            bhs_d6: BhsD6::new(&params.bhs_d6, encoded, color_space),
            saturation: params.saturation / 100.0,
            luma: luminance_weights(color_space),
            encoded,
            decode,
            encode,
            tone: samples(&|s| srgb_decode(tone(params, srgb_encode(s * s)))),
            skin_shaper: params.skin_shaper,
            skin_subject_mask,
            color_density: params.color_density,
            elastic_color: params.elastic_color.clone(),
            hue_shaper: params.hue_shaper.clone(),
            split_tone: params.split_tone.clone(),
            color: ColorContext::new(RgbColourspace::output(color_space), mid_encoded),
            film_compression: params.film_compression,
            film_expand: params.film_expand,
            background_masks,
        }
    }

    /// Adjusts one pixel. Input channels are expected in [0, 1], clipped like
    /// a display; so is the result. Without a coordinate a saved subject mask
    /// cannot be sampled, so this shapes the whole frame; the render and
    /// preview paths use [`Self::apply_rgb_at`].
    pub fn apply_rgb(&self, rgb: [f32; 3]) -> [f32; 3] {
        self.apply_rgb_without_position(rgb, 1.0)
    }

    fn apply_rgb_without_position(&self, rgb: [f32; 3], subject: f32) -> [f32; 3] {
        let rgb = self.bhs_d6.apply(rgb);
        let mut c = if self.encoded {
            rgb.map(|v| lookup(&self.decode, v))
        } else {
            rgb.map(|v| v.clamp(0.0, 1.0))
        };
        let y = self.luma[0] * c[0] + self.luma[1] * c[1] + self.luma[2] * c[2];
        let y2 = lookup(&self.tone, y.max(0.0).sqrt());
        if y <= 1e-9 {
            c = [y2; 3];
        } else {
            c = c.map(|v| v * (y2 / y));
            // Above white, give up saturation rather than luminance or hue.
            let max = c[0].max(c[1]).max(c[2]);
            if max > 1.0 {
                let k = (1.0 - y2) / (max - y2);
                c = c.map(|v| y2 + (v - y2) * k);
            }
        }
        let mut f = 1.0 + self.saturation;
        if f > 1.0 {
            // Stop at the gamut boundary, keeping the hue.
            for v in c {
                let d = v - y2;
                if d > 0.0 {
                    f = f.min((1.0 - y2) / d);
                } else if d < 0.0 {
                    f = f.min(y2 / -d);
                }
            }
        }
        c = c.map(|v| (y2 + (v - y2) * f).clamp(0.0, 1.0));
        // Hue is a perceptual control selected from the displayed scan. Run
        // the display-referred operations in the output's encoded RGB space
        // so hue angles match the image and the picker. The surrounding tone
        // work stays linear and the result is decoded before returning to the
        // rest of the pipeline.
        if (self.film_expand.enabled && self.film_expand.impact > 0.0)
            || (self.film_compression.enabled && self.film_compression.impact > 0.0)
            || !self.skin_shaper.is_identity()
            || !self.color_density.is_identity()
            || !self.elastic_color.is_identity()
            || !self.hue_shaper.is_identity()
            || !self.split_tone.is_identity()
        {
            let mut display = c.map(|v| lookup(&self.encode, v.max(0.0).sqrt()));
            if self.film_expand.enabled && self.film_expand.impact > 0.0 {
                let p = &self.film_expand;
                let black = p.blacks.clamp(-20.0, 30.0) / 100.0;
                let white = p.whites.clamp(30.0, 120.0) / 100.0;
                let span = (white - black).max(1e-6);
                let amount = p.impact.clamp(0.0, 1.0);
                let expanded = if p.mode == FilmExpandMode::Rgb {
                    display.map(|v| ((v - black) / span).clamp(0.0, 1.0))
                } else {
                    let y = self.luma[0] * display[0]
                        + self.luma[1] * display[1]
                        + self.luma[2] * display[2];
                    let y2 = ((y - black) / span).clamp(0.0, 1.0);
                    if y <= 1e-8 {
                        [y2; 3]
                    } else {
                        display.map(|v| (v * y2 / y).clamp(0.0, 1.0))
                    }
                };
                display = std::array::from_fn(|i| display[i] + (expanded[i] - display[i]) * amount);
            }
            if self.film_compression.enabled && self.film_compression.impact > 0.0 {
                let p = self.film_compression;
                let y = self.luma[0] * display[0]
                    + self.luma[1] * display[1]
                    + self.luma[2] * display[2];
                let start = p.white_point.clamp(50.0, 120.0) / 100.0;
                let range = (p.range.clamp(0.0, 100.0) / 100.0 * 0.5).max(0.01);
                let compressed = if y <= start {
                    y
                } else {
                    start + range * (1.0 - (-(y - start) / range).exp())
                };
                let amount = p.impact.clamp(0.0, 100.0) / 100.0;
                let target = y + (compressed - y) * amount;
                if y > 1e-8 {
                    let density = 1.0 + p.color_density.clamp(0.0, 100.0) / 100.0 * amount;
                    display =
                        display.map(|v| (target + (v - y) * target / y * density).clamp(0.0, 1.0));
                }
            }

            if !self.skin_shaper.is_identity() {
                display = apply_skin_shaper(display, self.skin_shaper, subject);
            }
            if !self.color_density.is_identity() {
                display = apply_color_density(display, self.color_density);
            }
            display = color_shaping::elastic(
                display,
                &self.elastic_color,
                &self.color,
                &self.decode,
                &self.encode,
            );
            display = color_shaping::hue_shaper(display, &self.hue_shaper);
            display = color_shaping::split_tone(
                display,
                &self.split_tone,
                &self.color,
                &self.decode,
                &self.encode,
            );
            c = display.map(|v| lookup(&self.decode, v));
        }
        if self.encoded {
            c.map(|v| lookup(&self.encode, v.sqrt()))
        } else {
            c
        }
    }

    /// The saved subject mask's coverage at this source coordinate; 1 when no
    /// mask is saved, so the skin shaper covers the whole frame.
    fn skin_subject_coverage(&self, x: usize, y: usize, width: usize, height: usize) -> f32 {
        let Some(mask) = &self.skin_subject_mask else {
            return 1.0;
        };
        let mx = (x * mask.width() as usize / width.max(1)).min(mask.width() as usize - 1);
        let my = (y * mask.height() as usize / height.max(1)).min(mask.height() as usize - 1);
        f32::from(mask.get_pixel(mx as u32, my as u32)[0]) / 255.0
    }

    /// Applies the preview/export pixel adjustments and samples every saved
    /// selection at this source-image coordinate.
    pub fn apply_rgb_at(
        &self,
        rgb: [f32; 3],
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> [f32; 3] {
        let subject = self.skin_subject_coverage(x, y, width, height);
        let mut out = self.apply_rgb_without_position(rgb, subject);
        for layer in &self.background_masks {
            let mx = (x * layer.mask.width() as usize / width.max(1))
                .min(layer.mask.width() as usize - 1);
            let my = (y * layer.mask.height() as usize / height.max(1))
                .min(layer.mask.height() as usize - 1);
            let mut amount = f32::from(layer.mask.get_pixel(mx as u32, my as u32)[0]) / 255.0;
            if amount > 0.0 {
                amount *= range_coverage(
                    rgb,
                    layer.luminance_range,
                    layer.hue_range,
                    layer.luminance_softness,
                    layer.hue_softness,
                    layer.hue_min_chroma,
                );
            }
            if let Some(inpaint) = &layer.inpaint
                && amount > 0.0
                && let Some(repaired) = sample_inpaint(inpaint, x, y, width, height, self.encoded)
            {
                out = std::array::from_fn(|c| out[c] * (1.0 - amount) + repaired[c] * amount);
            }
            if layer.adjustment.iter().any(|value| *value != 0.0) {
                out = self.apply_background(out, amount, layer.adjustment);
            }
        }
        out
    }

    /// These adjustments for the GPU display pass, which applies them as
    /// [`Self::apply_rgb`] does.
    pub fn display(&self) -> spektrafilm_gpu::DisplayPost {
        spektrafilm_gpu::DisplayPost {
            luma: self.luma,
            saturation: self.saturation,
            encoded: self.encoded,
            decode: self.decode.clone(),
            encode: self.encode.clone(),
            tone: self.tone.clone(),
            skin_shaper: spektrafilm_gpu::DisplaySkinShaper {
                global_sat: self.skin_shaper.global_sat,
                global_dens: self.skin_shaper.global_dens,
                hue_rotate: self.skin_shaper.hue_rotate,
                hue_center: self.skin_shaper.hue_center,
                hue_range: self.skin_shaper.hue_range,
                sigmoid_shift: self.skin_shaper.sigmoid_shift,
                bellcurve_width: self.skin_shaper.bellcurve_width,
                phighlighter: self.skin_shaper.phighlighter,
            },
            film_compression: spektrafilm_gpu::DisplayFilmCompression {
                enabled: self.film_compression.enabled,
                impact: if self.film_compression.enabled {
                    self.film_compression.impact / 100.0
                } else {
                    0.0
                },
                white_point: self.film_compression.white_point / 100.0,
                range: self.film_compression.range / 100.0,
                color_density: self.film_compression.color_density / 100.0,
            },
            film_expand: spektrafilm_gpu::DisplayFilmExpand {
                enabled: self.film_expand.enabled,
                blacks: self.film_expand.blacks / 100.0,
                whites: self.film_expand.whites / 100.0,
                rgb_mode: self.film_expand.mode == FilmExpandMode::Rgb,
                impact: if self.film_expand.enabled {
                    self.film_expand.impact
                } else {
                    0.0
                },
            },
            elastic_color: spektrafilm_gpu::DisplayElasticColor {
                target: [
                    self.elastic_color.target_r,
                    self.elastic_color.target_g,
                    self.elastic_color.target_b,
                ],
                hue_compress: self.elastic_color.hue_compress,
                sat_compress: self.elastic_color.sat_compress,
                luma_compress: self.elastic_color.luma_compress,
                hue_range: self.elastic_color.hue_range,
                sat_range: self.elastic_color.sat_range,
                luma_range: self.elastic_color.luma_range,
                mix: self.elastic_color.mix,
            },
            hue_shaper: spektrafilm_gpu::DisplayHueShaper {
                shifts: self.hue_shaper.shifts(),
                sats: self.hue_shaper.sats(),
                densities: self.hue_shaper.densities(),
                ranges: self.hue_shaper.ranges(),
                channel_model: self.hue_shaper.channel_model,
                deep: self.hue_shaper.deep,
                protect: self.hue_shaper.protect,
                preserve_luma: self.hue_shaper.preserve_luma,
                mix: self.hue_shaper.mix,
            },
            split_tone: spektrafilm_gpu::DisplaySplitTone {
                shadow: self.split_tone.shadow(),
                mid: self.split_tone.mid(),
                highlight: self.split_tone.highlight(),
                shadow_reach: self.split_tone.shadow_reach,
                highlight_reach: self.split_tone.highlight_reach,
                shadow_knee: self.split_tone.shadow_knee,
                highlight_knee: self.split_tone.highlight_knee,
                pivot: self.split_tone.pivot,
                pivot_lock: self.split_tone.pivot_lock,
                black_guard: self.split_tone.black_guard,
                black_pivot: self.split_tone.black_pivot,
                specular_guard: self.split_tone.specular_guard,
                specular_pivot: self.split_tone.specular_pivot,
                skin_guard: self.split_tone.skin_guard,
                skin_hue: self.split_tone.skin_hue,
                skin_width: self.split_tone.skin_width,
                chroma_guard: self.split_tone.chroma_guard,
                density_lock: self.split_tone.density_lock,
                perceptual_luma: self.split_tone.perceptual_luma,
                master: self.split_tone.master,
                blend: self.split_tone.blend,
            },
            to_xyz: self.color.to_xyz,
            from_xyz: self.color.from_xyz,
            neutral_a: self.color.neutral_a,
            neutral_b: self.color.neutral_b,
            mid_encoded: self.color.mid_encoded,
        }
    }

    pub fn apply(&self, image: &mut ImageBuf) {
        let width = image.width as usize;
        let height = image.height as usize;
        image
            .data
            .par_chunks_exact_mut(3)
            .enumerate()
            .for_each(|(index, px)| {
                let out = self.apply_rgb_at(
                    [to_f32(px[0]), to_f32(px[1]), to_f32(px[2])],
                    index % width.max(1),
                    index / width.max(1),
                    width,
                    height,
                );
                px[0] = from_f32(out[0]);
                px[1] = from_f32(out[1]);
                px[2] = from_f32(out[2]);
            });
    }

    fn apply_background(&self, rgb: [f32; 3], mask: f32, adjustment: [f32; 4]) -> [f32; 3] {
        if mask <= 0.0 {
            return rgb;
        }
        let [exposure, temperature, tint, saturation] = adjustment;
        let mut linear = if self.encoded {
            rgb.map(|v| lookup(&self.decode, v))
        } else {
            rgb
        };
        let warm = temperature.clamp(-100.0, 100.0) / 100.0 * 0.18 * mask;
        let green = tint.clamp(-100.0, 100.0) / 100.0 * 0.12 * mask;
        linear[0] *= 1.0 + warm;
        linear[1] *= 1.0 + green;
        linear[2] *= 1.0 - warm;
        let y = (self.luma[0] * linear[0] + self.luma[1] * linear[1] + self.luma[2] * linear[2])
            .max(0.0);
        let sat = 1.0 + saturation.clamp(-100.0, 100.0) / 100.0 * mask;
        linear = linear.map(|channel| (y + (channel - y) * sat).max(0.0));
        let exposure = 2.0f32.powf(exposure.clamp(-5.0, 5.0) * mask);
        linear = linear.map(|channel| (channel * exposure).clamp(0.0, 1.0));
        if self.encoded {
            linear.map(|v| lookup(&self.encode, v.sqrt()))
        } else {
            linear
        }
    }

    pub fn applied(&self, image: &ImageBuf) -> ImageBuf {
        let mut image = image.clone();
        self.apply(&mut image);
        image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(f: impl FnOnce(&mut PostParams)) -> PostParams {
        let mut p = PostParams::default();
        f(&mut p);
        p
    }

    #[test]
    fn neutral_settings_keep_the_photograph() {
        let post = PostProcess::new(&PostParams::default(), true, "sRGB");
        for rgb in [
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            [0.2, 0.5, 0.9],
            [0.8, 0.1, 0.3],
        ] {
            let out = post.apply_rgb(rgb);
            for c in 0..3 {
                assert!((out[c] - rgb[c]).abs() < 2e-4, "{rgb:?} -> {out:?}");
            }
        }
    }

    #[test]
    fn partial_elastic_color_defaults_to_identity() {
        let post: PostParams = serde_json::from_str(r#"{"elastic_color": {}}"#).unwrap();
        assert!(post.is_identity());
    }

    #[test]
    fn bhs_d6_partial_sidecar_uses_identity_defaults() {
        let post: PostParams = serde_json::from_str(r#"{"bhs_d6":{"exposure":1.0}}"#).unwrap();
        assert_eq!(post.bhs_d6.working_space, "rec709");
        assert_eq!(post.bhs_d6.exposure, 1.0);
        assert!(post.bhs_d6.keep_brightness);
        assert!(!post.is_identity());
    }

    #[test]
    fn bhs_d6_one_stop_matches_rec709_dctl_reference() {
        let post = params(|p| p.bhs_d6.exposure = 1.0);
        let output = PostProcess::new(&post, true, "sRGB").apply_rgb([0.5; 3]);
        assert!(
            output
                .iter()
                .all(|value| (value - 0.826_644_1).abs() < 2e-5),
            "{output:?}"
        );
    }

    #[test]
    fn bhs_d6_matches_all_three_working_space_dctl_references() {
        let params = BhsD6Params {
            exposure: 1.0,
            ..Default::default()
        };
        for (space, expected) in [
            (BhsD6Space::Rec709, 0.649_977_1),
            (BhsD6Space::DaVinci, 0.572_842_9),
            (BhsD6Space::AcesCct, 0.557_077_6),
        ] {
            let output = bhs_d6_transform([0.5; 3], &params, space);
            assert!(
                output.iter().all(|value| (value - expected).abs() < 2e-5),
                "{space:?}: {output:?}"
            );
        }
    }

    #[test]
    fn changing_bhs_d6_working_space_alone_keeps_neutral_image_unchanged() {
        for working_space in ["rec709", "davinci_wide_gamut", "acescct"] {
            let post = params(|p| p.bhs_d6.working_space = working_space.into());
            assert!(post.is_identity());
            let output = PostProcess::new(&post, true, "Display P3").apply_rgb([0.2, 0.5, 0.8]);
            assert_eq!(output, [0.2, 0.5, 0.8]);
        }
    }

    #[test]
    fn an_unreadable_mask_layer_is_named_not_dropped() {
        let edit = params(|p| {
            p.background_masks = vec![BackgroundMaskLayer {
                id: "spot".into(),
                mask_png_base64: "not a png".into(),
                exposure_ev: 1.0,
                ..Default::default()
            }];
        });
        assert_eq!(
            edit.unreadable_mask_reason().as_deref(),
            Some("Mask layer spot could not be read.")
        );
        assert!(!edit.is_identity());
    }

    #[test]
    fn a_mask_layer_that_paints_nothing_stays_quiet() {
        let empty = params(|p| {
            p.background_masks = vec![BackgroundMaskLayer {
                exposure_ev: 1.0,
                ..Default::default()
            }];
        });
        assert!(empty.unreadable_mask_reason().is_none());
        let unused = params(|p| {
            p.background_masks = vec![BackgroundMaskLayer {
                mask_png_base64: "not a png".into(),
                ..Default::default()
            }];
        });
        assert!(unused.unreadable_mask_reason().is_none());
    }

    #[test]
    fn each_background_mask_slider_only_changes_its_own_selection() {
        let encode_mask = |pixels: Vec<u8>| {
            let mask = image::GrayImage::from_raw(2, 1, pixels).unwrap();
            let mut png = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageLuma8(mask)
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            base64::engine::general_purpose::STANDARD.encode(png.into_inner())
        };
        let edit = params(|p| {
            p.background_masks = vec![
                BackgroundMaskLayer {
                    id: "left".into(),
                    selection: "subject".into(),
                    mask_png_base64: encode_mask(vec![255, 0]),
                    exposure_ev: 1.0,
                    ..Default::default()
                },
                BackgroundMaskLayer {
                    id: "right".into(),
                    selection: "people".into(),
                    mask_png_base64: encode_mask(vec![0, 255]),
                    exposure_ev: 2.0,
                    ..Default::default()
                },
            ];
        });
        let mut image =
            ImageBuf::from_data(2, 1, vec![0.1f32; 6].into_iter().map(from_f32).collect());
        PostProcess::new(&edit, false, "sRGB").apply(&mut image);
        let values: Vec<f32> = image.data.iter().copied().map(to_f32).collect();
        assert!(
            (values[0] - 0.2).abs() < 0.002,
            "left selection: {values:?}"
        );
        assert!(
            (values[3] - 0.4).abs() < 0.002,
            "right selection: {values:?}"
        );
    }

    /// The subject mask keeps the shaper inside the subject: the same skin
    /// tone outside it is untouched.
    #[test]
    fn skin_shaper_respects_the_subject_mask() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageLuma8(image::GrayImage::from_raw(2, 1, vec![255, 0]).unwrap())
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let edit = params(|p| {
            p.skin_shaper.global_sat = 0.5;
            p.skin_subject_mask_png_base64 =
                base64::engine::general_purpose::STANDARD.encode(png.into_inner());
        });
        let skin = [0.80f32, 0.45, 0.30];
        let mut image = ImageBuf::from_data(
            2,
            1,
            [skin, skin].into_iter().flatten().map(from_f32).collect(),
        );
        PostProcess::new(&edit, false, "sRGB").apply(&mut image);
        let values: Vec<f32> = image.data.iter().copied().map(to_f32).collect();
        assert!(
            values[0..3]
                .iter()
                .zip(skin)
                .any(|(a, b)| (a - b).abs() > 0.01),
            "the subject pixel should be shaped: {values:?}"
        );
        assert!(
            values[3..6]
                .iter()
                .zip(skin)
                .all(|(a, b)| (a - b).abs() < 2e-4),
            "the pixel outside the subject should stay: {values:?}"
        );
    }

    #[test]
    fn tone_curves_rise_and_keep_their_ends() {
        for (b, c) in [
            (100.0, 0.0),
            (-100.0, 0.0),
            (0.0, 100.0),
            (0.0, -100.0),
            (60.0, -40.0),
        ] {
            let p = params(|p| {
                p.brightness = b;
                p.contrast = c;
            });
            assert!(tone(&p, 0.0).abs() < 1e-12 && (tone(&p, 1.0) - 1.0).abs() < 1e-12);
            let values: Vec<f64> = (0..=100).map(|i| tone(&p, f64::from(i) / 100.0)).collect();
            assert!(values.windows(2).all(|w| w[1] >= w[0]), "b {b} c {c}");
        }
        assert!(tone(&params(|p| p.brightness = 50.0), PIVOT) > PIVOT);
        assert!(tone(&params(|p| p.contrast = 50.0), 0.3) < 0.3);
        assert!(tone(&params(|p| p.contrast = 50.0), 0.7) > 0.7);
    }

    #[test]
    fn whites_and_blacks_move_the_end_points() {
        assert_eq!(tone(&params(|p| p.whites = 100.0), 1.0 - LEVELS_RANGE), 1.0);
        assert!(tone(&params(|p| p.whites = -100.0), 1.0) < 0.9);
        assert_eq!(tone(&params(|p| p.blacks = -100.0), LEVELS_RANGE), 0.0);
        assert!(tone(&params(|p| p.blacks = 100.0), 0.0) > 0.1);
    }

    #[test]
    fn saturation_keeps_luminance_and_greys() {
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let mono = PostProcess::new(&params(|p| p.saturation = -100.0), false, "sRGB");
        let out = mono.apply_rgb([0.6, 0.2, 0.1]);
        assert!((out[0] - out[1]).abs() < 1e-6 && (out[1] - out[2]).abs() < 1e-6);
        assert!((luma(out) - luma([0.6, 0.2, 0.1])).abs() < 1e-3);
        let vivid = PostProcess::new(&params(|p| p.saturation = 100.0), false, "sRGB");
        assert_eq!(
            vivid.apply_rgb([0.4, 0.4, 0.4]).map(|v| (v * 1e4).round()),
            [4000.0; 3]
        );
        let out = vivid.apply_rgb([0.9, 0.3, 0.1]);
        assert!(out.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!((luma(out) - luma([0.9, 0.3, 0.1])).abs() < 1e-3);
        assert!(out[0] - out[2] > 0.8);
    }

    #[test]
    fn brightening_a_bright_colour_stays_in_gamut() {
        let post = PostProcess::new(
            &params(|p| {
                p.brightness = 100.0;
                p.whites = 100.0;
            }),
            true,
            "sRGB",
        );
        let out = post.apply_rgb([1.0, 0.9, 0.2]);
        assert!(out.iter().all(|v| (0.0..=1.0).contains(v)), "{out:?}");
    }

    #[test]
    fn luminance_follows_the_output_space() {
        let prophoto = RgbColourspace::output("ProPhoto RGB").rgb_to_xyz[1].map(|v| v as f32);
        let mono = PostProcess::new(&params(|p| p.saturation = -100.0), false, "ProPhoto RGB");
        for (rgb, y) in [
            ([1.0, 0.0, 0.0], prophoto[0]),
            ([0.0, 0.0, 1.0], prophoto[2]),
        ] {
            let out = mono.apply_rgb(rgb);
            assert!(
                out.iter().all(|v| (v - y).abs() < 1e-4),
                "{rgb:?} -> {out:?}, want {y}"
            );
        }
        assert_eq!(luminance_weights("unknown"), luminance_weights("sRGB"));
    }

    /// The same settings change a colour the same way whatever space it is
    /// encoded in: adjust in sRGB, or in `ProPhoto` RGB and convert.
    #[test]
    fn adjustments_agree_across_output_spaces() {
        use crate::stages::scanning::convert_output;
        // Tone only: a saturation boost stops at each space's own gamut
        // boundary, which is the point of a wider output space.
        let edit = params(|p| {
            p.brightness = 30.0;
            p.contrast = 25.0;
            p.whites = -10.0;
        });
        let colours = [
            [0.8f32, 0.3, 0.2],
            [0.2, 0.5, 0.7],
            [0.46, 0.46, 0.46],
            [0.9, 0.85, 0.1],
            [0.05, 0.04, 0.03],
        ];
        let srgb = ImageBuf::from_data(
            5,
            1,
            colours.iter().flatten().map(|&v| from_f32(v)).collect(),
        );
        let mut prophoto = srgb.clone();
        convert_output(&mut prophoto, "sRGB", "ProPhoto RGB", true);
        let a = PostProcess::new(&edit, true, "sRGB").applied(&srgb);
        let mut b = PostProcess::new(&edit, true, "ProPhoto RGB").applied(&prophoto);
        convert_output(&mut b, "ProPhoto RGB", "sRGB", true);
        for (x, y) in a.data.iter().zip(&b.data) {
            // f32 tables and arithmetic, and two conversions.
            assert!(
                (to_f32(*x) - to_f32(*y)).abs() < 2e-3,
                "{:?} vs {:?}",
                a.data,
                b.data
            );
        }
    }
}
