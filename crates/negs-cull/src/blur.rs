//! Tile-grid blur analysis for Negs culling.
//!
//! Each 64 px tile accumulates the Laplacian sum and sum of squares, so the
//! whole frame and every tile come from one pass. A strong sharp region
//! rescues a globally soft frame: that is what keeps shallow-DOF work.

use image::GrayImage;

use crate::num::{trunc_usize, usize_f64};
use crate::types::BlurResult;

/// Sharpness threshold: a tile or frame below this is globally soft.
pub const SHARP_THRESHOLD: f64 = 100.0;
/// Analysis tile edge in pixels: ~16×N tiles at 1024 px.
pub const TILE_SIZE: usize = 64;
/// Edge tiles smaller than this are too small to mean anything.
pub const MIN_TILE_PIXELS: u32 = 1024;

/// What the intent flags need from EXIF.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExifIntent {
    /// Lens aperture in f-stops.
    pub aperture: Option<f64>,
    /// Focal length in millimetres.
    pub focal_length_mm: Option<f64>,
    /// Shutter speed text from EXIF.
    pub shutter_speed: Option<String>,
}

impl ExifIntent {
    fn intent(&self) -> (bool, bool) {
        let bokeh_likely = match (self.aperture, self.focal_length_mm) {
            (Some(a), _) if a < 2.8 => true,
            (Some(a), Some(f)) if a < 4.0 && f >= 70.0 => true,
            _ => false,
        };
        let shake_risk = match (
            parse_shutter_secs(self.shutter_speed.as_deref()),
            self.focal_length_mm,
        ) {
            (Some(s), Some(f)) if f > 0.0 => s * f > 1.0,
            _ => false,
        };
        (bokeh_likely, shake_risk)
    }
}

/// Accumulate Laplacian sum, squares and sample count per tile.
fn tile_stats(
    pixels: &[u8],
    width: usize,
    height: usize,
    tiles_x: usize,
    tiles_y: usize,
) -> (Vec<f64>, Vec<f64>, Vec<u32>) {
    let n_tiles = tiles_x * tiles_y;
    let mut tile_sum = vec![0.0f64; n_tiles];
    let mut tile_sum_sq = vec![0.0f64; n_tiles];
    let mut tile_count = vec![0u32; n_tiles];
    for tile_y in 0..tiles_y {
        let y_start = (tile_y * TILE_SIZE).max(1);
        let y_end = ((tile_y + 1) * TILE_SIZE).min(height - 1);
        if y_start >= y_end {
            continue;
        }
        for tile_x in 0..tiles_x {
            let x_start = (tile_x * TILE_SIZE).max(1);
            let x_end = ((tile_x + 1) * TILE_SIZE).min(width - 1);
            if x_start >= x_end {
                continue;
            }
            let mut sum = 0.0f64;
            let mut sum_sq = 0.0f64;
            let mut count = 0u32;
            for y in y_start..y_end {
                let row = y * width;
                let row_above = (y - 1) * width;
                let row_below = (y + 1) * width;
                for x in x_start..x_end {
                    let center = f64::from(pixels[row + x]);
                    let top = f64::from(pixels[row_above + x]);
                    let bottom = f64::from(pixels[row_below + x]);
                    let left = f64::from(pixels[row + (x - 1)]);
                    let right = f64::from(pixels[row + (x + 1)]);
                    let laplacian = top + bottom + left + right - 4.0 * center;
                    sum += laplacian;
                    sum_sq += laplacian * laplacian;
                    count += 1;
                }
            }
            let index = tile_y * tiles_x + tile_x;
            tile_sum[index] = sum;
            tile_sum_sq[index] = sum_sq;
            tile_count[index] = count;
        }
    }
    (tile_sum, tile_sum_sq, tile_count)
}

