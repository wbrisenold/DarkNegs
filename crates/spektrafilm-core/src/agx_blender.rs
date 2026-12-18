//! Blender's reference `AgX` Base view transform, not the compact Negs fit.
//!
//! This reproduces the `AgX` view (display transform `AgX Base Rec.1886`) from
//! Blender v4.5.0's `release/datafiles/colormanagement/config.ocio`:
//!
//! 1. Linear Rec.709 -> ACES2065-1 -> Linear `FilmLight` E-Gamut.
//! 2. `AllocationTransform` lg2 over [-12.47393, 12.5260688117].
//! 3. Optional `AgX` look (Punchy, Greyscale, contrast looks), baked from the
//!    configuration's `LookTransform` in its `AgX Log` process space.
//! 4. `AgX_Base_sRGB` formation table (57³), tetrahedral interpolation.
//! 5. Rec.1886 (gamma 2.4) decode, leaving linear Rec.709.
//!
//! The pipeline then encodes the chosen output space once. For sRGB that is
//! the same chain Blender applies, so the final pixels match its OCIO
//! processor; `ocio_reference_v4_5_0.json` and `agx_looks.json` hold the
//! reference values and the module tests compare against them. The tables are
//! Blender's data, converted losslessly to the compact format `crate::lut`
//! parses: see `macos/ThirdPartyLicenses/Blender-AgX-GPL.txt`.
//!
//! Pinned data: Blender v4.5.0, `AgX_Base_sRGB.cube` SHA-256
//! `e707a36f3e90ee79bc342332febf91334c02ce3974cac700ece00ca9d4507491`,
//! config SHA-256
//! `aa4142b29b5a472aa5cb895020aa8cb673c95a31660eeee451f8a820694d3b16`.

use rayon::prelude::*;
use spektrafilm_math::{
    colorspace::{icc_rgb_to_rgb, RgbColourspace},
    image::ImageBuf,
    precision::{from_f64, Scalar},
};
use std::sync::OnceLock;

use crate::lut::Lut3d;
use crate::params::AgxLook;

pub(crate) const LOG2_MIN: f64 = -12.47393;
pub(crate) const LOG2_MAX: f64 = 12.5260688117;

/// Linear Rec.709 to Linear `FilmLight` E-Gamut: the two matrices in Blender's
/// `AgX Base Rec.1886` view transform, multiplied and rounded to f64.
pub(crate) const TO_E_GAMUT: [[f64; 3]; 3] = [
    [0.559463064919659, 0.30477582028409733, 0.1358129409288712],
    [0.0762332697583705, 0.787952455290544, 0.13577485341553902],
    [0.06553751347742068, 0.16454273821484988, 0.7697415798719154],
];

static LUT: OnceLock<Lut3d> = OnceLock::new();
static LOOK_LUTS: OnceLock<Vec<Lut3d>> = OnceLock::new();

/// Apply Blender `AgX` Base to a linear scan in `output_color_space`'s
/// primaries, leaving linear values the caller encodes once. sRGB input and
/// output matches Blender's OCIO processor pixel for pixel within f32
/// rounding; other output spaces map that sRGB image into their primaries.
pub fn apply(image: &mut ImageBuf, output_color_space: &str, look: AgxLook) {
    let srgb = RgbColourspace::output("sRGB");
    let output = RgbColourspace::output(output_color_space);
    let into_rec709 = to_scalar_matrix(icc_rgb_to_rgb(output, srgb));
    let from_rec709 = to_scalar_matrix(icc_rgb_to_rgb(srgb, output));
    let lut = lut();
    let look_lut = look_lut(look);

    image.data.par_chunks_exact_mut(3).for_each(|px| {
        let linear_rec709 = mat3_vec(&into_rec709, [px[0], px[1], px[2]]).map(f64::from);
        let display = blender_agx(linear_rec709, lut, look_lut);
        px.copy_from_slice(&mat3_vec(&from_rec709, display.map(from_f64)));
    });
}

