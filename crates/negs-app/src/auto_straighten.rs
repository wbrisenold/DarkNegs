//! Auto straighten from straight lines (`AutoStraighten.swift`): the portable
//! edge vote. Mac asks Vision for a horizon first and falls back to the vote;
//! Linux has no Vision, so it always votes. That deviation is deliberate.
//!
//! Each candidate angle projects near-axis edge energy onto the axis. The
//! edges of one line stack into one bin, so straight structure shows a sharp
//! spike and its angle is the sharpest one. Accumulated energy, not one vote
//! per edge, keeps stair-stepped and anti-aliased edges on the whole line.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// The correction is offered within this many degrees of level.
const LIMIT: f64 = 15.0;
const STEP: f64 = 0.25;
/// How much sharper than the middle angle the best one must be, and how
/// many near-axis edges there must be, to believe in a proposal.
const CONFIDENCE: f64 = 1.4;
const LEAST_EDGES: usize = 120;
const REDUCED: usize = 512;
/// Past this a correction is not a level nudge; texture can fake one near
/// the search limit, so decline instead of turning the photograph.
const MAX_PROPOSAL: f64 = 12.0;

/// The clockwise correction in degrees, or None when no line is clear.
pub fn angle(gray: &[u8], width: usize, height: usize) -> Option<f64> {
    if width < 64 || height < 64 || gray.len() < width * height {
        return None;
    }
    let mut edges: Vec<(f64, f64, f64)> = Vec::new();
    for y in 2..height - 2 {
        for x in 2..width - 2 {
            let gx = gray[y * width + x + 2] as i32 - gray[y * width + x - 2] as i32;
            let gy = gray[(y + 2) * width + x] as i32 - gray[(y - 2) * width + x] as i32;
            let weight = (gx.abs() + gy.abs()) as f64;
            if weight < 40.0 {
                continue;
            }
            // A line's direction, with its 90° complement folded onto it:
            // a vertical and a horizontal edge both say how far from an axis
            // the photograph is turned. Only near-axis edges can.
            let mut direction = (gy as f64).atan2(gx as f64) + FRAC_PI_2;
            while direction > FRAC_PI_2 {
                direction -= PI;
            }
            while direction < -FRAC_PI_2 {
                direction += PI;
            }
            if direction > FRAC_PI_4 {
                direction -= FRAC_PI_2;
            }
            if direction < -FRAC_PI_4 {
                direction += FRAC_PI_2;
            }
            if direction.abs() > 20.0_f64.to_radians() {
                continue;
            }
            edges.push((x as f64, y as f64, weight));
        }
    }
    if edges.len() < LEAST_EDGES {
        return None;
    }

    let diagonal = (width as f64).hypot(height as f64).round() as usize + 2;
    let mut bins = vec![0.0; diagonal];
    let mut scores = Vec::new();
    let (mut best_score, mut best) = (f64::NEG_INFINITY, 0usize);
    let mut candidate = -LIMIT;
    while candidate <= LIMIT + 1e-9 {
        bins.fill(0.0);
        let (s, c) = candidate.to_radians().sin_cos();
        for &(x, y, weight) in &edges {
            let bin = (x * s + y * c).round();
            if bin >= 0.0 && (bin as usize) < bins.len() {
                bins[bin as usize] += weight;
            }
        }
        // The spike over the average bin: lines aligned with the axis make
        // one bin far brighter, where misaligned ones smear across many.
        let mean = bins.iter().sum::<f64>() / bins.len() as f64;
        let score = if mean > 0.0 { bins.iter().copied().fold(0.0, f64::max) / mean } else { 0.0 };
        scores.push(score);
        if score > best_score {
            best_score = score;
            best = scores.len() - 1;
        }
        candidate += STEP;
    }
    let mut sorted = scores.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    if median <= 0.0 || best_score < median * CONFIDENCE {
        return None;
    }
    // Between samples: a parabola through the peak and its neighbours.
    let mut refined = -LIMIT + best as f64 * STEP;
    if best > 0 && best < scores.len() - 1 {
        let (before, peak, after) = (scores[best - 1], scores[best], scores[best + 1]);
        let curvature = before - 2.0 * peak + after;
        if curvature < 0.0 {
            let offset = 0.5 * (before - after) / curvature;
            refined += offset.clamp(-1.0, 1.0) * STEP;
        }
    }
    if refined.abs() > MAX_PROPOSAL {
        return None;
    }
    Some((refined * 10.0).round() / 10.0)
}

/// The red channel reduced to at most 512 px on its long side, as the Mac
/// reduces its CIImage. `rgba` is the shown photograph in display values.
pub fn from_rgba(rgba: &[u8], width: usize, height: usize) -> Option<f64> {
    if width < 64 || height < 64 || rgba.len() < width * height * 4 {
        return None;
    }
    let scale = (width.max(height) as f64 / REDUCED as f64).min(1.0);
    let w = ((width as f64 * scale).round() as usize).max(1);
    let h = ((height as f64 * scale).round() as usize).max(1);
    let mut gray = vec![0u8; w * h];
    for y in 0..h {
        let sy = (((y as f64 + 0.5) * height as f64 / h as f64) as usize).min(height - 1);
        for x in 0..w {
            let sx = (((x as f64 + 0.5) * width as f64 / w as f64) as usize).min(width - 1);
            gray[y * w + x] = rgba[(sy * width + sx) * 4];
        }
    }
    angle(&gray, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bright lines turned clockwise by `degrees`; the correction is their
    /// negation because the crop's positive angle turns clockwise.
    fn tilted_lines(size: usize, degrees: f64) -> Vec<u8> {
        let theta = degrees.to_radians();
        let (sin, cos) = theta.sin_cos();
        let mut gray = vec![20u8; size * size];
        for y in 0..size {
            for x in 0..size {
                let d = -(x as f64) * sin + (y as f64) * cos;
                if (d.rem_euclid(40.0) - 20.0).abs() < 2.0 {
                    gray[y * size + x] = 235;
                }
            }
        }
        gray
    }

    #[test]
    fn a_tilted_line_returns_its_level_correction() {
        let proposal = angle(&tilted_lines(320, 10.0), 320, 320).expect("a clear line");
        assert!((proposal + 10.0).abs() <= 1.0, "{proposal}");
        let upright = angle(&tilted_lines(320, 0.0), 320, 320);
        assert!(upright.is_none_or(|a| a.abs() <= 0.5), "{upright:?}");
    }

    #[test]
    fn flat_or_small_images_offer_nothing() {
        assert_eq!(angle(&vec![0u8; 200 * 200], 200, 200), None);
        assert_eq!(angle(&[0u8; 40], 40, 1), None);
        assert_eq!(from_rgba(&vec![0u8; 64 * 64 * 4], 64, 64), None);
    }

    /// A 30° tilt is not a level nudge; alias edges can fake a near-limit
    /// angle, so the estimator must decline.
    #[test]
    fn a_large_tilt_is_not_proposed() {
        assert_eq!(angle(&tilted_lines(320, 30.0), 320, 320), None);
    }

    /// Random texture has no line to stack; it must not propose an angle.
    #[test]
    fn random_texture_offers_nothing() {
        let size = 320;
        let mut seed = 1u32;
        let mut gray = Vec::with_capacity(size * size);
        for _ in 0..size * size {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
            gray.push((seed >> 16) as u8);
        }
        assert_eq!(angle(&gray, size, size), None);
    }
}
