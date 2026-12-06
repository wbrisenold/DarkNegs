//! Subject vs background sharpness, translated from OpenPhotoCull
//! `compute_subject_focus`. Boxes are normalized with Vision's bottom-left origin.

use image::GrayImage;

use crate::types::SubjectFocusResult;

/// Variance a region needs before it counts as sharp.
pub const FOCUS_THRESHOLD: f64 = 100.0;
/// Subject over background ratio needed for `SubjectSharp`.
pub const FOCUS_RATIO: f64 = 0.8;

pub fn compute_subject_focus(
    gray: &GrayImage,
    boxes: &[[f64; 4]],
    source: &str,
) -> Option<SubjectFocusResult> {
    if boxes.is_empty() {
        return None;
    }

    let (w, h) = (gray.width() as usize, gray.height() as usize);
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
            let center = pixels[y * w + x] as f64;
            let top = pixels[(y - 1) * w + x] as f64;
            let bottom = pixels[(y + 1) * w + x] as f64;
            let left = pixels[y * w + (x - 1)] as f64;
            let right = pixels[y * w + (x + 1)] as f64;
            let laplacian = top + bottom + left + right - 4.0 * center;

            let nx = x as f64 / w as f64;
            let ny = 1.0 - (y as f64 / h as f64);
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

    let subj_mean = subj_sum / subj_count as f64;
    let subj_var = (subj_sum_sq / subj_count as f64) - (subj_mean * subj_mean);
    let bg_mean = bg_sum / bg_count as f64;
    let bg_var = (bg_sum_sq / bg_count as f64) - (bg_mean * bg_mean);

    let focus_ratio = if bg_var > 0.001 { subj_var / bg_var } else { 10.0 };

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
        if ((x / scale) ^ (y / scale)) & 1 == 0 { 0 } else { 255 }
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