/// The pixels Blender's `AgX` view produces from linear Rec.709, before any
/// output encoding: the formation table's Rec.1886 values decoded to linear
/// Rec.709, with an optional look applied in `AgX` Log.
#[inline]
fn blender_agx(linear_rec709: [f64; 3], lut: &Lut3d, look: Option<&Lut3d>) -> [f64; 3] {
    let e_gamut = mat3_f64(&TO_E_GAMUT, linear_rec709);
    let allocated = [
        allocate(e_gamut[0]),
        allocate(e_gamut[1]),
        allocate(e_gamut[2]),
    ];
    let graded = look.map_or(allocated, |table| table.sample(allocated));
    let encoded = lut.sample(graded);
    [
        encoded[0].max(0.0).powf(2.4),
        encoded[1].max(0.0).powf(2.4),
        encoded[2].max(0.0).powf(2.4),
    ]
}

/// `AgX` Base's display-linear Rec.709 output for one scene-linear Rec.709
/// pixel, without a contrast look: the tone half of the transform, for modes
/// that pair `AgX`'s tone with another transform's colour.
pub(crate) fn tone(linear_rec709: [f64; 3]) -> [f64; 3] {
    blender_agx(linear_rec709, lut(), None)
}

/// OCIO's `lg2` allocation: log2 over the configured stop range, clamped to
/// the LUT's [0, 1] domain. Zero and negative scene values land at the floor.
#[inline]
fn allocate(value: f64) -> f64 {
    if value.is_nan() {
        return 0.0;
    }
    ((value.max(1.0e-10).log2() - LOG2_MIN) / (LOG2_MAX - LOG2_MIN)).clamp(0.0, 1.0)
}

fn lut() -> &'static Lut3d {
    LUT.get_or_init(|| Lut3d::from_bytes(include_bytes!("../data/agx/agx_base_srgb_57.bin")))
}

/// Look tables in the same order as `AgxLook`'s discriminant mapping.
fn look_lut(look: AgxLook) -> Option<&'static Lut3d> {
    let index = match look {
        AgxLook::None => return None,
        AgxLook::Punchy => 0,
        AgxLook::Greyscale => 1,
        AgxLook::VeryHighContrast => 2,
        AgxLook::HighContrast => 3,
        AgxLook::MediumHighContrast => 4,
        AgxLook::BaseContrast => 5,
        AgxLook::MediumLowContrast => 6,
        AgxLook::LowContrast => 7,
        AgxLook::VeryLowContrast => 8,
    };
    Some(&look_luts()[index])
}

