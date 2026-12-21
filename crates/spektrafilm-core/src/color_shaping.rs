//! Display-referred colour shaping for Negs output.
//!
//! These run on the encoded display values the post stage already uses, so
//! their hue angles match the picture and the colour picker:
//!
//! * **Elastic Colour** — `maxlainz/elastic-color-compressor` (GPL-3.0-or-later,
//!   Copyright (C) 2026 Max Lainz). Pulls hues, saturation and lightness near a
//!   target colour toward it with smooth, strictly monotonic curves. Only the
//!   "None — node code values" pipeline is ported: in Negs the target is the
//!   colour as the chosen output space delivers it, and the ACES 2.0 inverse
//!   output transform has no counterpart here.
//! * **Hue Shaper** — `hayaksirehberi/Derin` (MIT, Mustafa Ekinci). Six hue
//!   anchors with per-anchor shift, saturation and dye-style density, on
//!   C2-continuous windows that tile the hue circle.
//! * **Split Tone** — `hayaksirehberi/Viraj` (MIT, Mustafa Ekinci). Per-channel
//!   shadow/midtone/highlight offsets whose zone weights sum to one and whose
//!   curves cross at middle grey under Pivot Lock. The camera-space switching
//!   and response-curve overlay are not ported: Negs knows its output space, and
//!   inspector is not an external transform host.
//!
//! All three are per-pixel closed-form math with no state, so the CPU and the
//! wgpu display pass evaluate the same expressions.

use serde::{Deserialize, Serialize};
use spektrafilm_math::colorspace::RgbColourspace;

// ------------------------------------------------------------------ parameters

/// Elastic Color Compressor, "None — node code values" pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElasticColorParams {
    /// Target colour as encoded display values, 0..1.
    #[serde(default = "elastic_target_r")]
    pub target_r: f32,
    #[serde(default = "elastic_target_g")]
    pub target_g: f32,
    #[serde(default = "elastic_target_b")]
    pub target_b: f32,
    /// 0..0.99; 1 would collapse the curve to a step.
    #[serde(default = "elastic_hue_default")]
    pub hue_compress: f32,
    #[serde(default = "elastic_sat_default")]
    pub sat_compress: f32,
    /// Zero by default: lightness is usually left where the film put it.
    #[serde(default)]
    pub luma_compress: f32,
    #[serde(default = "elastic_hue_range_default")]
    pub hue_range: f32,
    #[serde(default = "elastic_sat_range_default")]
    pub sat_range: f32,
    #[serde(default = "elastic_luma_range_default")]
    pub luma_range: f32,
    #[serde(default)]
    pub mix: f32,
}

fn elastic_target_r() -> f32 {
    0.0
}
fn elastic_target_g() -> f32 {
    0.188_235_3
}
fn elastic_target_b() -> f32 {
    0.529_411_8
}
fn elastic_hue_default() -> f32 {
    0.5
}
fn elastic_sat_default() -> f32 {
    0.3
}
fn elastic_hue_range_default() -> f32 {
    25.0
}
fn elastic_sat_range_default() -> f32 {
    0.7
}
fn elastic_luma_range_default() -> f32 {
    0.25
}
fn one() -> f32 {
    1.0
}

impl Default for ElasticColorParams {
    fn default() -> Self {
        Self {
            target_r: elastic_target_r(),
            target_g: elastic_target_g(),
            target_b: elastic_target_b(),
            hue_compress: elastic_hue_default(),
            sat_compress: elastic_sat_default(),
            luma_compress: 0.0,
            hue_range: elastic_hue_range_default(),
            sat_range: elastic_sat_range_default(),
            luma_range: elastic_luma_range_default(),
            // Off until chosen; tool amounts stay for its controls.
            mix: 0.0,
        }
    }
}

impl ElasticColorParams {
    pub fn is_identity(&self) -> bool {
        self.mix <= 0.0
            || (self.hue_compress <= 0.0 && self.sat_compress <= 0.0 && self.luma_compress <= 0.0)
    }
}

