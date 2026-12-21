//! Subject versus background sharpness for Negs culling.
//! `compute_subject_focus`. Boxes are normalized with Vision's bottom-left origin.

use image::GrayImage;

use crate::num::{u64_f64, usize_f64};
use crate::types::SubjectFocusResult;

/// Variance a region needs before it counts as sharp.
pub const FOCUS_THRESHOLD: f64 = 100.0;
/// Subject over background ratio needed for `SubjectSharp`.
pub const FOCUS_RATIO: f64 = 0.8;

/// Compare subject and background Laplacian variance.
///
/// # Panics
///
/// Panics when image dimensions do not fit `usize`.
pub fn compute_subject_focus(
    gray: &GrayImage,
    boxes: &[[f64; 4]],
    source: &str,
) -> Option<SubjectFocusResult> {
    if boxes.is_empty() {
        return None;
    }

    let w = usize::try_from(gray.width()).expect("image width fits usize");
    let h = usize::try_from(gray.height()).expect("image height fits usize");
    if w < 3 || h < 3 {
        return None;
    }

    let pixels = gray.as_raw();
    let mut subj_sum = 0.0f64;
    let mut subj_sum_sq = 0.0f64;
    let mut subj_count = 0u64;
    let mut bg_sum = 0.0f64;
    let mut bg_sum_sq = 0.0f64;
    let mut bg_count = 0u64;

    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let center = f64::from(pixels[y * w + x]);
            let top = f64::from(pixels[(y - 1) * w + x]);
            let bottom = f64::from(pixels[(y + 1) * w + x]);
            let left = f64::from(pixels[y * w + (x - 1)]);
            let right = f64::from(pixels[y * w + (x + 1)]);
            let laplacian = top + bottom + left + right - 4.0 * center;

            let nx = usize_f64(x) / usize_f64(w);
            let ny = 1.0 - (usize_f64(y) / usize_f64(h));
            let in_subj = boxes
                .iter()
                .any(|b| nx >= b[0] && nx <= b[0] + b[2] && ny >= b[1] && ny <= b[1] + b[3]);

            if in_subj {
                subj_sum += laplacian;
                subj_sum_sq += laplacian * laplacian;
                subj_count += 1;
            } else {
                bg_sum += laplacian;
                bg_sum_sq += laplacian * laplacian;
                bg_count += 1;
            }
        }
    }

    if subj_count == 0 || bg_count == 0 {
        return None;
    }

    let subj_mean = subj_sum / u64_f64(subj_count);
    let subj_var = (subj_sum_sq / u64_f64(subj_count)) - (subj_mean * subj_mean);
    let bg_mean = bg_sum / u64_f64(bg_count);
    let bg_var = (bg_sum_sq / u64_f64(bg_count)) - (bg_mean * bg_mean);

    let focus_ratio = if bg_var > 0.001 {
        subj_var / bg_var
    } else {
        10.0
    };

    let verdict = if subj_var >= FOCUS_THRESHOLD && focus_ratio >= FOCUS_RATIO {
        "SubjectSharp"
    } else if subj_var < FOCUS_THRESHOLD && bg_var >= FOCUS_THRESHOLD {
        "BackFocus"
    } else if subj_var < FOCUS_THRESHOLD && bg_var < FOCUS_THRESHOLD {
        "AllBlurry"
    } else {
        "SubjectBlurry"
    };

    Some(SubjectFocusResult {
        subject_blur_variance: subj_var,
        background_blur_variance: bg_var,
        focus_ratio,
        verdict: verdict.to_string(),
        subject_source: source.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    fn checker(x: u32, y: u32, scale: u32) -> u8 {
        if ((x / scale) ^ (y / scale)) & 1 == 0 {
            0
        } else {
            255
        }
    }

    #[test]
    fn sharp_subject_on_soft_background_is_subject_sharp() {
        let mut img = GrayImage::from_pixel(512, 384, Luma([128]));
        for y in 144..240 {
            for x in 208..304 {
                img.put_pixel(x, y, Luma([checker(x, y, 4)]));
            }
        }
        let r = compute_subject_focus(&img, &[[0.4, 0.375, 0.2, 0.25]], "face").unwrap();
        assert_eq!(r.verdict, "SubjectSharp");
        assert_eq!(r.subject_source, "face");
        assert!(r.focus_ratio > 1.0);
    }

    #[test]
    fn sharp_background_with_soft_subject_is_back_focus() {
        let mut img = GrayImage::from_pixel(512, 384, Luma([128]));
        for y in 0..384 {
            for x in 0..512 {
                if !(190..320).contains(&x) || !(130..255).contains(&y) {
                    img.put_pixel(x, y, Luma([checker(x, y, 4)]));
                }
            }
        }
        let r = compute_subject_focus(&img, &[[0.4, 0.375, 0.2, 0.25]], "face").unwrap();
        assert_eq!(r.verdict, "BackFocus");
    }

    #[test]
    fn flat_frame_is_all_blurry() {
        let img = GrayImage::from_pixel(512, 384, Luma([128]));
        let r = compute_subject_focus(&img, &[[0.4, 0.375, 0.2, 0.25]], "saliency").unwrap();
        assert_eq!(r.verdict, "AllBlurry");
    }

    #[test]
    fn no_boxes_is_none() {
        let img = GrayImage::from_pixel(64, 64, Luma([128]));
        assert!(compute_subject_focus(&img, &[], "face").is_none());
    }
}