fn look_luts() -> &'static Vec<Lut3d> {
    LOOK_LUTS.get_or_init(|| {
        [
            include_bytes!("../data/agx/agx_look_punchy.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_greyscale.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_very_high_contrast.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_high_contrast.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_medium_high_contrast.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_base_contrast.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_medium_low_contrast.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_low_contrast.bin").as_slice(),
            include_bytes!("../data/agx/agx_look_very_low_contrast.bin").as_slice(),
        ]
        .into_iter()
        .map(Lut3d::from_bytes)
        .collect()
    })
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
fn mat3_f64(matrix: &[[f64; 3]; 3], vector: [f64; 3]) -> [f64; 3] {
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
            serde_json::from_str(include_str!("../data/agx/ocio_reference_v4_5_0.json"))
                .expect("reference fixture");
        let mut data = Vec::with_capacity(reference.cases.len() * 3);
        for case in &reference.cases {
            data.extend(case.linear_rec709.map(from_f64));
        }
        let mut image = ImageBuf::from_data(reference.cases.len() as u32, 1, data);
        apply(&mut image, "sRGB", AgxLook::None);
        crate::stages::scanning::encode_output(&mut image, "sRGB");

        let mut worst = 0.0_f64;
        for (case, pixel) in reference.cases.iter().zip(image.data.as_chunks::<3>().0) {
            for channel in 0..3 {
                let difference = (f64::from(pixel[channel]) - case.srgb[channel]).abs();
                worst = worst.max(difference);
                assert!(
                    difference < 5.0e-4,
                    "Blender AgX mismatch at {case:?}: got {pixel:?}, max error {worst}"
                );
            }
        }
        assert!(worst > 0.0, "reference comparison compared nothing");
    }

    #[test]
    fn is_bounded_and_keeps_neutrals_neutral() {
        let mut image = ImageBuf::from_data(
            4,
            1,
            [
                [0.0, 0.0, 0.0],
                [0.18, 0.18, 0.18],
                [1.0, 1.0, 1.0],
                [8.0, 0.25, 0.02],
            ]
            .into_iter()
            .flatten()
            .map(from_f64)
            .collect(),
        );
        apply(&mut image, "sRGB", AgxLook::None);
        crate::stages::scanning::encode_output(&mut image, "sRGB");
        for pixel in image.data.as_chunks::<3>().0 {
            assert!(pixel.iter().all(|value| value.is_finite()));
            // Blender's own reference reaches 1.000017 for a scene 8.0; the
            // display clip happens later, as it does for the other looks.
            assert!(pixel.iter().all(|value| (-1.0e-6..=1.001).contains(value)));
        }
        let neutral = image.data.as_chunks::<3>().0[1];
        let spread = (neutral[0] - neutral[1])
            .abs()
            .max((neutral[1] - neutral[2]).abs());
        assert!(spread < from_f64(5.0e-4), "neutral shifted: {neutral:?}");
    }

    #[derive(serde::Deserialize)]
    struct LookReference {
        looks: Vec<LookCases>,
    }

    #[derive(serde::Deserialize)]
    struct LookCases {
        look: AgxLook,
        cases: Vec<Case>,
    }

    #[test]
    fn matches_blender_ocio_look_reference() {
        let reference: LookReference =
            serde_json::from_str(include_str!("../data/agx/agx_looks.json"))
                .expect("look reference fixture");
        let mut compared = 0;
        for entry in &reference.looks {
            let mut data = Vec::with_capacity(entry.cases.len() * 3);
            for case in &entry.cases {
                data.extend(case.linear_rec709.map(from_f64));
            }
            let mut image = ImageBuf::from_data(entry.cases.len() as u32, 1, data);
            apply(&mut image, "sRGB", entry.look);
            crate::stages::scanning::encode_output(&mut image, "sRGB");
            for (case, pixel) in entry.cases.iter().zip(image.data.as_chunks::<3>().0) {
                for channel in 0..3 {
                    let difference = (f64::from(pixel[channel]) - case.srgb[channel]).abs();
                    assert!(
                        difference < 5.0e-3,
                        "AgX look {:?} mismatch at {case:?}: got {pixel:?}, error {difference}",
                        entry.look
                    );
                    compared += 1;
                }
            }
        }
        assert!(compared > 400, "look reference compared too little");
    }

    #[test]
    fn blender_agx_base_has_a_distinct_stable_sidecar_name() {
        assert_eq!(
            serde_json::to_string(&RenderLook::BlenderAgxBase).unwrap(),
            "\"blender_agx_base\""
        );
        assert_eq!(
            serde_json::from_str::<RenderLook>("\"blender_agx_base\"").unwrap(),
            RenderLook::BlenderAgxBase
        );
        // The removed Negs fit used to answer to "agx"; a saved look of that
        // name now loads as the original output transform (see `params`).
        assert_eq!(
            serde_json::from_str::<RenderLook>("\"agx\"").unwrap(),
            RenderLook::Off
        );
        assert_eq!(
            serde_json::from_str::<AgxLook>("\"very_high_contrast\"").unwrap(),
            AgxLook::VeryHighContrast
        );
        assert_eq!(AgxLook::default(), AgxLook::None);
    }
}