/// Derin: six hue anchors, each with its own window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HueShaperParams {
    #[serde(default)]
    pub shift_red: f32,
    #[serde(default)]
    pub shift_yellow: f32,
    #[serde(default)]
    pub shift_green: f32,
    #[serde(default)]
    pub shift_cyan: f32,
    #[serde(default)]
    pub shift_blue: f32,
    #[serde(default)]
    pub shift_magenta: f32,
    #[serde(default)]
    pub sat_red: f32,
    #[serde(default)]
    pub sat_yellow: f32,
    #[serde(default)]
    pub sat_green: f32,
    #[serde(default)]
    pub sat_cyan: f32,
    #[serde(default)]
    pub sat_blue: f32,
    #[serde(default)]
    pub sat_magenta: f32,
    #[serde(default)]
    pub density_red: f32,
    #[serde(default)]
    pub density_yellow: f32,
    #[serde(default)]
    pub density_green: f32,
    #[serde(default)]
    pub density_cyan: f32,
    #[serde(default)]
    pub density_blue: f32,
    #[serde(default)]
    pub density_magenta: f32,
    #[serde(default = "derin_range")]
    pub range_red: f32,
    #[serde(default = "derin_range")]
    pub range_yellow: f32,
    #[serde(default = "derin_range")]
    pub range_green: f32,
    #[serde(default = "derin_range")]
    pub range_cyan: f32,
    #[serde(default = "derin_range")]
    pub range_blue: f32,
    #[serde(default = "derin_range")]
    pub range_magenta: f32,
    /// Hexagonal channel model instead of the rotation about the neutral axis.
    #[serde(default)]
    pub channel_model: bool,
    /// 0..1; excludes highlights from saturation and density.
    #[serde(default)]
    pub deep: f32,
    /// Chroma below this is neutral and shielded from density.
    #[serde(default = "derin_protect")]
    pub protect: f32,
    #[serde(default)]
    pub preserve_luma: bool,
    #[serde(default = "one")]
    pub mix: f32,
}

fn derin_range() -> f32 {
    60.0
}
fn derin_protect() -> f32 {
    0.02
}

impl Default for HueShaperParams {
    fn default() -> Self {
        Self {
            shift_red: 0.0,
            shift_yellow: 0.0,
            shift_green: 0.0,
            shift_cyan: 0.0,
            shift_blue: 0.0,
            shift_magenta: 0.0,
            sat_red: 0.0,
            sat_yellow: 0.0,
            sat_green: 0.0,
            sat_cyan: 0.0,
            sat_blue: 0.0,
            sat_magenta: 0.0,
            density_red: 0.0,
            density_yellow: 0.0,
            density_green: 0.0,
            density_cyan: 0.0,
            density_blue: 0.0,
            density_magenta: 0.0,
            range_red: derin_range(),
            range_yellow: derin_range(),
            range_green: derin_range(),
            range_cyan: derin_range(),
            range_blue: derin_range(),
            range_magenta: derin_range(),
            channel_model: false,
            deep: 0.0,
            protect: derin_protect(),
            preserve_luma: false,
            mix: 1.0,
        }
    }
}

impl HueShaperParams {
    pub fn is_identity(&self) -> bool {
        self.mix <= 0.0
            || (self.shift_red == 0.0
                && self.shift_yellow == 0.0
                && self.shift_green == 0.0
                && self.shift_cyan == 0.0
                && self.shift_blue == 0.0
                && self.shift_magenta == 0.0
                && self.sat_red == 0.0
                && self.sat_yellow == 0.0
                && self.sat_green == 0.0
                && self.sat_cyan == 0.0
                && self.sat_blue == 0.0
                && self.sat_magenta == 0.0
                && self.density_red == 0.0
                && self.density_yellow == 0.0
                && self.density_green == 0.0
                && self.density_cyan == 0.0
                && self.density_blue == 0.0
                && self.density_magenta == 0.0)
    }

    pub fn shifts(&self) -> [f32; 6] {
        [
            self.shift_red,
            self.shift_yellow,
            self.shift_green,
            self.shift_cyan,
            self.shift_blue,
            self.shift_magenta,
        ]
    }

    pub fn sats(&self) -> [f32; 6] {
        [
            self.sat_red,
            self.sat_yellow,
            self.sat_green,
            self.sat_cyan,
            self.sat_blue,
            self.sat_magenta,
        ]
    }

    pub fn densities(&self) -> [f32; 6] {
        [
            self.density_red,
            self.density_yellow,
            self.density_green,
            self.density_cyan,
            self.density_blue,
            self.density_magenta,
        ]
    }

    pub fn ranges(&self) -> [f32; 6] {
        [
            self.range_red,
            self.range_yellow,
            self.range_green,
            self.range_cyan,
            self.range_blue,
            self.range_magenta,
        ]
    }
}

/// Viraj: nine per-channel offsets across three tone zones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplitToneParams {
    #[serde(default)]
    pub shadow_r: f32,
    #[serde(default)]
    pub shadow_g: f32,
    #[serde(default)]
    pub shadow_b: f32,
    #[serde(default)]
    pub mid_r: f32,
    #[serde(default)]
    pub mid_g: f32,
    #[serde(default)]
    pub mid_b: f32,
    #[serde(default)]
    pub highlight_r: f32,
    #[serde(default)]
    pub highlight_g: f32,
    #[serde(default)]
    pub highlight_b: f32,
    #[serde(default = "split_reach")]
    pub shadow_reach: f32,
    #[serde(default = "split_reach")]
    pub highlight_reach: f32,
    #[serde(default)]
    pub shadow_knee: f32,
    #[serde(default)]
    pub highlight_knee: f32,
    #[serde(default = "split_pivot")]
    pub pivot: f32,
    #[serde(default = "yes")]
    pub pivot_lock: bool,
    #[serde(default = "split_black_guard")]
    pub black_guard: f32,
    #[serde(default = "split_black_pivot")]
    pub black_pivot: f32,
    #[serde(default = "split_specular_guard")]
    pub specular_guard: f32,
    #[serde(default = "split_specular_pivot")]
    pub specular_pivot: f32,
    #[serde(default)]
    pub skin_guard: f32,
    #[serde(default = "split_skin_hue")]
    pub skin_hue: f32,
    #[serde(default = "split_skin_width")]
    pub skin_width: f32,
    #[serde(default)]
    pub chroma_guard: f32,
    #[serde(default)]
    pub density_lock: f32,
    /// All three channels driven by a shared Oklab lightness position.
    #[serde(default)]
    pub perceptual_luma: bool,
    #[serde(default = "one")]
    pub master: f32,
    #[serde(default = "one")]
    pub blend: f32,
}

