//! Tile-grid blur analysis, translated from OpenPhotoCull `compute_blur`.
//!
//! Each 64 px tile accumulates the Laplacian sum and sum of squares, so the
//! whole frame and every tile come from one pass. A strong sharp region
//! rescues a globally soft frame: that is what keeps shallow-DOF work.

use image::GrayImage;

use crate::types::BlurResult;

/// Sharpness threshold: a tile or frame below this is globally soft.
pub const SHARP_THRESHOLD: f64 = 100.0;
/// Analysis tile edge in pixels: ~16×N tiles at 1024 px.
pub const TILE_SIZE: usize = 64;
/// Edge tiles smaller than this are too small to mean anything.
pub const MIN_TILE_PIXELS: u32 = (TILE_SIZE * TILE_SIZE / 4) as u32;

/// What the intent flags need from EXIF.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExifIntent {
    pub aperture: Option<f64>,
    pub focal_length_mm: Option<f64>,
    pub shutter_speed: Option<String>,
}

impl ExifIntent {
    fn intent(&self) -> (bool, bool) {
        let bokeh_likely = match (self.aperture, self.focal_length_mm) {
            (Some(a), _) if a < 2.8 => true,
            (Some(a), Some(f)) if a < 4.0 && f >= 70.0 => true,
            _ => false,
        };
        let shake_risk = match (parse_shutter_secs(self.shutter_speed.as_deref()), self.focal_length_mm) {
            (Some(s), Some(f)) if f > 0.0 => s * f > 1.0,
            _ => false,
        };
        (bokeh_likely, shake_risk)
    }
}

pub fn compute_blur(gray: &GrayImage, exif: Option<&ExifIntent>) -> BlurResult {
    let (w, h) = (gray.width() as usize, gray.height() as usize);
    if w < 3 || h < 3 {
        return blurry_defaults();
    }

    let pixels = gray.as_raw();
    let tiles_x = w.div_ceil(TILE_SIZE);
    let tiles_y = h.div_ceil(TILE_SIZE);
    let n_tiles = tiles_x * tiles_y;
    let mut tile_sum = vec![0.0f64; n_tiles];
    let mut tile_sum_sq = vec![0.0f64; n_tiles];
    let mut tile_count = vec![0u32; n_tiles];

    for ty in 0..tiles_y {
        let y_start = (ty * TILE_SIZE).max(1);
        let y_end = ((ty + 1) * TILE_SIZE).min(h - 1);
        if y_start >= y_end {
            continue;
        }
        for tx in 0..tiles_x {
            let x_start = (tx * TILE_SIZE).max(1);
            let x_end = ((tx + 1) * TILE_SIZE).min(w - 1);
            if x_start >= x_end {
                continue;
            }
            let mut sum = 0.0f64;
            let mut sum_sq = 0.0f64;
            let mut count = 0u32;
            for y in y_start..y_end {
                let row = y * w;
                let row_above = (y - 1) * w;
                let row_below = (y + 1) * w;
                for x in x_start..x_end {
                    let center = pixels[row + x] as f64;
                    let top = pixels[row_above + x] as f64;
                    let bottom = pixels[row_below + x] as f64;
                    let left = pixels[row + (x - 1)] as f64;
                    let right = pixels[row + (x + 1)] as f64;
                    let laplacian = top + bottom + left + right - 4.0 * center;
                    sum += laplacian;
                    sum_sq += laplacian * laplacian;
                    count += 1;
                }
            }
            let ti = ty * tiles_x + tx;
            tile_sum[ti] = sum;
            tile_sum_sq[ti] = sum_sq;
            tile_count[ti] = count;
        }
    }

    let global_count: u64 = tile_count.iter().map(|&c| c as u64).sum();
    if global_count == 0 {
        return blurry_defaults();
    }
    let global_sum: f64 = tile_sum.iter().sum();
    let global_sum_sq: f64 = tile_sum_sq.iter().sum();
    let global_mean = global_sum / global_count as f64;
    let global_variance = (global_sum_sq / global_count as f64) - (global_mean * global_mean);

    let mut tile_vars: Vec<f64> = (0..tile_sum.len())
        .filter(|&i| tile_count[i] >= MIN_TILE_PIXELS)
        .map(|i| {
            let n = tile_count[i] as f64;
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

    let mean_tile_variance = tile_vars.iter().sum::<f64>() / tile_vars.len() as f64;
    let max_tile_variance = tile_vars.iter().cloned().fold(0.0f64, f64::max);
    let p95_idx = ((tile_vars.len() as f64 * 0.95) as usize).min(tile_vars.len() - 1);
    tile_vars.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95_tile_variance = tile_vars[p95_idx];

    let sharp_grid: Vec<bool> = (0..tile_sum.len())
        .map(|i| {
            if tile_count[i] < MIN_TILE_PIXELS {
                return false;
            }
            let n = tile_count[i] as f64;
            let m = tile_sum[i] / n;
            ((tile_sum_sq[i] / n) - (m * m)) >= SHARP_THRESHOLD
        })
        .collect();

    let sharp_count = sharp_grid.iter().filter(|&&s| s).count();
    let total_valid = (0..tile_count.len())
        .filter(|&i| tile_count[i] >= MIN_TILE_PIXELS)
        .count()
        .max(1);
    let sharp_tile_fraction = sharp_count as f64 / total_valid as f64;
    let largest_sharp_cluster =
        largest_cluster_size(&sharp_grid, tiles_x, tiles_y) as f64 / total_valid as f64;

    let (bokeh_likely, shake_risk) = exif.map(ExifIntent::intent).unwrap_or((false, false));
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
pub fn largest_cluster_size(grid: &[bool], w: usize, h: usize) -> usize {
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
        while let Some(i) = stack.pop() {
            size += 1;
            let x = i % w;
            let y = i / w;
            if x > 0 {
                let n = i - 1;
                if grid[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
            if x + 1 < w {
                let n = i + 1;
                if grid[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
            if y > 0 {
                let n = i - w;
                if grid[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
            if y + 1 < h {
                let n = i + w;
                if grid[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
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
        move |x, y| if ((x / scale) ^ (y / scale)) & 1 == 0 { 0 } else { 255 }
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
        assert!(!r.is_blurry, "max={}, frac={}", r.max_tile_variance, r.sharp_tile_fraction);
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