/// Tile and whole-frame blur analysis.
///
/// # Panics
///
/// Panics when image dimensions do not fit `usize`.
pub fn compute_blur(gray: &GrayImage, exif: Option<&ExifIntent>) -> BlurResult {
    let width = usize::try_from(gray.width()).expect("image width fits usize");
    let height = usize::try_from(gray.height()).expect("image height fits usize");
    if width < 3 || height < 3 {
        return blurry_defaults();
    }

    let pixels = gray.as_raw();
    let tiles_x = width.div_ceil(TILE_SIZE);
    let tiles_y = height.div_ceil(TILE_SIZE);
    let (tile_sum, tile_sum_sq, tile_count) = tile_stats(pixels, width, height, tiles_x, tiles_y);

    let global_count: u64 = tile_count.iter().map(|&c| u64::from(c)).sum();
    if global_count == 0 {
        return blurry_defaults();
    }
    let global_sum: f64 = tile_sum.iter().sum();
    let global_sum_sq: f64 = tile_sum_sq.iter().sum();
    let global_mean = global_sum / crate::num::u64_f64(global_count);
    let global_variance =
        (global_sum_sq / crate::num::u64_f64(global_count)) - (global_mean * global_mean);

    let mut tile_vars: Vec<f64> = (0..tile_sum.len())
        .filter(|&i| tile_count[i] >= MIN_TILE_PIXELS)
        .map(|i| {
            let n = f64::from(tile_count[i]);
            let m = tile_sum[i] / n;
            (tile_sum_sq[i] / n) - (m * m)
        })
        .collect();

    if tile_vars.is_empty() {
        return BlurResult {
            laplacian_variance: global_variance,
            mean_tile_variance: global_variance,
            max_tile_variance: global_variance,
            p95_tile_variance: global_variance,
            sharp_tile_fraction: 0.0,
            largest_sharp_cluster: 0.0,
            bokeh_likely: false,
            shake_risk: false,
            is_blurry: global_variance < SHARP_THRESHOLD,
        };
    }

    let mean_tile_variance = tile_vars.iter().sum::<f64>() / usize_f64(tile_vars.len());
    let max_tile_variance = tile_vars.iter().copied().fold(0.0f64, f64::max);
    let p95_idx = trunc_usize(usize_f64(tile_vars.len()) * 0.95).min(tile_vars.len() - 1);
    tile_vars.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95_tile_variance = tile_vars[p95_idx];

    let sharp_grid: Vec<bool> = (0..tile_sum.len())
        .map(|i| {
            if tile_count[i] < MIN_TILE_PIXELS {
                return false;
            }
            let n = f64::from(tile_count[i]);
            let m = tile_sum[i] / n;
            ((tile_sum_sq[i] / n) - (m * m)) >= SHARP_THRESHOLD
        })
        .collect();

    let sharp_count = sharp_grid.iter().filter(|&&s| s).count();
    let total_valid = (0..tile_count.len())
        .filter(|&i| tile_count[i] >= MIN_TILE_PIXELS)
        .count()
        .max(1);
    let sharp_tile_fraction = usize_f64(sharp_count) / usize_f64(total_valid);
    let largest_sharp_cluster =
        usize_f64(largest_cluster_size(&sharp_grid, tiles_x, tiles_y)) / usize_f64(total_valid);

    let (bokeh_likely, shake_risk) = exif.map_or((false, false), ExifIntent::intent);
    let (peak_thresh, frac_thresh, cluster_thresh) = if bokeh_likely {
        (700.0, 0.04, 0.025)
    } else {
        (900.0, 0.12, 0.06)
    };
    let has_strong_sharp = max_tile_variance >= peak_thresh
        || (sharp_tile_fraction >= frac_thresh && largest_sharp_cluster >= cluster_thresh);
    let is_blurry = !has_strong_sharp && global_variance < SHARP_THRESHOLD;

    BlurResult {
        laplacian_variance: global_variance,
        mean_tile_variance,
        max_tile_variance,
        p95_tile_variance,
        sharp_tile_fraction,
        largest_sharp_cluster,
        bokeh_likely,
        shake_risk,
        is_blurry,
    }
}

fn blurry_defaults() -> BlurResult {
    BlurResult {
        laplacian_variance: 0.0,
        mean_tile_variance: 0.0,
        max_tile_variance: 0.0,
        p95_tile_variance: 0.0,
        sharp_tile_fraction: 0.0,
        largest_sharp_cluster: 0.0,
        bokeh_likely: false,
        shake_risk: false,
        is_blurry: true,
    }
}

/// Largest 4-connected sharp region, in tiles.
pub fn largest_cluster_size(grid: &[bool], width: usize, height: usize) -> usize {
    let mut visited = vec![false; grid.len()];
    let mut best = 0usize;
    let mut stack: Vec<usize> = Vec::with_capacity(64);

    for start in 0..grid.len() {
        if !grid[start] || visited[start] {
            continue;
        }
        stack.clear();
        stack.push(start);
        visited[start] = true;
        let mut size = 0usize;
        while let Some(index) = stack.pop() {
            size += 1;
            let column = index % width;
            let row = index / width;
            if column > 0 {
                let next = index - 1;
                if grid[next] && !visited[next] {
                    visited[next] = true;
                    stack.push(next);
                }
            }
            if column + 1 < width {
                let next = index + 1;
                if grid[next] && !visited[next] {
                    visited[next] = true;
                    stack.push(next);
                }
            }
            if row > 0 {
                let next = index - width;
                if grid[next] && !visited[next] {
                    visited[next] = true;
                    stack.push(next);
                }
            }
            if row + 1 < height {
                let next = index + width;
                if grid[next] && !visited[next] {
                    visited[next] = true;
                    stack.push(next);
                }
            }
        }
        if size > best {
            best = size;
        }
    }
    best
}

