//! Estimate a sky mask from the developed preview: no model, no download.
//!
//! Blue or pale low-saturation colour, a top-of-frame prior and a region grow
//! from the top edge. A thin wire or twig that crosses the sky is closed back
//! in; a wide branch stays out, because it is not sky. The edge stays soft, so
//! a correction does not read as a cut-out.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};

use image::{GrayImage, RgbImage};

/// Longest side the estimate works at. A sky edge is soft and the renderer
/// samples a mask, so this detail is enough.
const WORK_SIDE: u32 = 640;

/// A soft sky mask for `preview`, at the preview's own size. Empty when the
/// frame has no sky-like region that reaches the top: a dark room, a wall,
/// an all-ground frame.
pub fn detect(preview: &RgbImage) -> GrayImage {
    detect_inner(preview, None)
}

/// Same as `detect`, but stops early and returns an empty mask when cancelled.
pub fn detect_with_cancel(preview: &RgbImage, cancel: &AtomicBool) -> GrayImage {
    detect_inner(preview, Some(cancel))
}

fn detect_inner(preview: &RgbImage, cancel: Option<&AtomicBool>) -> GrayImage {
    let (pw, ph) = (preview.width(), preview.height());
    if pw == 0 || ph == 0 {
        return GrayImage::new(pw.max(1), ph.max(1));
    }
    let stopped = || cancel.is_some_and(|flag| flag.load(Ordering::Relaxed));
    if stopped() {
        return GrayImage::new(pw, ph);
    }
    let scale = WORK_SIDE as f32 / pw.max(ph) as f32;
    let small = if scale >= 1.0 {
        preview.clone()
    } else {
        let w = ((pw as f32 * scale).round() as u32).max(8);
        let h = ((ph as f32 * scale).round() as u32).max(8);
        image::imageops::resize(preview, w, h, image::imageops::FilterType::Triangle)
    };
    let (w, h) = (small.width() as usize, small.height() as usize);
    let mut light = vec![0.0f32; w * h];
    let mut score = vec![0.0f32; w * h];

    for (index, pixel) in small.pixels().enumerate() {
        if index % 4096 == 0 && stopped() {
            return GrayImage::new(pw, ph);
        }
        let [r, g, b] = pixel.0.map(|value| value as f32 / 255.0);
        let brightest = r.max(g).max(b);
        let dimmest = r.min(g).min(b);
        let chroma = (brightest - dimmest) / brightest.max(1e-4);
        let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        light[index] = luminance;
        // A blue sky: blue clearly above red, and bright enough to be sky.
        let blue = ((b - r) / 0.30).clamp(0.0, 1.0) * smoothstep(luminance, 0.10, 0.28);
        // Overcast and cloud: bright and close to neutral.
        let pale = smoothstep(luminance, 0.45, 0.72) * (1.0 - smoothstep(chroma, 0.20, 0.55));
        let y = (index / w) as f32 / h as f32;
        // Sky is above the horizon in nearly every photograph. The prior
        // never wins alone; it only breaks ties near the frame's bottom.
        let top = 1.0 - 0.72 * smoothstep(y, 0.05, 0.95);
        score[index] = blue.max(pale) * top;
    }

    if stopped() {
        return GrayImage::new(pw, ph);
    }

    // Texture is not sky. A branch, a wire or a roof edge lowers the score;
    // a smooth cloud does not.
    for y in 1..h.saturating_sub(1) {
        if y % 16 == 0 && stopped() {
            return GrayImage::new(pw, ph);
        }
        for x in 1..w.saturating_sub(1) {
            let index = y * w + x;
            let dx = (light[index + 1] - light[index - 1]) * 0.5;
            let dy = (light[index + w] - light[index - w]) * 0.5;
            let gradient = (dx * dx + dy * dy).sqrt();
            score[index] *= 1.0 - 0.70 * smoothstep(gradient, 0.06, 0.30);
        }
    }

    let mut filled = vec![false; w * h];
    let mut queue = VecDeque::new();
    let band = (h / 12).max(2);
    for y in 0..band.min(h) {
        for x in 0..w {
            let index = y * w + x;
            if score[index] >= 0.45 {
                filled[index] = true;
                queue.push_back(index);
            }
        }
    }
    if queue.is_empty() {
        // A pale sky behind a high foreground: search the upper part.
        for y in 0..(h * 2 / 5).max(band).min(h) {
            for x in 0..w {
                let index = y * w + x;
                if score[index] >= 0.60 {
                    filled[index] = true;
                    queue.push_back(index);
                }
            }
        }
    }
    if queue.is_empty() {
        return GrayImage::new(pw, ph);
    }

    // Grow through 4-neighbours. A lower cut than the seed keeps a hazy
    // horizon and a cloud edge inside the region.
    while let Some(index) = queue.pop_front() {
        if stopped() {
            return GrayImage::new(pw, ph);
        }
        let (x, y) = (index % w, index / w);
        for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if nx >= w || ny >= h {
                continue;
            }
            let next = ny * w + nx;
            if !filled[next] && score[next] > 0.32 {
                filled[next] = true;
                queue.push_back(next);
            }
        }
    }

    // Close the sky back over a thin wire or twig: a short gap with filled
    // sky on both sides is sky behind the object, not another scene. A wide
    // branch stays out; it is not sky, and photographers expect it to.
    if stopped() {
        return GrayImage::new(pw, ph);
    }
    let mut recovered = vec![false; w * h];
    for _ in 0..2 {
        let before = filled.clone();
        for y in 1..h.saturating_sub(1) {
            if y % 16 == 0 && stopped() {
                return GrayImage::new(pw, ph);
            }
            for x in 1..w.saturating_sub(1) {
                let index = y * w + x;
                if before[index] {
                    continue;
                }
                // Thin means short on both axes. A wire is; a branch is wide
                // across, so it stays out.
                if spans(&before, index, 1, x, w - 1 - x) && spans(&before, index, w, y, h - 1 - y) {
                    filled[index] = true;
                    recovered[index] = true;
                }
            }
        }
    }

    // Fill holes inside the grown sky: a hole with most of its near
    // neighbours filled is sky behind something small.
    for _ in 0..2 {
        let before = filled.clone();
        for y in 2..h.saturating_sub(2) {
            for x in 2..w.saturating_sub(2) {
                let index = y * w + x;
                if before[index] || score[index] < 0.12 {
                    continue;
                }
                let mut neighbours = 0;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-2, 0), (2, 0), (0, -2), (0, 2)] {
                    let nx = (x as i32 + dx) as usize;
                    let ny = (y as i32 + dy) as usize;
                    if before[ny * w + nx] {
                        neighbours += 1;
                    }
                }
                if neighbours >= 6 {
                    filled[index] = true;
                    recovered[index] = true;
                }
            }
        }
    }

    if stopped() {
        return GrayImage::new(pw, ph);
    }

    // Drop specks: a single pixel is not a sky.
    for y in 1..h.saturating_sub(1) {
        if y % 16 == 0 && stopped() {
            return GrayImage::new(pw, ph);
        }
        for x in 1..w.saturating_sub(1) {
            let index = y * w + x;
            if !filled[index] {
                continue;
            }
            let neighbours = [index - 1, index + 1, index - w, index + w]
                .into_iter()
                .filter(|next| filled[*next])
                .count();
            if neighbours < 2 {
                filled[index] = false;
            }
        }
    }

    let mut alpha = GrayImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let index = y * w + x;
            if !filled[index] {
                continue;
            }
            // A recovered pixel has no colour support of its own; the sky
            // around it is the evidence, so keep it opaque.
            let value = if recovered[index] { 220.0 } else { 60.0 + 195.0 * smoothstep(score[index], 0.28, 0.60) };
            alpha.put_pixel(x as u32, y as u32, image::Luma([value.round().clamp(0.0, 255.0) as u8]));
        }
    }
    if stopped() {
        return GrayImage::new(pw, ph);
    }
    let alpha = box_blur(&box_blur(&alpha));
    if (w as u32, h as u32) == (pw, ph) {
        alpha
    } else {
        image::imageops::resize(&alpha, pw, ph, image::imageops::FilterType::Triangle)
    }
}