fn split_reach() -> f32 {
    0.55
}
fn split_pivot() -> f32 {
    0.5
}
fn yes() -> bool {
    true
}
fn split_black_guard() -> f32 {
    0.55
}
fn split_black_pivot() -> f32 {
    0.06
}
fn split_specular_guard() -> f32 {
    0.25
}
fn split_specular_pivot() -> f32 {
    0.90
}
fn split_skin_hue() -> f32 {
    51.0
}
fn split_skin_width() -> f32 {
    24.0
}

impl Default for SplitToneParams {
    fn default() -> Self {
        Self {
            shadow_r: 0.0,
            shadow_g: 0.0,
            shadow_b: 0.0,
            mid_r: 0.0,
            mid_g: 0.0,
            mid_b: 0.0,
            highlight_r: 0.0,
            highlight_g: 0.0,
            highlight_b: 0.0,
            shadow_reach: split_reach(),
            highlight_reach: split_reach(),
            shadow_knee: 0.0,
            highlight_knee: 0.0,
            pivot: split_pivot(),
            pivot_lock: true,
            black_guard: split_black_guard(),
            black_pivot: split_black_pivot(),
            specular_guard: split_specular_guard(),
            specular_pivot: split_specular_pivot(),
            skin_guard: 0.0,
            skin_hue: split_skin_hue(),
            skin_width: split_skin_width(),
            chroma_guard: 0.0,
            density_lock: 0.0,
            perceptual_luma: false,
            master: 1.0,
            blend: 1.0,
        }
    }
}

impl SplitToneParams {
    pub fn is_identity(&self) -> bool {
        self.blend <= 0.0
            || self.master == 0.0
            || (self.shadow_r == 0.0
                && self.shadow_g == 0.0
                && self.shadow_b == 0.0
                && self.mid_r == 0.0
                && self.mid_g == 0.0
                && self.mid_b == 0.0
                && self.highlight_r == 0.0
                && self.highlight_g == 0.0
                && self.highlight_b == 0.0)
    }

    pub fn shadow(&self) -> [f32; 3] {
        [self.shadow_r, self.shadow_g, self.shadow_b]
    }

    pub fn mid(&self) -> [f32; 3] {
        [self.mid_r, self.mid_g, self.mid_b]
    }

    pub fn highlight(&self) -> [f32; 3] {
        [self.highlight_r, self.highlight_g, self.highlight_b]
    }
}

// ------------------------------------------------------------------- colour data

/// The output space's RGB ↔ XYZ matrices and the neutral axis in Oklab, so
/// greys have exactly zero chroma in every output space.
#[derive(Debug, Clone, Copy)]
pub struct ColorContext {
    pub to_xyz: [[f32; 3]; 3],
    pub from_xyz: [[f32; 3]; 3],
    /// `a` and `b` per unit of Oklab lightness on the grey axis.
    pub neutral_a: f32,
    pub neutral_b: f32,
    /// 18% grey on the output space's own curve.
    pub mid_encoded: f32,
}

impl ColorContext {
    pub fn new(space: &'static RgbColourspace, mid_encoded: f32) -> Self {
        let to_xyz = space.rgb_to_xyz.map(|row| row.map(|v| v as f32));
        let from_xyz = space.xyz_to_rgb.map(|row| row.map(|v| v as f32));
        let lab = oklab_from_linear([1.0; 3], &to_xyz);
        let lightness = lab[0].max(1e-6);
        Self {
            to_xyz,
            from_xyz,
            neutral_a: lab[1] / lightness,
            neutral_b: lab[2] / lightness,
            mid_encoded,
        }
    }
}

