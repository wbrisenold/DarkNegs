//! Highlight reconstruction after Zhang and Brainard, "Estimation of saturated
//! pixel values in digital color imaging": a clipped channel is estimated from
//! the channels that did not clip, using the local channel ratios learned from
//! nearby unclipped pixels. Fully clipped pixels take their tint from nearby
//! pixels that still kept a channel.
//!
//! Works on scene-linear RGB with each channel's clip ceiling. Returns without
//! allocating when no channel comes near clipping.

use rayon::prelude::*;

/// A channel starts to be estimated at this share of its ceiling.
const START: f32 = 0.90;
/// Fully estimated at this share.
const FULL: f32 = 0.985;
/// Pixels darker than this share are too noisy to learn from.
const LEARN_FLOOR: f32 = 0.2;
/// Pixels this close to clipping are left out of the local ratio.
const KEEP_CLEAR: usize = 2;
/// Estimate re-runs so two clipped channels settle.
const PASSES: usize = 3;
/// Colour left when every channel reaches its ceiling.
const MIN_COLOUR: f32 = 0.35;
/// Headroom an unclipped channel needs to keep all its colour.
const COLOUR_HEADROOM: f32 = 0.3;
/// Spread of nearby tint ratios that still counts as one colour.
const TINT_SPREAD: f32 = 0.25;
const TINT_STRENGTH: f32 = 0.5;
const TINT_DISAGREE: (f32, f32) = (0.25, 0.6);

fn ease(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn cbrt0(value: f32) -> f32 {
    if value > 0.0 { value.cbrt() } else { 0.0 }
}

fn from_others(roots: [f32; 3], k: usize) -> f32 {
    let mean = f32::midpoint(roots[(k + 1) % 3], roots[(k + 2) % 3]);
    mean * mean * mean
}

fn amounts(c: [f32; 3], clip: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| ease(START * clip[k], FULL * clip[k], c[k]))
}

struct Corrections {
    cell: usize,
    w: usize,
    h: usize,
    value: Vec<[f32; 3]>,
}

impl Corrections {
    fn build(cell: usize, w: usize, h: usize, weight: Vec<[f32; 3]>, sum: Vec<[f32; 3]>) -> Self {
        let mut levels = vec![(w, h, weight, sum)];
        while levels.last().is_some_and(|level| level.0 > 1 || level.1 > 1) {
            let (lw, lh, lwt, lsum) = levels.last().expect("levels starts non-empty and grows each pass");
            let (nw, nh) = (lw.div_ceil(2), lh.div_ceil(2));
            let mut nwt = vec![[0.0f32; 3]; nw * nh];
            let mut nsum = vec![[0.0f32; 3]; nw * nh];
            for y in 0..*lh {
                for x in 0..*lw {
                    let (i, j) = (y * lw + x, (y / 2) * nw + x / 2);
                    for k in 0..3 {
                        nwt[j][k] += lwt[i][k];
                        nsum[j][k] += lsum[i][k];
                    }
                }
            }
            levels.push((nw, nh, nwt, nsum));
        }
        let top = levels.last().expect("levels always has a top entry");
        let mut value: Vec<[f32; 3]> = top
            .2
            .iter()
            .zip(&top.3)
            .map(|(wt, sum)| {
                std::array::from_fn(|k| if wt[k] > 0.0 { sum[k] / wt[k] } else { 0.0 })
            })
            .collect();
        let mut enough = 0.25 * (cell * cell) as f32 * 4f32.powi(levels.len() as i32 - 1);
        let mut vw = top.0;
        for (lw, lh, lwt, lsum) in levels.iter().rev().skip(1) {
            enough /= 4.0;
            let coarse = &value;
            let (cw, ch) = (vw, coarse.len() / vw);
            let next: Vec<[f32; 3]> = (0..lw * lh)
                .map(|i| {
                    let (x, y) = (i % lw, i / lw);
                    let up = sample(
                        coarse,
                        cw,
                        ch,
                        (x as f32 + 0.5) * cw as f32 / *lw as f32 - 0.5,
                        (y as f32 + 0.5) * ch as f32 / *lh as f32 - 0.5,
                    );
                    std::array::from_fn(|k| {
                        if lwt[i][k] > 0.0 {
                            let own = lsum[i][k] / lwt[i][k];
                            up[k] + (own - up[k]) * (lwt[i][k] / enough).min(1.0)
                        } else {
                            up[k]
                        }
                    })
                })
                .collect();
            value = next;
            vw = *lw;
        }
        Corrections { cell, w, h, value }
    }

    fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let c = self.cell as f32;
        sample(
            &self.value,
            self.w,
            self.h,
            (x as f32 + 0.5) / c - 0.5,
            (y as f32 + 0.5) / c - 0.5,
        )
    }
}

fn sample(grid: &[[f32; 3]], w: usize, h: usize, x: f32, y: f32) -> [f32; 3] {
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (a, b, c, d) = (
        grid[y0 * w + x0],
        grid[y0 * w + x1],
        grid[y1 * w + x0],
        grid[y1 * w + x1],
    );
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * fx;
        let bottom = c[k] + (d[k] - c[k]) * fx;
        top + (bottom - top) * fy
    })
}

fn near_clipping(width: usize, height: usize, cam: &[[f32; 3]], clip: [f32; 3]) -> Vec<u8> {
    let own: Vec<u8> = cam
        .par_iter()
        .map(|c| {
            let b = (0..3).fold(0u8, |b, k| if c[k] >= START * clip[k] { b | 1 << k } else { b });
            if b == 7 { 15 } else { b }
        })
        .collect();
    let r = KEEP_CLEAR;
    let across: Vec<u8> = (0..width * height)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % width, i / width);
            (x.saturating_sub(r)..(x + r + 1).min(width)).fold(0, |b, xx| b | own[y * width + xx])
        })
        .collect();
    (0..width * height)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % width, i / width);
            (y.saturating_sub(r)..(y + r + 1).min(height)).fold(0, |b, yy| b | across[yy * width + x])
        })
        .collect()
}

fn learn(
    width: usize,
    height: usize,
    cell: usize,
    sample: impl Fn(usize) -> ([f32; 3], [f32; 3]) + Sync,
) -> Corrections {
    let (gw, gh) = (width.div_ceil(cell), height.div_ceil(cell));
    let (weight, sum): (Vec<[f32; 3]>, Vec<[f32; 3]>) = (0..gw * gh)
        .into_par_iter()
        .map(|g| {
            let (cx, cy) = (g % gw, g / gw);
            let (mut wt, mut sum) = ([0.0f32; 3], [0.0f32; 3]);
            for y in cy * cell..((cy + 1) * cell).min(height) {
                for x in cx * cell..((cx + 1) * cell).min(width) {
                    let (w, v) = sample(y * width + x);
                    for k in 0..3 {
                        wt[k] += w[k];
                        sum[k] += w[k] * v[k];
                    }
                }
            }
            (wt, sum)
        })
        .unzip();
    Corrections::build(cell, gw, gh, weight, sum)
}

fn estimate(c: [f32; 3], clip: [f32; 3], fix: [f32; 3]) -> [f32; 3] {
    let amount = amounts(c, clip);
    if amount.iter().all(|&a| a == 0.0) {
        return c;
    }
    let mut p = c;
    for _ in 0..PASSES {
        let roots = p.map(cbrt0);
        p = std::array::from_fn(|k| {
            if amount[k] == 0.0 {
                return c[k];
            }
            let estimate = (from_others(roots, k) * fix[k].exp()).max(c[k]);
            c[k] + (estimate - c[k]) * amount[k]
        });
    }
    let headroom = (0..3)
        .filter(|&k| c[k] < FULL * clip[k])
        .map(|k| 1.0 - c[k] / clip[k])
        .fold(0.0f32, f32::max);
    let keep = MIN_COLOUR + (1.0 - MIN_COLOUR) * ease(0.0, COLOUR_HEADROOM, headroom);
    let grey = (p[0] + p[1] + p[2]) / 3.0;
    std::array::from_fn(|k| {
        if amount[k] == 0.0 {
            return p[k];
        }
        let faded = (grey + (p[k] - grey) * keep).max(c[k]);
        c[k] + (faded - c[k]) * amount[k]
    })
}