/// True when a filled pixel lies within 12 steps on both sides.
fn spans(solid: &[bool], index: usize, step: usize, back: usize, ahead: usize) -> bool {
    (1..=12).any(|d| d <= back && solid[index - d * step])
        && (1..=12).any(|d| d <= ahead && solid[index + d * step])
}

/// Hermite step: 0 at `edge0`, 1 at `edge1`, smooth between.
fn smoothstep(value: f32, edge0: f32, edge1: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn box_blur(image: &GrayImage) -> GrayImage {
    let (w, h) = (image.width() as i32, image.height() as i32);
    if w < 3 || h < 3 {
        return image.clone();
    }
    let mut out = GrayImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            let mut count = 0u32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = (x + dx).clamp(0, w - 1) as u32;
                    let ny = (y + dy).clamp(0, h - 1) as u32;
                    sum += u32::from(image.get_pixel(nx, ny).0[0]);
                    count += 1;
                }
            }
            out.put_pixel(x as u32, y as u32, image::Luma([(sum / count) as u8]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> RgbImage {
        RgbImage::from_fn(w, h, |x, y| image::Rgb(pixel(x, y)))
    }

    /// The mean mask value inside one rectangle, 0..1.
    fn mean(mask: &GrayImage, x0: u32, y0: u32, x1: u32, y1: u32) -> f32 {
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for y in y0..y1.min(mask.height()) {
            for x in x0..x1.min(mask.width()) {
                sum += f32::from(mask.get_pixel(x, y).0[0]);
                count += 1.0;
            }
        }
        sum / count.max(1.0) / 255.0
    }

    #[test]
    fn a_blue_sky_over_grass_is_selected_and_the_grass_is_not() {
        let picture = frame(200, 100, |_, y| if y < 50 { [90, 140, 220] } else { [60, 100, 40] });
        let mask = detect(&picture);
        assert!(mean(&mask, 0, 0, 200, 45) > 0.90, "sky");
        assert!(mean(&mask, 0, 55, 200, 100) < 0.05, "grass");
    }

    #[test]
    fn an_overcast_sky_over_a_dark_building_is_selected() {
        let picture = frame(200, 100, |_, y| if y < 60 { [205, 205, 210] } else { [40, 40, 45] });
        let mask = detect(&picture);
        assert!(mean(&mask, 0, 0, 200, 55) > 0.80, "overcast sky");
        assert!(mean(&mask, 0, 65, 200, 100) < 0.05, "building");
    }

    #[test]
    fn a_frame_without_sky_selects_nothing() {
        let picture = frame(120, 80, |x, y| [20 + x as u8, 25, 30 + y as u8]);
        let mask = detect(&picture);
        assert!(mean(&mask, 0, 0, 120, 80) < 0.02);
    }

    #[test]
    fn a_cancelled_sky_scan_returns_an_empty_mask() {
        let picture = frame(200, 100, |_, y| if y < 50 { [90, 140, 220] } else { [60, 100, 40] });
        let cancel = AtomicBool::new(true);
        let mask = detect_with_cancel(&picture, &cancel);
        assert_eq!(mask.as_raw(), GrayImage::new(200, 100).as_raw());
    }

    #[test]
    fn a_thin_wire_is_closed_back_into_the_sky() {
        let picture = frame(200, 100, |x, y| {
            if (47..51).contains(&y) && (97..103).contains(&x) { [30, 30, 30] } else { [90, 140, 220] }
        });
        let mask = detect(&picture);
        assert!(mean(&mask, 98, 47, 102, 51) > 0.55, "sky behind the wire");
    }

    #[test]
    fn a_wide_branch_stays_out_of_the_sky() {
        let picture = frame(200, 100, |x, y| {
            if (40..60).contains(&y) && (60..140).contains(&x) { [30, 30, 30] } else { [90, 140, 220] }
        });
        let mask = detect(&picture);
        assert!(mean(&mask, 65, 42, 135, 58) < 0.15, "the branch is not sky");
    }

    #[test]
    fn a_blue_object_low_in_the_frame_stays_out() {
        let picture = frame(200, 100, |x, y| {
            if y > 60 && (60..140).contains(&x) { [70, 120, 210] } else if y < 40 { [90, 140, 220] } else { [60, 100, 40] }
        });
        let mask = detect(&picture);
        assert!(mean(&mask, 70, 70, 130, 95) < 0.20, "blue object");
        assert!(mean(&mask, 0, 0, 200, 35) > 0.85, "sky above it");
    }
}
