//! `OpenPhotoCull`'s culling analysis, translated 1:1 into a pure Rust crate.
//!
//! Upstream: `zwoodard/OpenPhotoCull@8824c83`, MIT. See `UPSTREAM.md` for the
//! file map and `ATTRIBUTION.md` for the licence. No I/O and no platform
//! frameworks: decoded buffers and Vision boxes in, verdicts out.

mod num;
pub mod blur;
pub mod cluster;
pub mod exposure;
pub mod grouping;
pub mod hash;
pub mod ranking;
pub mod subject;
pub mod types;

pub use types::{
    AnalysisResults, BlurResult, ClosedEyesResult, ExposureResult, FaceEyeResult, FaceInfo,
    SubjectFocusResult,
};

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, GrayImage, Luma, RgbImage};

    /// One deterministic frame: a sharp checker subject on a flat field.
    #[test]
    fn synthetic_frame_matches_golden_metrics() {
        let mut gray = GrayImage::new(128, 128);
        let mut rgb = RgbImage::new(128, 128);
        for y in 0..128 {
            for x in 0..128 {
                let value = if (48..80).contains(&x) && (48..80).contains(&y) {
                    if ((x / 4) ^ (y / 4)) & 1 == 0 { 0 } else { 255 }
                } else {
                    128
                };
                gray.put_pixel(x, y, Luma([value]));
                rgb.put_pixel(x, y, image::Rgb([value, value, value]));
            }
        }

        let blur = blur::compute_blur(&gray, None);
        assert_eq!(blur.laplacian_variance, 5_775.089_191_232_048_5);
        assert_eq!(blur.mean_tile_variance, 5_775.089_191_232_048);
        assert_eq!(blur.max_tile_variance, 5_775.153_439_153_439);
        assert_eq!(blur.p95_tile_variance, 5_775.153_439_153_439);
        assert_eq!(blur.sharp_tile_fraction, 1.0);
        assert_eq!(blur.largest_sharp_cluster, 1.0);
        assert!(!blur.is_blurry);

        let exposure = exposure::compute_exposure(&gray);
        assert_eq!(exposure.mean_luminance, 0.501_838_235_294_117_6);
        assert_eq!(exposure.pct_underexposed, 0.03125);
        assert_eq!(exposure.pct_overexposed, 0.03125);
        assert_eq!(exposure.verdict, "Normal");

        let focus = subject::compute_subject_focus(&gray, &[[0.375, 0.375, 0.25, 0.25]], "saliency")
            .unwrap();
        assert_eq!(focus.verdict, "SubjectSharp");
        assert_eq!(focus.subject_source, "saliency");
        assert_eq!(focus.subject_blur_variance, 83_236.821_909_722_48);
        assert_eq!(focus.background_blur_variance, 70.360_176_557_109_82);
        assert_eq!(focus.focus_ratio, 1_183.010_418_431_240_9);

        let hash = hash::to_hex(&hash::dhash(&DynamicImage::ImageRgb8(rgb)));
        assert_eq!(hash, "000000181024000000000000181024000000");
    }
}