/// Ottosson's Oklab matrices, as `gamut_compression.rs` stores them.
const M1_XYZ_TO_LMS: [[f32; 3]; 3] = [
    [0.818_933, 0.361_866_74, -0.128_859_71],
    [0.032_984_543, 0.929_311_9, 0.036_145_64],
    [0.048_200_3, 0.264_366_27, 0.633_851_7],
];
const M1_LMS_TO_XYZ: [[f32; 3]; 3] = [
    [1.227_014, -0.557_8, 0.281_256_14],
    [-0.040_580_18, 1.112_256_9, -0.071_676_68],
    [-0.076_381_28, -0.421_481_98, 1.586_163_2],
];
const M2_LMS_TO_LAB: [[f32; 3]; 3] = [
    [0.210_454_26, 0.793_617_8, -0.004_072_047],
    [1.977_998_5, -2.428_592_2, 0.450_593_7],
    [0.025_904_037, 0.782_771_77, -0.808_675_77],
];
const M2_LAB_TO_LMS: [[f32; 3]; 3] = [
    [1.0, 0.396_337_8, 0.215_803_76],
    [1.0, -0.105_561_35, -0.063_854_17],
    [1.0, -0.089_484_18, -1.291_485_5],
];

fn mat3(matrix: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| matrix[i][0] * v[0] + matrix[i][1] * v[1] + matrix[i][2] * v[2])
}

fn cbrt(x: f32) -> f32 {
    x.abs().cbrt().copysign(x)
}

fn oklab_from_linear(rgb: [f32; 3], to_xyz: &[[f32; 3]; 3]) -> [f32; 3] {
    let xyz = mat3(to_xyz, rgb);
    let lms = mat3(&M1_XYZ_TO_LMS, xyz);
    mat3(&M2_LMS_TO_LAB, [cbrt(lms[0]), cbrt(lms[1]), cbrt(lms[2])])
}

fn linear_from_oklab(lab: [f32; 3], from_xyz: &[[f32; 3]; 3]) -> [f32; 3] {
    let lms = mat3(&M2_LAB_TO_LMS, lab);
    let xyz = mat3(
        &M1_LMS_TO_XYZ,
        [
            lms[0] * lms[0] * lms[0],
            lms[1] * lms[1] * lms[1],
            lms[2] * lms[2] * lms[2],
        ],
    );
    mat3(from_xyz, xyz)
}

/// Linear interpolation in a table sampled on `[0, 1]`, as `post::lookup`.
fn lookup(table: &[f32], x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0) * (table.len() - 1) as f32;
    let i = (t as usize).min(table.len() - 2);
    let f = t - i as f32;
    table[i] + (table[i + 1] - table[i]) * f
}

fn decode_value(decode: &[f32], v: f32) -> f32 {
    lookup(decode, v)
}

/// The encode table is sampled on √x, as `PostProcess` builds it.
fn encode_value(encode: &[f32], x: f32) -> f32 {
    lookup(encode, x.max(0.0).sqrt())
}

// ------------------------------------------------------------------ elastic pull

fn wrap_pi(d: f32) -> f32 {
    d - std::f32::consts::TAU * (d / std::f32::consts::TAU).round()
}

fn k_hue(d: f32, w: f32) -> f32 {
    ((d.cos() - 1.0) / (w * w)).exp()
}

fn k_gauss(x: f32) -> f32 {
    (-0.5 * x * x).exp()
}

