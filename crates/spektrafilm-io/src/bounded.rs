//! Bounded preview sizes and area downsampling. RAW development is `FlashRaw`.

use rayon::prelude::*;
use spektrafilm_math::{
    image::ImageBuf,
    precision::{Scalar, from_f32, to_f32},
};

/// Kept-size policy copied deliberately, not a refactor of the default path.
pub fn kept_size(width: u32, height: u32, max_dim: u32, max_pixels: f64) -> (u32, u32) {
    let (long, short) = (f64::from(width.max(height)), f64::from(width.min(height)));
    let mut side = if max_dim == 0 {
        long
    } else {
        long.min(f64::from(max_dim))
    };
    if max_pixels > 0.0 && side * side * short / long > max_pixels {
        side = (max_pixels * long / short).sqrt().floor();
    }
    let scale = (side / long).min(1.0);
    (
        ((f64::from(width) * scale).round() as u32).clamp(1, width),
        ((f64::from(height) * scale).round() as u32).clamp(1, height),
    )
}

type Spans = Vec<(usize, Vec<f32>)>;

fn spans(src: usize, dst: usize) -> Spans {
    let scale = src as f64 / dst as f64;
    (0..dst)
        .map(|i| {
            let (a, b) = (i as f64 * scale, ((i + 1) as f64 * scale).min(src as f64));
            let first = a.floor() as usize;
            let weights = (first..(b.ceil() as usize).min(src))
                .map(|j| ((b.min(j as f64 + 1.0) - a.max(j as f64)) / scale) as f32)
                .collect();
            (first, weights)
        })
        .collect()
}

/// Vertical sum in f32 first, then horizontal sum, with exactly
/// `preview::downsample_area`'s fractional spans.
fn reduce_rows(
    image: &ImageBuf,
    x: usize,
    y_origin: usize,
    columns: &Spans,
    rows: &[(usize, Vec<f32>)],
    output: &mut [Scalar],
) {
    let sw = columns.last().map_or(0, |(x, w)| x + w.len());
    output
        .par_chunks_mut(columns.len() * 3)
        .zip(rows.par_iter())
        .for_each(|(line, (y0, weights))| {
            let mut sum = vec![0f32; sw * 3];
            for (k, &w) in weights.iter().enumerate() {
                let start = ((y0 + k - y_origin) * image.width as usize + x) * 3;
                for (s, &v) in sum.iter_mut().zip(&image.data[start..start + sw * 3]) {
                    *s += w * to_f32(v);
                }
            }
            for (x, (x0, weights)) in columns.iter().enumerate() {
                let mut px = [0f32; 3];
                for (k, &w) in weights.iter().enumerate() {
                    for c in 0..3 {
                        px[c] += w * sum[(x0 + k) * 3 + c];
                    }
                }
                for c in 0..3 {
                    line[x * 3 + c] = from_f32(px[c]);
                }
            }
        });
}

pub(crate) fn downsample_reference(image: &ImageBuf, target: (u32, u32)) -> ImageBuf {
    let mut output = ImageBuf::from_data(
        target.0,
        target.1,
        vec![from_f32(0.0); target.0 as usize * target.1 as usize * 3],
    );
    reduce_rows(
        image,
        0,
        0,
        &spans(image.width as usize, target.0 as usize),
        &spans(image.height as usize, target.1 as usize),
        &mut output.data,
    );
    output
}
