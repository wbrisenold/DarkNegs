//! Native AgX tone mapping adapted from darktable's `src/iop/agx.c`.
//!
//! Copyright (C) 2025-2026 darktable developers. Licensed under GPL-3.0-or-later.
//! Source: https://github.com/darktable-org/darktable/blob/master/src/iop/agx.c
//! The repository's `LICENSE` contains the GPL-3.0 text.
//! This CPU port keeps darktable's scene-referred log allocation, toe/linear/
//! shoulder curve, look defaults, and gamut pre-compression. It does not port
//! darktable's GTK controls, profile selection, or configurable primaries UI.

use rayon::prelude::*;
use spektrafilm_math::{
    colorspace::{RgbColourspace, icc_rgb_to_rgb},
    image::ImageBuf,
    precision::{Scalar, from_f64},
};

const BLACK_EV: f64 = -10.0;
const WHITE_EV: f64 = 6.5;
const PIVOT_X: f64 = 10.0 / 16.5;
const PIVOT_Y: f64 = 0.18;
const CONTRAST: f64 = 3.0;
const TOE_POWER: f64 = 1.5;
const SHOULDER_POWER: f64 = 3.3;
const GAMMA: f64 = 2.2;
const EPSILON: f64 = 1.0e-6;

/// Apply darktable-style AgX to a linear scan in the selected output space.
pub fn apply(image: &mut ImageBuf, output_color_space: &str, shadow_desaturation: f64) {
    let source = RgbColourspace::output(output_color_space);
    let rec2020 = RgbColourspace::output("ITU-R BT.2020");
    let to_rec2020 = matrix(icc_rgb_to_rgb(source, rec2020));
    let from_rec2020 = matrix(icc_rgb_to_rgb(rec2020, source));
    let (to_rendering, from_rendering) = default_primaries_matrices();
    let curve = Curve::default();

    image.data.par_chunks_exact_mut(3).for_each(|pixel| {
        let rgb = [pixel[0], pixel[1], pixel[2]];
        let mut rgb = mul(&to_rec2020, rgb);
        compress_gamut(&mut rgb);
        rgb = mul(&to_rendering, rgb);
        let before_hue = rgb_to_hsv(rgb)[0];
        let mut mapped = rgb.map(|channel| curve.apply(channel));

        // darktable look defaults: slope 1, lift 0, brightness 1, saturation 1.
        // Preserve 60% of the original hue after per-channel tone mapping.
        mapped = mapped.map(|channel| channel.max(0.0).powf(from_f64(GAMMA)));
        let after_hue = rgb_to_hsv(mapped)[0];
        let hue = mix_hue(before_hue, after_hue, 0.6);
        let hsv = rgb_to_hsv(mapped);
        mapped = hsv_to_rgb([hue, hsv[1], hsv[2]]);
        let luma = mapped[0] * from_f64(0.2627)
            + mapped[1] * from_f64(0.6780)
            + mapped[2] * from_f64(0.0593);
        let shadow_t = ((luma - from_f64(0.015)) / from_f64(0.24)).clamp(0.0, 1.0);
        let shadow = 1.0 - shadow_t * shadow_t * (3.0 - 2.0 * shadow_t);
        let amount = shadow * from_f64(shadow_desaturation.clamp(0.0, 100.0) / 100.0);
        mapped = mapped.map(|channel| channel + (luma - channel) * amount);
        mapped = mul(&from_rendering, mapped);
        let output = mul(&from_rec2020, mapped);
        pixel.copy_from_slice(&output);
    });
}

struct Curve {
    slope: Scalar,
    pivot_x: Scalar,
    pivot_y: Scalar,
    toe_scale: Scalar,
    shoulder_scale: Scalar,
    toe_fallback: bool,
    toe_fallback_power: Scalar,
    shoulder_fallback: bool,
    shoulder_fallback_power: Scalar,
}

impl Default for Curve {
    fn default() -> Self {
        let pivot_x = PIVOT_X;
        let pivot_y = PIVOT_Y.powf(1.0 / GAMMA);
        let slope = CONTRAST;
        let toe_power = TOE_POWER;
        let shoulder_power = SHOULDER_POWER;
        let toe_scale = curve_scale(1.0, 1.0, 1.0 - pivot_x, 1.0 - pivot_y, slope, toe_power);
        let shoulder_scale = curve_scale(1.0, 1.0, pivot_x, pivot_y, slope, shoulder_power);
        let toe_run = pivot_x;
        let toe_rise = pivot_y;
        let toe_fallback_power = (slope * toe_run / toe_rise).max(EPSILON);
        let shoulder_run = 1.0 - pivot_x;
        let shoulder_rise = 1.0 - pivot_y;
        let shoulder_fallback_power = (slope * shoulder_run / shoulder_rise).max(EPSILON);
        Self {
            slope: from_f64(slope),
            pivot_x: from_f64(pivot_x),
            pivot_y: from_f64(pivot_y),
            toe_scale: from_f64(-toe_scale),
            shoulder_scale: from_f64(shoulder_scale),
            toe_fallback: toe_rise / toe_run > slope,
            toe_fallback_power: from_f64(toe_fallback_power),
            shoulder_fallback: shoulder_rise / shoulder_run > slope,
            shoulder_fallback_power: from_f64(shoulder_fallback_power),
        }
    }
}

