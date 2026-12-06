//! Exposure analysis, translated from OpenPhotoCull `compute_exposure`.

use image::GrayImage;

use crate::types::ExposureResult;

/// Pixels at or below this luma count as underexposed.
pub const UNDER_BIN: usize = 25;
/// Pixels at or above this luma count as overexposed.
pub const OVER_BIN: usize = 230;
/// A frame is flagged when either tail exceeds this share.
pub const TAIL_THRESHOLD: f64 = 0.30;

pub fn compute_exposure(gray: &GrayImage) -> ExposureResult {
    let pixels = gray.as_raw();
    let total = pixels.len() as f64;
    if total == 0.0 {
        return ExposureResult {
            mean_luminance: 0.0,
            pct_underexposed: 0.0,
            pct_overexposed: 0.0,
            verdict: "Normal".to_string(),
        };
    }

    let mut histogram = [0u64; 256];
    let mut lum_sum = 0u64;
    for &p in pixels {
        histogram[p as usize] += 1;
        lum_sum += p as u64;
    }

    let mean_luminance = (lum_sum as f64 / total) / 255.0;
    let under: u64 = histogram[..UNDER_BIN].iter().sum();
    let over: u64 = histogram[OVER_BIN..].iter().sum();
    let pct_underexposed = under as f64 / total;
    let pct_overexposed = over as f64 / total;

    let verdict = if pct_underexposed > TAIL_THRESHOLD && pct_overexposed > TAIL_THRESHOLD {
        "HighContrast"
    } else if pct_underexposed > TAIL_THRESHOLD {
        "Underexposed"
    } else if pct_overexposed > TAIL_THRESHOLD {
        "Overexposed"
    } else {
        "Normal"
    };

    ExposureResult {
        mean_luminance,
        pct_underexposed,
        pct_overexposed,
        verdict: verdict.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    #[test]
    fn balanced_frame_is_normal() {
        let img = GrayImage::from_pixel(64, 64, Luma([128]));
        let r = compute_exposure(&img);
        assert_eq!(r.verdict, "Normal");
        assert!((r.mean_luminance - 128.0 / 255.0).abs() < 1e-9);
    }

    #[test]
    fn dark_frame_is_underexposed() {
        let img = GrayImage::from_pixel(64, 64, Luma([10]));
        assert_eq!(compute_exposure(&img).verdict, "Underexposed");
    }

    #[test]
    fn bright_frame_is_overexposed() {
        let img = GrayImage::from_pixel(64, 64, Luma([250]));
        assert_eq!(compute_exposure(&img).verdict, "Overexposed");
    }

    #[test]
    fn both_tails_are_high_contrast() {
        let mut img = GrayImage::new(100, 100);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Luma([if x < 50 { 0 } else { 255 }]);
            let _ = y;
        }
        let r = compute_exposure(&img);
        assert_eq!(r.verdict, "HighContrast");
        assert!((r.pct_underexposed - 0.5).abs() < 1e-9);
        assert!((r.pct_overexposed - 0.5).abs() < 1e-9);
    }

    #[test]
    fn empty_frame_is_normal() {
        let img = GrayImage::new(0, 0);
        assert_eq!(compute_exposure(&img).verdict, "Normal");
    }
}