/// Parse `"1/250"`, `"1/1.6 s"`, `"0.5"` into seconds.
pub fn parse_shutter_secs(s: Option<&str>) -> Option<f64> {
    let raw = s?.trim().trim_matches('"').trim();
    let cleaned = raw.trim_end_matches('s').trim_end_matches(" s").trim();
    if let Some((num, den)) = cleaned.split_once('/') {
        let n: f64 = num.trim().parse().ok()?;
        let d: f64 = den.trim().parse().ok()?;
        if d > 0.0 { Some(n / d) } else { None }
    } else {
        cleaned.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    fn make_gray(w: u32, h: u32, fill: impl Fn(u32, u32) -> u8) -> GrayImage {
        let mut img = GrayImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                img.put_pixel(x, y, Luma([fill(x, y)]));
            }
        }
        img
    }

    fn checker(scale: u32) -> impl Fn(u32, u32) -> u8 {
        move |x, y| {
            if ((x / scale) ^ (y / scale)) & 1 == 0 {
                0
            } else {
                255
            }
        }
    }

    #[test]
    fn flat_image_is_blurry() {
        let img = make_gray(512, 384, |_, _| 128);
        let r = compute_blur(&img, None);
        assert!(r.is_blurry, "flat image should be blurry");
        assert!(r.max_tile_variance < SHARP_THRESHOLD);
        assert!(r.sharp_tile_fraction < 0.01);
    }

    #[test]
    fn sharp_checker_is_not_blurry() {
        let img = make_gray(512, 384, checker(8));
        let r = compute_blur(&img, None);
        assert!(!r.is_blurry);
        assert!(r.sharp_tile_fraction > 0.5);
        assert!(r.max_tile_variance > SHARP_THRESHOLD * 5.0);
    }

    #[test]
    fn sharp_subject_on_bokeh_background_is_kept() {
        let img = make_gray(512, 384, |x, y| {
            if (208..304).contains(&x) && (144..240).contains(&y) {
                checker(4)(x, y)
            } else {
                128
            }
        });
        let r = compute_blur(&img, None);
        assert!(
            r.max_tile_variance > SHARP_THRESHOLD * 5.0,
            "expected a sharp tile, got max={}",
            r.max_tile_variance
        );
        assert!(
            !r.is_blurry,
            "max={}, frac={}",
            r.max_tile_variance, r.sharp_tile_fraction
        );
    }

    #[test]
    fn wide_aperture_lowers_sharp_fraction_bar() {
        let img = make_gray(512, 384, |x, y| {
            if (224..288).contains(&x) && (160..224).contains(&y) {
                checker(4)(x, y)
            } else {
                128
            }
        });
        let exif = ExifIntent {
            aperture: Some(1.8),
            focal_length_mm: Some(85.0),
            shutter_speed: Some("1/250".into()),
        };
        let r = compute_blur(&img, Some(&exif));
        assert!(r.bokeh_likely);
        assert!(!r.is_blurry);
    }

    #[test]
    fn shake_risk_from_long_exposure() {
        let exif = ExifIntent {
            aperture: Some(5.6),
            focal_length_mm: Some(200.0),
            shutter_speed: Some("1/30".into()),
        };
        let (bokeh, shake) = exif.intent();
        assert!(!bokeh);
        assert!(shake, "1/30s @ 200mm should flag shake risk");
    }

    #[test]
    fn shutter_parse() {
        assert_eq!(parse_shutter_secs(Some("1/250")), Some(1.0 / 250.0));
        assert_eq!(parse_shutter_secs(Some("1/250 s")), Some(1.0 / 250.0));
        assert_eq!(parse_shutter_secs(Some("0.5")), Some(0.5));
        assert_eq!(parse_shutter_secs(Some("\"1/8000\"")), Some(1.0 / 8000.0));
        assert_eq!(parse_shutter_secs(None), None);
    }

    #[test]
    fn connected_cluster_counts_four_ways_only() {
        let grid = vec![true, true, false, true, false, false, false, false, true];
        assert_eq!(largest_cluster_size(&grid, 3, 3), 3);
    }
}