impl Curve {
    fn apply(&self, value: Scalar) -> Scalar {
        let log = (value / from_f64(0.18)).max(from_f64(EPSILON)).log2();
        let x = ((log - from_f64(BLACK_EV)) / from_f64(WHITE_EV - BLACK_EV)).clamp(0.0, 1.0);
        let pivot_y = self.pivot_y;
        let y = if x < self.pivot_x {
            if self.toe_fallback {
                pivot_y * (x / self.pivot_x).max(0.0).powf(self.toe_fallback_power)
            } else {
                scaled_sigmoid(
                    x,
                    self.toe_scale,
                    self.slope,
                    from_f64(TOE_POWER),
                    self.pivot_x,
                    pivot_y,
                )
            }
        } else if x > self.pivot_x {
            if self.shoulder_fallback {
                1.0 - (1.0 - pivot_y)
                    * ((1.0 - x) / (1.0 - self.pivot_x))
                        .max(0.0)
                        .powf(self.shoulder_fallback_power)
            } else {
                scaled_sigmoid(
                    x,
                    self.shoulder_scale,
                    self.slope,
                    from_f64(SHOULDER_POWER),
                    self.pivot_x,
                    pivot_y,
                )
            }
        } else {
            pivot_y
        };
        y.clamp(0.0, 1.0)
    }
}

fn curve_scale(
    limit_x: f64,
    limit_y: f64,
    transition_x: f64,
    transition_y: f64,
    slope: f64,
    power: f64,
) -> f64 {
    let projected = (slope * (limit_x - transition_x).max(EPSILON)).powf(-power);
    let actual = (limit_y - transition_y).max(EPSILON).powf(-power);
    (actual - projected)
        .max(EPSILON)
        .powf(-1.0 / power)
        .min(1.0e9)
}

fn scaled_sigmoid(
    x: Scalar,
    scale: Scalar,
    slope: Scalar,
    power: Scalar,
    tx: Scalar,
    ty: Scalar,
) -> Scalar {
    let t = slope * (x - tx) / scale;
    scale * t / (1.0 + t.max(0.0).powf(power)).powf(1.0 / power) + ty
}

fn compress_gamut(rgb: &mut [Scalar; 3]) {
    // darktable's luminance-compensated offset keeps negative components finite.
    let weights = [0.265_818_037, 0.598_469_86, 0.135_712_1].map(from_f64);
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let input_y = rgb[0] * weights[0] + rgb[1] * weights[1] + rgb[2] * weights[2];
    let opponent = rgb.map(|value| max - value);
    let opponent_y = opponent[0] * weights[0] + opponent[1] * weights[1] + opponent[2] * weights[2];
    let y_compensated = opponent[0].max(opponent[1]).max(opponent[2]) - opponent_y + input_y;
    let offset = (-rgb[0].min(rgb[1]).min(rgb[2])).max(0.0);
    rgb.iter_mut().for_each(|value| *value += offset);
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let opponent = rgb.map(|value| max - value);
    let opponent_y = opponent[0] * weights[0] + opponent[1] * weights[1] + opponent[2] * weights[2];
    let y_new = opponent[0].max(opponent[1]).max(opponent[2]) - opponent_y
        + rgb[0] * weights[0]
        + rgb[1] * weights[1]
        + rgb[2] * weights[2];
    let ratio = if y_new > y_compensated && y_new > from_f64(EPSILON) {
        y_compensated / y_new
    } else {
        1.0
    };
    rgb.iter_mut().for_each(|value| *value *= ratio);
}

fn rgb_to_hsv(rgb: [Scalar; 3]) -> [Scalar; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let delta = max - min;
    let hue = if delta <= from_f64(EPSILON) {
        0.0
    } else if max == rgb[0] {
        ((rgb[1] - rgb[2]) / delta).rem_euclid(6.0) / 6.0
    } else if max == rgb[1] {
        ((rgb[2] - rgb[0]) / delta + 2.0) / 6.0
    } else {
        ((rgb[0] - rgb[1]) / delta + 4.0) / 6.0
    };
    [
        hue,
        if max <= from_f64(EPSILON) {
            0.0
        } else {
            delta / max
        },
        max,
    ]
}

fn hsv_to_rgb(hsv: [Scalar; 3]) -> [Scalar; 3] {
    let [h, s, v] = hsv;
    let sector = h.rem_euclid(1.0) * 6.0;
    let i = sector.floor() as i32;
    let f = sector - from_f64(i as f64);
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i.rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn mix_hue(original: Scalar, processed: Scalar, original_mix: f64) -> Scalar {
    let delta = (processed - original + 0.5).rem_euclid(1.0) - 0.5;
    (original + delta * from_f64(1.0 - original_mix)).rem_euclid(1.0)
}

fn matrix(input: [[f64; 3]; 3]) -> [[Scalar; 3]; 3] {
    input.map(|row| row.map(from_f64))
}
fn mul(matrix: &[[Scalar; 3]; 3], rgb: [Scalar; 3]) -> [Scalar; 3] {
    matrix.map(|row| row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2])
}