/// Rebuilds clipped channels in place. `rgb` is interleaved RGB; `clip` each
/// channel's ceiling. Returns true when any pixel changed.
pub fn reconstruct_rgb(width: usize, height: usize, rgb: &mut [f32], clip: [f32; 3]) -> bool {
    if width == 0 || height == 0 || rgb.len() < width * height * 3 {
        return false;
    }
    let near_clip = rgb
        .par_chunks_exact(3)
        .any(|pixel| (0..3).any(|k| pixel[k] >= START * clip[k]));
    if !near_clip {
        return false;
    }
    let cam: Vec<[f32; 3]> = rgb
        .par_chunks_exact(3)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let near = near_clipping(width, height, &cam, clip);
    let cell = (width.max(height) / 1024).clamp(1, 8);
    let corrections = learn(width, height, cell, |i| {
        let c = cam[i];
        let roots = c.map(cbrt0);
        let (mut wt, mut v) = ([0.0f32; 3], [0.0f32; 3]);
        for k in 0..3 {
            let share = c[k] / clip[k];
            let others = from_others(roots, k);
            if near[i] & (1 << k) == 0 && share > LEARN_FLOOR && others > 0.0 {
                wt[k] = share * share;
                v[k] = (c[k] / others).ln();
            }
        }
        (wt, v)
    });
    let mut out: Vec<[f32; 3]> = (0..width * height)
        .into_par_iter()
        .map(|i| estimate(cam[i], clip, corrections.at(i % width, i / width)))
        .collect();
    let blown = |c: [f32; 3]| {
        (0..3)
            .map(|k| ease(START * clip[k], FULL * clip[k], c[k]))
            .fold(1.0f32, f32::min)
    };
    if cam.par_iter().any(|&c| blown(c) > 0.0) {
        let tints = learn(width, height, cell, |i| {
            let p = out[i];
            if near[i] & 8 != 0
                || near[i] & 7 == 0
                || (0..3).filter(|&k| cam[i][k] >= START * clip[k]).count() != 1
                || p.iter().any(|&v| v <= 0.0)
            {
                return ([0.0; 3], [0.0; 3]);
            }
            let (rg, bg) = ((p[0] / p[1]).ln(), (p[2] / p[1]).ln());
            let spread = (rg.max(bg).max(0.0) - rg.min(bg).min(0.0)) / TINT_SPREAD;
            let w = 1.0 / (1.0 + spread * spread);
            ([w, w, 0.0], [rg, bg, 0.0])
        });
        out.par_iter_mut().enumerate().for_each(|(i, p)| {
            let c = cam[i];
            let full = blown(c);
            if full <= 0.0 {
                return;
            }
            let [rg, bg, _] = tints.at(i % width, i / width);
            let spread = rg.max(bg).max(0.0) - rg.min(bg).min(0.0);
            let strength = TINT_STRENGTH * (1.0 - ease(TINT_DISAGREE.0, TINT_DISAGREE.1, spread));
            let tint = [(rg * strength).exp(), 1.0, (bg * strength).exp()];
            let level = (0..3)
                .map(|k| c[k] / tint[k])
                .fold((p[0] + p[1] + p[2]) / (tint[0] + tint[1] + tint[2]), f32::max);
            *p = std::array::from_fn(|k| p[k] + (level * tint[k] - p[k]) * full);
        });
    }
    for (pixel, rebuilt) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(&out) {
        pixel[0] = rebuilt[0];
        pixel[1] = rebuilt[1];
        pixel[2] = rebuilt[2];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stick() -> (usize, usize, Vec<f32>, [f32; 3]) {
        let clip = [2.33, 1.0, 1.46];
        let (w, h) = (64, 64);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for i in 0..w * h {
            let (x, y) = ((i % w) as f32 - 32.0, (i / w) as f32 - 32.0);
            let r = (x * x + y * y).sqrt();
            let brightness = 3.0 * (-r / 12.0).exp() + 0.05;
            let values = [0.35 * brightness, brightness, 0.6 * brightness];
            for k in 0..3 {
                rgb.push(values[k].min(clip[k]));
            }
        }
        (w, h, rgb, clip)
    }

    #[test]
    fn untouched_without_highlights() {
        let clip = [2.0, 1.0, 1.5];
        let mut rgb = vec![0.5f32; 16 * 3];
        assert!(!reconstruct_rgb(4, 4, &mut rgb, clip));
    }

    #[test]
    #[expect(
        clippy::chunks_exact_to_as_chunks,
        reason = "test compares a 3-channel image with chunks_exact"
    )]
    fn clipped_channels_rise_and_keep_colour() {
        let (w, h, mut rgb, clip) = stick();
        let before = rgb.clone();
        assert!(reconstruct_rgb(w, h, &mut rgb, clip));
        for (c, o) in before.as_chunks::<3>().0.iter().zip(rgb.chunks_exact(3)) {
            for k in 0..3 {
                assert!(o[k] >= c[k] - 1e-5, "{c:?} -> {o:?}");
            }
        }
        let centre = &rgb[(32 * w + 32) * 3..(32 * w + 32) * 3 + 3];
        assert!(centre[1] > centre[0] * 1.05, "centre went grey: {centre:?}");
    }
}
