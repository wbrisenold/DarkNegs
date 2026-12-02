//! Khronos PBR Neutral from Blender v4.5.0's OCIO configuration.
//!
//! The chain is:
//!
//! 1. Linear Rec.709 -> lg2 allocation over [-9, 10].
//! 2. `khronos_pbr_neutral_57.bin` (Blender's `pbrNeutral.cube`, 57³).
//! 3. The table's linear Rec.709 output, which the pipeline encodes once.
//!
//! `pbr_neutral.json` holds PyOpenColorIO reference values from the view
//! `"Khronos PBR Neutral"` and the tests compare against them.

use rayon::prelude::*;
use spektrafilm_math::{
    colorspace::{icc_rgb_to_rgb, RgbColourspace},
    image::ImageBuf,
    precision::{from_f64, Scalar},
};
use std::sync::OnceLock;

use crate::lut::Lut3d;

const LOG2_MIN: f64 = -9.0;
const LOG2_MAX: f64 = 10.0;

static LUT: OnceLock<Lut3d> = OnceLock::new();

pub fn apply(image: &mut ImageBuf, output_color_space: &str) {
    let srgb = RgbColourspace::output("sRGB");
    let output = RgbColourspace::output(output_color_space);
    let into_rec709 = to_scalar_matrix(icc_rgb_to_rgb(output, srgb));
    let from_rec709 = to_scalar_matrix(icc_rgb_to_rgb(srgb, output));
    let lut = lut();

    image.data.par_chunks_exact_mut(3).for_each(|px| {
        let linear_rec709 = mat3_vec(&into_rec709, [px[0], px[1], px[2]]).map(|value| value as f64);
        let mapped = lut.sample(linear_rec709.map(allocate));
        px.copy_from_slice(&mat3_vec(&from_rec709, mapped.map(from_f64)));
    });
}

#[inline]
fn allocate(value: f64) -> f64 {
    if value.is_nan() {
        return 0.0;
    }
    ((value.max(1.0e-10).log2() - LOG2_MIN) / (LOG2_MAX - LOG2_MIN)).clamp(0.0, 1.0)
}

fn lut() -> &'static Lut3d {
    LUT.get_or_init(|| Lut3d::from_bytes(include_bytes!("../data/agx/khronos_pbr_neutral_57.bin")))
}

#[inline]
fn to_scalar_matrix(matrix: [[f64; 3]; 3]) -> [[Scalar; 3]; 3] {
    matrix.map(|row| row.map(from_f64))
}

#[inline]
fn mat3_vec(matrix: &[[Scalar; 3]; 3], vector: [Scalar; 3]) -> [Scalar; 3] {
    matrix.map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::RenderLook;

    #[derive(serde::Deserialize)]
    struct Reference {
        cases: Vec<Case>,
    }

    #[derive(Debug, serde::Deserialize)]
    struct Case {
        linear_rec709: [f64; 3],
        srgb: [f64; 3],
    }

    #[test]
    fn matches_blender_ocio_reference() {
        let reference: Reference =
            serde_json::from_str(include_str!("../data/agx/pbr_neutral.json"))
                .expect("reference fixture");
        let mut data = Vec::with_capacity(reference.cases.len() * 3);
        for case in &reference.cases {
            data.extend(case.linear_rec709.map(from_f64));
        }
        let mut image = ImageBuf::from_data(reference.cases.len() as u32, 1, data);
        apply(&mut image, "sRGB");
        crate::stages::scanning::encode_output(&mut image, "sRGB");

        for (case, pixel) in reference.cases.iter().zip(image.data.as_chunks::<3>().0) {
            for channel in 0..3 {
                let difference = (pixel[channel] as f64 - case.srgb[channel]).abs();
                assert!(
                    difference < 5.0e-4,
                    "Khronos PBR Neutral mismatch at {case:?}: got {pixel:?}, error {difference}"
                );
            }
        }
    }

    #[test]
    fn keeps_neutrals_neutral_and_bounded() {
        let mut image = ImageBuf::from_data(
            3,
            1,
            [[0.0, 0.0, 0.0], [0.18, 0.18, 0.18], [4.0, 4.0, 4.0]]
                .into_iter()
                .flatten()
                .map(from_f64)
                .collect(),
        );
        apply(&mut image, "sRGB");
        for pixel in image.data.as_chunks::<3>().0 {
            assert!(pixel.iter().all(|value| value.is_finite()));
            assert!(pixel.iter().all(|value| (-1.0e-6..=1.0).contains(value)));
            let spread = (pixel[0] - pixel[1]).abs().max((pixel[1] - pixel[2]).abs());
            assert!(spread < from_f64(1.0e-5), "neutral shifted: {pixel:?}");
        }
    }

    #[test]
    fn has_a_distinct_stable_sidecar_name() {
        assert_eq!(
            serde_json::to_string(&RenderLook::KhronosPbrNeutral).unwrap(),
            "\"khronos_pbr_neutral\""
        );
    }
}