// Darktable's shipped scene-referred preset uses Blender-like Rec.2020
// primary insets/outsets. Matrix construction follows custom_primaries.c.
fn default_primaries_matrices() -> ([[Scalar; 3]; 3], [[Scalar; 3]; 3]) {
    let base = [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]];
    let white = [0.3127, 0.3290];
    let inset = [0.29462451, 0.25861925, 0.14641371];
    let rotation = [0.03540329, -0.02108586, -0.06305724];
    let outset = [0.290776401758, 0.263155400753, 0.045810721815];
    let inside = adjusted_primaries(base, white, inset.map(|v| 1.0 - v), rotation);
    let outside = adjusted_primaries(base, white, outset.map(|v| 1.0 - v), [0.0; 3]);
    let base_to_xyz = primaries_to_xyz(base, white);
    // darktable builds its inbound matrix from the base and inset primaries;
    // the outbound matrix restores gamut with the outset primaries.
    let to_rendering = multiply(inverse(primaries_to_xyz(inside, white)), base_to_xyz);
    let from_rendering = multiply(inverse(primaries_to_xyz(outside, white)), base_to_xyz);
    (matrix(to_rendering), matrix(from_rendering))
}

fn adjusted_primaries(
    base: [[f64; 2]; 3],
    white: [f64; 2],
    scale: [f64; 3],
    rotation: [f64; 3],
) -> [[f64; 2]; 3] {
    std::array::from_fn(|i| {
        let dx = base[i][0] - white[0];
        let dy = base[i][1] - white[1];
        let angle = dy.atan2(dx) + rotation[i];
        let direction = [angle.cos(), angle.sin()];
        let distance = (0..3)
            .filter_map(|edge| {
                let a = base[edge];
                let b = base[(edge + 1) % 3];
                let segment = [b[0] - a[0], b[1] - a[1]];
                let offset = [a[0] - white[0], a[1] - white[1]];
                let denominator = cross(direction, segment);
                if denominator.abs() < 1.0e-12 {
                    return None;
                }
                let t = cross(offset, segment) / denominator;
                let u = cross(offset, direction) / denominator;
                (t > 0.0 && (-1.0e-9..=1.0 + 1.0e-9).contains(&u)).then_some(t)
            })
            .fold(f64::INFINITY, f64::min);
        [
            white[0] + scale[i] * distance * direction[0],
            white[1] + scale[i] * distance * direction[1],
        ]
    })
}

fn primaries_to_xyz(primaries: [[f64; 2]; 3], white: [f64; 2]) -> [[f64; 3]; 3] {
    let mut matrix = [[0.0; 3]; 3];
    for i in 0..3 {
        let [x, y] = primaries[i];
        matrix[0][i] = x / y;
        matrix[1][i] = 1.0;
        matrix[2][i] = (1.0 - x - y) / y;
    }
    let white_xyz = [
        white[0] / white[1],
        1.0,
        (1.0 - white[0] - white[1]) / white[1],
    ];
    let scale = multiply_vector(inverse(matrix), white_xyz);
    for row in &mut matrix {
        for col in 0..3 {
            row[col] *= scale[col];
        }
    }
    matrix
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn multiply(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn multiply_vector(a: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (0..3).map(|k| a[i][k] * b[k]).sum())
}

fn inverse(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let d = 1.0 / det;
    [
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * d,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * d,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * d,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * d,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * d,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * d,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * d,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * d,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * d,
        ],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_primaries_keep_neutrals_finite_and_curve_maps_middle_gray_once() {
        let (to_rendering, from_rendering) = default_primaries_matrices();
        let gray = [from_f64(0.18); 3];
        let shaped = mul(&to_rendering, gray)
            .map(|value| Curve::default().apply(value).max(0.0).powf(from_f64(GAMMA)));
        let output = mul(&from_rendering, shaped);
        assert!(output.iter().all(|value| value.is_finite()));
        assert!(
            output
                .iter()
                .all(|value| (value - output[0]).abs() < from_f64(1.0e-5))
        );

        let mapped = Curve::default().apply(from_f64(0.18));
        let output = mapped.max(0.0).powf(from_f64(GAMMA));
        assert!((output - from_f64(PIVOT_Y)).abs() < from_f64(1.0e-5));
    }

    #[test]
    fn mapped_color_returns_from_rendering_primaries_without_clipping_to_black() {
        let mut image = ImageBuf::from_data(1, 1, [0.45, 0.16, 0.07].map(from_f64).to_vec());
        apply(&mut image, "ITU-R BT.2020", 0.0);
        assert!(
            image.data.iter().all(|value| value.is_finite()),
            "{:?}",
            image.data
        );
        assert!(image.data.iter().any(|value| *value > from_f64(0.01)));
    }
}