/// Colours near `params.target` are pulled toward it. Every step changes one
/// Oklab coordinate with a curve whose slope stays at least `1 - strength`, and
/// weights read only the coordinates that step does not change, so neighbouring
/// colours never swap order. The result is applied as a code-value delta, so an
/// untouched pixel comes back bit-exact.
pub fn elastic(
    rgb: [f32; 3],
    params: &ElasticColorParams,
    ctx: &ColorContext,
    decode: &[f32],
    encode: &[f32],
) -> [f32; 3] {
    if params.is_identity() {
        return rgb;
    }
    let mix = params.mix.clamp(0.0, 1.0);

    let target_linear = [
        decode_value(decode, params.target_r.clamp(0.0, 1.0)),
        decode_value(decode, params.target_g.clamp(0.0, 1.0)),
        decode_value(decode, params.target_b.clamp(0.0, 1.0)),
    ];
    let target_lab = oklab_from_linear(target_linear, &ctx.to_xyz);
    let t_l = target_lab[0];
    let t_a = target_lab[1] - t_l * ctx.neutral_a;
    let t_b = target_lab[2] - t_l * ctx.neutral_b;
    let t_chroma = (t_a * t_a + t_b * t_b).sqrt();
    let t_hue = if t_chroma > 0.0 { t_b.atan2(t_a) } else { 0.0 };
    // A grey target has no hue; fade hue selectivity out smoothly.
    let t_c = t_chroma.max(0.005);
    let f_hue = t_chroma * t_chroma / (t_chroma * t_chroma + 0.000_004);
    let t_relative = t_c / t_l.max(0.01);

    let s_hue = params.hue_compress.clamp(0.0, 0.99) * f_hue * mix;
    let s_sat = params.sat_compress.clamp(0.0, 0.99) * mix;
    let s_luma = params.luma_compress.clamp(0.0, 0.99) * mix;
    let w_hue = params.hue_range.clamp(3.0, 120.0) * std::f32::consts::PI / 180.0;
    let w_sat = params.sat_range.max(0.01);
    let w_luma = params.luma_range.max(0.001);

    let linear = rgb.map(|v| decode_value(decode, v));
    let lab = oklab_from_linear(linear, &ctx.to_xyz);
    let l = lab[0];
    let a = lab[1] - l * ctx.neutral_a;
    let b = lab[2] - l * ctx.neutral_b;
    let chroma = (a * a + b * b).sqrt();
    let hue = if chroma > 0.0 { b.atan2(a) } else { 0.0 };

    let l_floor = l.max(0.01);
    let ratio = chroma / l_floor;
    let u = ((ratio.max(1e-12) / t_relative).ln()) / w_sat;
    let grey_guard = ratio * ratio / (ratio * ratio + 1e-6);

    let d0 = wrap_pi(hue - t_hue);
    let hue_kernel = 1.0 - f_hue * (1.0 - k_hue(d0, w_hue));

    let x_luma = (l - t_l) / w_luma;
    let d_luma =
        -s_luma * grey_guard * hue_kernel * k_gauss(u) * (x_luma * k_gauss(x_luma)) * w_luma;
    let d_hue = -s_hue * grey_guard * k_gauss(u) * d0.sin() * k_hue(d0, w_hue);
    let hue_kernel_after = 1.0 - f_hue * (1.0 - k_hue(d0 + d_hue, w_hue));
    let d_u = -s_sat * hue_kernel_after * u * k_gauss(u);

    let new_l = (l + d_luma).max(0.0);
    let new_hue = hue + d_hue;
    let new_ratio = ratio * (d_u * w_sat).exp();
    let new_chroma = (new_ratio * new_l.max(0.01)).max(0.0);
    let out_lab = [
        new_l,
        new_chroma * new_hue.cos() + new_l * ctx.neutral_a,
        new_chroma * new_hue.sin() + new_l * ctx.neutral_b,
    ];
    let out_linear = linear_from_oklab(out_lab, &ctx.from_xyz);

    // Delta in code values: the untouched pixel keeps the input's own rounding.
    std::array::from_fn(|i| {
        let out = encode_value(encode, out_linear[i]);
        (rgb[i] + (out - encode_value(encode, linear[i]))).clamp(0.0, 1.0)
    })
}

// ----------------------------------------------------------------- hue shaper

const DERIN_LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
const DERIN_EPS: f32 = 1e-7;

