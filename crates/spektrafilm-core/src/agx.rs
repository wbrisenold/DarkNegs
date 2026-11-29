//! Compact AgX Base tone transform for linear Rec.2020 output.
//!
//! The curve and Rec.2020 matrices follow the published AgX Base fit used by
//! Filament (adapted from Blender's AgX implementation). The transform is
//! applied before the selected output transfer curve is encoded.

use rayon::prelude::*;
use spektrafilm_math::{
    colorspace::{RgbColourspace, icc_rgb_to_rgb, mat3_inverse},
    image::ImageBuf,
    precision::{Scalar, from_f64},
};

const INSET: [[f64; 3]; 3] = [
    [0.856627153315983, 0.0951212405381588, 0.0482516061458583],
    [0.137318972929847, 0.761241990602591, 0.101439036467562],
    [0.11189821299995, 0.0767994186031903, 0.811302368396859],
];

const OUTSET_INVERSE: [[f64; 3]; 3] = [
    [0.899796955911611, 0.0871996192028351, 0.013003424885555],
    [0.11142098895748, 0.875575586156966, 0.0130034248855548],
    [0.11142098895748, 0.0871996192028349, 0.801379391839686],
];

const LOG2_MIN: Scalar = -12.47393;
const LOG2_MAX: Scalar = 4.026069;

/// Apply AgX Base to a linear scan, preserving scene values until the curve
/// and gamut shaping have run. Input and output use `output_color_space`.
pub fn apply(image: &mut ImageBuf, output_color_space: &str) {
    let source = RgbColourspace::output(output_color_space);
    let rec2020 = RgbColourspace::output("ITU-R BT.2020");
    let into_rec2020 = to_scalar_matrix(icc_rgb_to_rgb(source, rec2020));
    let from_rec2020 = to_scalar_matrix(icc_rgb_to_rgb(rec2020, source));
    let inset = to_scalar_matrix(INSET);
    let outset = to_scalar_matrix(mat3_inverse(&OUTSET_INVERSE));

    image.data.par_chunks_exact_mut(3).for_each(|px| {
        let linear = [px[0], px[1], px[2]];
        let rec2020_linear = mat3_vec(&into_rec2020, linear);
        let mapped = agx_rec2020(rec2020_linear, &inset, &outset);
        let output = mat3_vec(&from_rec2020, mapped);
        px.copy_from_slice(&output);
    });
}

#[inline]
fn to_scalar_matrix(matrix: [[f64; 3]; 3]) -> [[Scalar; 3]; 3] {
    matrix.map(|row| row.map(from_f64))
}

#[inline]
fn mat3_vec(matrix: &[[Scalar; 3]; 3], vector: [Scalar; 3]) -> [Scalar; 3] {
    matrix.map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
}

#[inline]
fn agx_rec2020(
    rgb: [Scalar; 3],
    inset: &[[Scalar; 3]; 3],
    outset: &[[Scalar; 3]; 3],
) -> [Scalar; 3] {
    let positive = rgb.map(|channel| channel.max(0.0));
    let mut encoded = mat3_vec(inset, positive).map(|channel| {
        let log = channel.max(1.0e-10).log2();
        ((log - LOG2_MIN) / (LOG2_MAX - LOG2_MIN)).clamp(0.0, 1.0)
    });

    encoded = encoded.map(agx_contrast);
    mat3_vec(outset, encoded).map(|channel| channel.max(0.0).powf(2.2))
}

#[inline]
fn agx_contrast(x: Scalar) -> Scalar {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    -17.86 * x6 * x + 78.01 * x6 - 126.7 * x4 * x + 92.06 * x4 - 28.72 * x2 * x + 4.361 * x2
        - 0.1718 * x
        + 0.002857
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agx_is_finite_bounded_and_keeps_neutrals_neutral() {
        let mut image = ImageBuf::from_data(
            5,
            1,
            [
                [0.0, 0.0, 0.0],
                [0.18, 0.18, 0.18],
                [1.0, 1.0, 1.0],
                [4.0, 4.0, 4.0],
                [8.0, 0.25, 0.02],
            ]
            .into_iter()
            .flatten()
            .map(from_f64)
            .collect(),
        );
        apply(&mut image, "ITU-R BT.2020");

        for pixel in image.data.as_chunks::<3>().0 {
            assert!(pixel.iter().all(|value| value.is_finite()));
            assert!(
                pixel.iter().all(|value| (0.0..=1.0).contains(value)),
                "out of range: {pixel:?}"
            );
        }
        for pixel in image.data.as_chunks::<3>().0.iter().take(4) {
            let spread = (pixel[0] - pixel[1]).abs().max((pixel[1] - pixel[2]).abs());
            assert!(spread < from_f64(2.0e-5), "neutral shifted: {pixel:?}");
        }
        assert!(image.data[9] > image.data[6]);
        assert!(image.data[9] < from_f64(1.0));
        assert!(image.data[12] < from_f64(1.0));
    }

    #[test]
    fn agx_handles_a_wide_gamut_output_space() {
        let mut image = ImageBuf::from_data(2, 1, vec![from_f64(0.4); 6]);
        apply(&mut image, "Display P3");
        assert!(image.data.iter().all(|value| value.is_finite()));
        assert!(image.data[0] > from_f64(0.0));
    }

    #[test]
    fn agx_render_look_has_a_stable_sidecar_name() {
        assert_eq!(
            serde_json::to_string(&crate::params::RenderLook::Agx).unwrap(),
            "\"agx\""
        );
        assert_eq!(
            serde_json::from_str::<crate::params::RenderLook>("\"agx\"").unwrap(),
            crate::params::RenderLook::Agx
        );
    }
}