fn smootherstep(e0: f32, e1: f32, x: f32) -> f32 {
    if e1 - e0 < DERIN_EPS {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn derin_falloff(distance: f32, range: f32) -> f32 {
    if range < DERIN_EPS {
        return 0.0;
    }
    1.0 - smootherstep(0.0, range, distance)
}

fn angular_distance(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    if d > 180.0 { 360.0 - d } else { d }
}

fn derin_luma(c: [f32; 3]) -> f32 {
    c[0] * DERIN_LUMA[0] + c[1] * DERIN_LUMA[1] + c[2] * DERIN_LUMA[2]
}

fn hue_hex(c: [f32; 3]) -> f32 {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    let chroma = max - min;
    if chroma < DERIN_EPS {
        return 0.0;
    }
    let mut h = if max == c[0] {
        (c[1] - c[2]) / chroma
    } else if max == c[1] {
        2.0 + (c[2] - c[0]) / chroma
    } else {
        4.0 + (c[0] - c[1]) / chroma
    };
    h *= 60.0;
    if h < 0.0 {
        h += 360.0;
    }
    h
}

fn rotate_achromatic(c: [f32; 3], degrees: f32) -> [f32; 3] {
    let t = degrees * std::f32::consts::PI / 180.0;
    let cs = t.cos();
    let sn = t.sin() / 3.0_f32.sqrt();
    let k = (1.0 - cs) * (c[0] + c[1] + c[2]) / 3.0;
    [
        c[0] * cs + sn * (c[2] - c[1]) + k,
        c[1] * cs + sn * (c[0] - c[2]) + k,
        c[2] * cs + sn * (c[1] - c[0]) + k,
    ]
}

fn set_hue_hex(c: [f32; 3], hue_degrees: f32) -> [f32; 3] {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    let chroma = max - min;
    if chroma < DERIN_EPS {
        return c;
    }
    let h = hue_degrees.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - ((h % 2.0) - 1.0).abs());
    let sector = h.floor() as i32;
    let rgb = match sector {
        0 => [chroma, x, 0.0],
        1 => [x, chroma, 0.0],
        2 => [0.0, chroma, x],
        3 => [0.0, x, chroma],
        4 => [x, 0.0, chroma],
        _ => [chroma, 0.0, x],
    };
    [rgb[0] + min, rgb[1] + min, rgb[2] + min]
}

fn scale_chroma(c: [f32; 3], s: f32, preserve_luma: bool) -> [f32; 3] {
    let pivot = if preserve_luma {
        derin_luma(c)
    } else {
        (c[0] + c[1] + c[2]) / 3.0
    };
    [
        pivot + (c[0] - pivot) * s,
        pivot + (c[1] - pivot) * s,
        pivot + (c[2] - pivot) * s,
    ]
}

/// Offset in code values: the post stage is a display space, never scene linear.
fn match_luma(c: [f32; 3], target: f32) -> [f32; 3] {
    let offset = target - derin_luma(c);
    [c[0] + offset, c[1] + offset, c[2] + offset]
}

/// Per-anchor influence weights for `hue`, in degrees. At range 60 the six
/// weights sum to exactly one at every hue.
pub fn hue_weights(hue: f32, ranges: [f32; 6]) -> [f32; 6] {
    std::array::from_fn(|i| derin_falloff(angular_distance(hue, 60.0 * i as f32), ranges[i]))
}

/// Derin, on display code values.
pub fn hue_shaper(rgb: [f32; 3], params: &HueShaperParams) -> [f32; 3] {
    if params.is_identity() {
        return rgb;
    }
    let shifts = params.shifts();
    let sats = params.sats();
    let densities = params.densities();
    let ranges = params.ranges();

    let hue = hue_hex(rgb);
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let chroma = max - min;

    let weights = hue_weights(hue, ranges);
    let sum: f32 = weights.iter().sum();
    let normalise = if sum > 1.0 { 1.0 / sum } else { 1.0 };

    let mut d_hue = 0.0;
    let mut d_sat = 0.0;
    let mut d_density = 0.0;
    for i in 0..6 {
        let w = weights[i] * normalise;
        d_hue += w * shifts[i];
        d_sat += w * sats[i];
        d_density += w * densities[i];
    }

    let tone = derin_luma(rgb);
    let deep = params.deep.clamp(0.0, 1.0);
    let deep_mask = 1.0
        - smootherstep(
            1.20 + (0.32 - 1.20) * deep,
            1.60 + (0.72 - 1.60) * deep,
            tone,
        );
    let neutral_mask = if params.protect < DERIN_EPS {
        1.0
    } else {
        smootherstep(0.0, params.protect, chroma)
    };

    let y0 = derin_luma(rgb);
    let mut out = rgb;

    if d_hue.abs() > 1e-6 {
        out = if params.channel_model {
            set_hue_hex(out, hue + d_hue)
        } else {
            rotate_achromatic(out, d_hue)
        };
        if params.preserve_luma {
            out = match_luma(out, y0);
        }
    }

    let saturation = 1.0 + d_sat * deep_mask;
    if (saturation - 1.0).abs() > 1e-6 {
        out = scale_chroma(out, saturation.max(0.0), params.preserve_luma);
    }

    let amount = d_density * deep_mask * neutral_mask;
    if amount.abs() > 1e-6 {
        let max = out[0].max(out[1]).max(out[2]);
        let k = (1.0 + amount * 0.50).max(0.0);
        out = [
            max - (max - out[0]) * k,
            max - (max - out[1]) * k,
            max - (max - out[2]) * k,
        ];
        let offset = -amount * 0.07;
        out = [out[0] + offset, out[1] + offset, out[2] + offset];
    }

    let mix = params.mix.clamp(0.0, 1.0);
    std::array::from_fn(|i| (rgb[i] + (out[i] - rgb[i]) * mix).clamp(0.0, 1.0))
}

// ------------------------------------------------------------------ split tone

const KNEE_BASE: f32 = 0.30;

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 18% grey sits at 0.5 on the axis, whatever the output space's curve.
fn axis_position(v: f32, mid: f32) -> f32 {
    if v < mid {
        0.5 * v / mid.max(1e-6)
    } else {
        0.5 + 0.5 * (v - mid) / (1.0 - mid).max(1e-6)
    }
}

fn zone_weights(pos: f32, lo_a: f32, lo_b: f32, hi_a: f32, hi_b: f32) -> [f32; 3] {
    let mut w_lo = 1.0 - smoothstep(lo_a, lo_b, pos);
    let mut w_hi = smoothstep(hi_a, hi_b, pos);
    let scale = (w_lo + w_hi).max(1.0);
    w_lo /= scale;
    w_hi /= scale;
    [w_lo, (1.0 - w_lo - w_hi).max(0.0), w_hi]
}

fn tone_guard(
    pos: f32,
    black_guard: f32,
    black_pivot: f32,
    spec_guard: f32,
    spec_pivot: f32,
) -> f32 {
    let black = 1.0 - black_guard * (1.0 - smoothstep(0.0, black_pivot.max(1e-4), pos));
    black * (1.0 - spec_guard * smoothstep(spec_pivot, 1.0, pos))
}

fn apply_split(
    value: [f32; 3],
    pos: [f32; 3],
    edges: [f32; 4],
    offsets: ([f32; 3], [f32; 3], [f32; 3]),
    amount: f32,
) -> [f32; 3] {
    let [lo_a, lo_b, hi_a, hi_b] = edges;
    let (lo, mid, hi) = offsets;
    std::array::from_fn(|c| {
        let z = zone_weights(pos[c], lo_a, lo_b, hi_a, hi_b);
        value[c] + (lo[c] * z[0] + mid[c] * z[1] + hi[c] * z[2]) * amount
    })
}

/// Viraj, on display code values. Per-channel offsets cross at middle grey
/// when Pivot Lock is on, and the whole change fades out at black, at white,
/// and on already-saturated colour and skin.
pub fn split_tone(
    rgb: [f32; 3],
    params: &SplitToneParams,
    ctx: &ColorContext,
    decode: &[f32],
    encode: &[f32],
) -> [f32; 3] {
    if params.is_identity() {
        return rgb;
    }
    let mid = ctx.mid_encoded;

    let pivot = params.pivot.clamp(0.15, 0.85);
    let centre_lo = pivot * params.shadow_reach.clamp(0.0, 1.0);
    let centre_hi = 1.0 - (1.0 - pivot) * params.highlight_reach.clamp(0.0, 1.0);
    let knee_lo = KNEE_BASE * (-1.5 * params.shadow_knee.clamp(-1.0, 1.0)).exp2();
    let knee_hi = KNEE_BASE * (-1.5 * params.highlight_knee.clamp(-1.0, 1.0)).exp2();

    let mut lo_b = centre_lo + knee_lo;
    let mut hi_a = centre_hi - knee_hi;
    if params.pivot_lock {
        lo_b = lo_b.min(pivot);
        hi_a = hi_a.max(pivot);
    }
    let lo_a = (centre_lo - knee_lo).min(lo_b - 0.005);
    let hi_b = (centre_hi + knee_hi).max(hi_a + 0.005);
    let edges = [lo_a, lo_b, hi_a, hi_b];

    let linear = rgb.map(|v| decode_value(decode, v));
    let lab = oklab_from_linear(linear, &ctx.to_xyz);
    let l0 = lab[0];
    let a0 = lab[1];
    let b0 = lab[2];
    let chroma0 = (a0 * a0 + b0 * b0).sqrt();

    let pos_l = axis_position(encode_value(encode, l0.max(0.0).powi(3)), mid);

    let pos = if params.perceptual_luma {
        [pos_l; 3]
    } else {
        rgb.map(|v| axis_position(v, mid))
    };

    let mut guard = tone_guard(
        pos_l,
        params.black_guard.clamp(0.0, 1.0),
        params.black_pivot.clamp(0.0, 0.35),
        params.specular_guard.clamp(0.0, 1.0),
        params.specular_pivot.clamp(0.6, 1.0),
    );
    guard *= 1.0 - params.chroma_guard.clamp(0.0, 1.0) * smoothstep(0.09, 0.24, chroma0);
    if params.skin_guard > 0.0 && chroma0 > 1e-5 {
        let mut hue = b0.atan2(a0).to_degrees();
        if hue < 0.0 {
            hue += 360.0;
        }
        let mut dh = (hue - params.skin_hue.clamp(20.0, 90.0)).abs();
        if dh > 180.0 {
            dh = 360.0 - dh;
        }
        let width = params.skin_width.clamp(5.0, 60.0).max(1e-2);
        let weight = (-(dh * dh) / (width * width)).exp();
        let chroma_window =
            smoothstep(0.012, 0.045, chroma0) * (1.0 - smoothstep(0.10, 0.20, chroma0));
        guard *= 1.0 - params.skin_guard.clamp(0.0, 1.0) * weight * chroma_window;
    }

    let amount = params.master.clamp(0.0, 2.0) * 0.10 * guard;
    let split = apply_split(
        rgb,
        pos,
        edges,
        (params.shadow(), params.mid(), params.highlight()),
        amount,
    );
    let mut out_linear = split.map(|v| decode_value(decode, v));

    if params.density_lock > 0.0 {
        let mut lab = oklab_from_linear(out_linear, &ctx.to_xyz);
        lab[0] += (l0 - lab[0]) * params.density_lock.clamp(0.0, 1.0);
        out_linear = linear_from_oklab(lab, &ctx.from_xyz);
    }

    // Gamut solve: drop chroma until the pixel is representable, but only when
    // a neutral version would be. The floor tracks the source, so footage that
    // arrived slightly negative is not silently "corrected".
    let floor = linear[0].min(linear[1]).min(linear[2]).min(0.0) - 1e-5;
    if out_linear[0].min(out_linear[1]).min(out_linear[2]) < floor {
        let lab = oklab_from_linear(out_linear, &ctx.to_xyz);
        let neutral = linear_from_oklab([lab[0], 0.0, 0.0], &ctx.from_xyz);
        if neutral[0].min(neutral[1]).min(neutral[2]) >= floor {
            let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
            for _ in 0..5 {
                let m = f32::midpoint(lo, hi);
                let trial = linear_from_oklab([lab[0], lab[1] * m, lab[2] * m], &ctx.from_xyz);
                if trial[0].min(trial[1]).min(trial[2]) < floor {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            out_linear = linear_from_oklab([lab[0], lab[1] * lo, lab[2] * lo], &ctx.from_xyz);
        }
    }

    let blend = params.blend.clamp(0.0, 1.0);
    std::array::from_fn(|i| {
        let out = encode_value(encode, out_linear[i]);
        (rgb[i] + (out - rgb[i]) * blend).clamp(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// sRGB tables in the shape `PostProcess` builds.
    fn tables() -> (Vec<f32>, Vec<f32>) {
        let n = 4096;
        let decode = (0..n)
            .map(|i| {
                let v = i as f32 / (n - 1) as f32;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            })
            .collect();
        let encode = (0..n)
            .map(|i| {
                let s = i as f32 / (n - 1) as f32;
                let x = s * s;
                if x <= 0.003_130_8 {
                    12.92 * x
                } else {
                    1.055 * x.powf(1.0 / 2.4) - 0.055
                }
            })
            .collect();
        (decode, encode)
    }

    fn context() -> ColorContext {
        let (_, encode) = tables();
        let space = spektrafilm_math::colorspace::RgbColourspace::output("sRGB");
        ColorContext::new(space, encode_value(&encode, 0.18))
    }

    #[test]
    fn elastic_is_exactly_identity_at_zero_compress() {
        let (decode, encode) = tables();
        let ctx = context();
        let params = ElasticColorParams {
            hue_compress: 0.0,
            sat_compress: 0.0,
            ..Default::default()
        };
        let rgb = [0.42, 0.21, 0.63];
        assert_eq!(elastic(rgb, &params, &ctx, &decode, &encode), rgb);
    }

    #[test]
    fn elastic_leaves_greys_alone() {
        let (decode, encode) = tables();
        let ctx = context();
        let params = ElasticColorParams {
            mix: 1.0,
            ..Default::default()
        };
        for grey in [0.1, 0.35, 0.6, 0.85] {
            let out = elastic([grey; 3], &params, &ctx, &decode, &encode);
            for c in out {
                assert!((c - grey).abs() < 1e-4, "{grey} -> {out:?}");
            }
        }
    }

    #[test]
    fn hue_shaper_windows_tile_the_circle() {
        let ranges = [60.0; 6];
        for i in 0..=3600 {
            let hue = i as f32 * 0.1;
            let sum: f32 = hue_weights(hue, ranges).iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "hue {hue}: {sum}");
        }
    }

    #[test]
    fn hue_shaper_keeps_neutrals() {
        let params = HueShaperParams {
            sat_red: 1.0,
            density_red: 1.0,
            shift_red: 30.0,
            ..Default::default()
        };
        for grey in [0.0, 0.2, 0.5, 0.85, 1.0] {
            let out = hue_shaper([grey; 3], &params);
            for c in out {
                assert!((c - grey).abs() < 1e-6, "{grey} -> {out:?}");
            }
        }
    }

    #[test]
    fn split_tone_pivot_lock_holds_middle_grey() {
        let (decode, encode) = tables();
        let ctx = context();
        let params = SplitToneParams {
            shadow_b: 0.6,
            highlight_r: 0.6,
            ..Default::default()
        };
        let mid = ctx.mid_encoded;
        let out = split_tone([mid; 3], &params, &ctx, &decode, &encode);
        for c in out {
            assert!((c - mid).abs() < 2e-6, "{mid} -> {out:?}");
        }
    }

    #[test]
    fn split_tone_zone_weights_are_a_partition() {
        for pivot in [0.15_f32, 0.35, 0.5, 0.65, 0.85] {
            for reach in [0.0_f32, 0.25, 0.55, 1.0] {
                for knee in [-1.0_f32, 0.0, 1.0] {
                    let centre_lo = pivot * reach;
                    let centre_hi = 1.0 - (1.0 - pivot) * reach;
                    let k = KNEE_BASE * (-1.5 * knee).exp2();
                    let lo_b = (centre_lo + k).min(pivot);
                    let hi_a = (centre_hi - k).max(pivot);
                    let lo_a = (centre_lo - k).min(lo_b - 0.005);
                    let hi_b = (centre_hi + k).max(hi_a + 0.005);
                    for i in 0..=100 {
                        let pos = i as f32 / 100.0;
                        let w = zone_weights(pos, lo_a, lo_b, hi_a, hi_b);
                        let sum: f32 = w.iter().sum();
                        assert!((sum - 1.0).abs() < 1e-5, "{w:?}");
                        assert!(w.iter().all(|v| *v >= -1e-6));
                    }
                }
            }
        }
    }
}
