//! `d6d3dd76`'s mark rasteriser, kept as the fidelity reference: every mark the
//! app draws must come out of the current one as the same BGRA. Test-only.
#![allow(dead_code)]

use super::SUB;

/// One colour's polygons, filled nonzero, optionally over a dark halo.
pub struct Layer {
    pub polys: Vec<Vec<(f32, f32)>>,
    pub color: [f32; 4],
    pub halo: bool,
}

/// Rasterises `layers` over the DIP rect at `origin` of `extent` at `scale`.
/// The halos of every layer that has one are one blur, under all fills.
pub fn render(
    layers: &[Layer],
    origin: (f32, f32),
    extent: (f32, f32),
    scale: f32,
) -> Option<(Vec<u8>, usize, usize)> {
    let (w, h) = (
        (extent.0 * scale).ceil().max(1.0) as usize,
        (extent.1 * scale).ceil().max(1.0) as usize,
    );
    if w * h > 4096 * 4096 {
        return None;
    }
    let to_px = |p: &Vec<(f32, f32)>| -> Vec<(f32, f32)> {
        p.iter()
            .map(|&(x, y)| ((x - origin.0) * scale, (y - origin.1) * scale))
            .collect()
    };
    let covers: Vec<Vec<f32>> = layers
        .iter()
        .map(|l| coverage(&l.polys.iter().map(to_px).collect::<Vec<_>>(), w, h))
        .collect();
    let image = |bgra: Vec<u8>| (bgra, w, h);
    // One colour and no halo (the boxes): the colour at the coverage's strength.
    if layers.len() == 1 && !layers[0].halo {
        let c = layers[0].color;
        let (r, g, b) = (
            (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        let mut bgra = vec![0u8; w * h * 4];
        let mut any = false;
        for (p, &v) in bgra.chunks_exact_mut(4).zip(&covers[0]) {
            if v > 0.0 {
                any = true;
                p.copy_from_slice(&[b, g, r, ((v.min(1.0) * c[3]) * 255.0).round() as u8]);
            }
        }
        return any.then(|| image(bgra));
    }
    // Each pixel blended once and packed straight to BGRA: reading a coverage
    // row and writing a pixel row, rather than a full RGBA buffer per layer.
    let haloed: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].halo).collect();
    let halo = if haloed.is_empty() {
        None
    } else {
        let mut sum = vec![0f32; w * h];
        for &i in &haloed {
            for (s, c) in sum.iter_mut().zip(&covers[i]) {
                *s = (*s + c).min(1.0);
            }
        }
        let strength = haloed
            .iter()
            .map(|&i| layers[i].color[3])
            .fold(0.0f32, f32::max)
            .max(0.4);
        let halo = blur(&sum, w, h, (1.6 * scale).max(1.0));
        Some((halo, 0.62 * strength))
    };
    // Only the pixels a stroke or its halo reaches: a cross or a box covers
    // a small part of the frame, and the rest stays transparent.
    let mut seen = vec![false; w * h];
    let mut wet_px: Vec<u32> = Vec::new();
    if let Some((halo, _)) = &halo {
        for (i, &v) in halo.iter().enumerate() {
            if v > 0.0 {
                seen[i] = true;
                wet_px.push(i as u32);
            }
        }
    }
    for cov in &covers {
        for (i, &v) in cov.iter().enumerate() {
            if v > 0.0 && !seen[i] {
                seen[i] = true;
                wet_px.push(i as u32);
            }
        }
    }
    let mut bgra = vec![0u8; w * h * 4];
    let mut any = false;
    for &i in &wet_px {
        let i = i as usize;
        let px_ = &mut bgra[i * 4..i * 4 + 4];
        let mut a = [0f32; 4];
        let mut touched = false;
        if let Some((halo, alpha)) = &halo {
            let wet = halo[i] * alpha;
            if wet > 0.0 {
                a[3] = wet;
                touched = true;
            }
        }
        for (layer, cov) in layers.iter().zip(&covers) {
            let c = cov[i];
            if c <= 0.0 {
                continue;
            }
            let alpha = c.min(1.0) * layer.color[3];
            let keep = 1.0 - alpha;
            a[0] = layer.color[0] * alpha + a[0] * keep;
            a[1] = layer.color[1] * alpha + a[1] * keep;
            a[2] = layer.color[2] * alpha + a[2] * keep;
            a[3] = alpha + a[3] * keep;
            touched = true;
        }
        if !touched {
            continue;
        }
        let alpha = a[3].clamp(0.0, 1.0);
        if alpha <= 1.0 / 512.0 {
            continue;
        }
        any = true;
        let inv = 255.0 / alpha;
        px_[0] = (a[2] * inv).clamp(0.0, 255.0).round() as u8;
        px_[1] = (a[1] * inv).clamp(0.0, 255.0).round() as u8;
        px_[2] = (a[0] * inv).clamp(0.0, 255.0).round() as u8;
        px_[3] = (alpha * 255.0).round() as u8;
    }
    any.then(|| image(bgra))
}

/// Coverage of `polys` (pixel coordinates) on a `w` × `h` grid, nonzero.
fn coverage(polys: &[Vec<(f32, f32)>], w: usize, h: usize) -> Vec<f32> {
    let mut cov = vec![0f32; w * h];
    // Edges as (x0, y0, x1, y1, direction), top to bottom.
    let mut edges: Vec<(f32, f32, f32, f32, i32)> = vec![];
    for poly in polys {
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.1 - b.1).abs() < 1e-6 {
                continue;
            }
            if a.1 < b.1 {
                edges.push((a.0, a.1, b.0, b.1, 1))
            } else {
                edges.push((b.0, b.1, a.0, a.1, -1))
            }
        }
    }
    if edges.is_empty() {
        return cov;
    }
    let top = edges
        .iter()
        .map(|e| e.1)
        .fold(f32::INFINITY, f32::min)
        .max(0.0);
    let bottom = edges
        .iter()
        .map(|e| e.3)
        .fold(f32::NEG_INFINITY, f32::max)
        .min(h as f32);
    let weight = 1.0 / SUB as f32;
    let first = (top * SUB as f32).floor() as usize;
    let last = ((bottom * SUB as f32).ceil() as usize).min(h * SUB);
    if last <= first {
        return cov;
    }
    // An edge enters and leaves a sub-scanline: only the ones crossing the
    // sub-scanline are tested, not the whole outline for every sub-row.
    let mut entering: Vec<Vec<u32>> = vec![Vec::new(); last - first];
    let mut leaving = vec![0usize; edges.len()];
    for (i, &(_, y0, _, y1, _)) in edges.iter().enumerate() {
        let enter = ((y0 * SUB as f32).floor().max(0.0) as usize).clamp(first, last);
        leaving[i] = ((y1 * SUB as f32).ceil().max(0.0) as usize).clamp(first, last);
        if enter < last {
            entering[enter - first].push(i as u32);
        }
    }
    let mut active: Vec<u32> = Vec::with_capacity(16);
    let mut crossings: Vec<(f32, i32)> = Vec::with_capacity(16);
    for sub in first..last {
        let y = (sub as f32 + 0.5) / SUB as f32;
        active.retain(|&i| leaving[i as usize] > sub);
        active.extend_from_slice(&entering[sub - first]);
        crossings.clear();
        for &i in &active {
            let (x0, y0, x1, y1, dir) = edges[i as usize];
            if y >= y0 && y < y1 {
                crossings.push((x0 + (y - y0) * (x1 - x0) / (y1 - y0), dir));
            }
        }
        if crossings.len() < 2 {
            continue;
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let row = &mut cov[(sub / SUB) * w..(sub / SUB + 1) * w];
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding != 0 {
                span(row, pair[0].0, pair[1].0, weight);
            }
        }
    }
    cov
}

fn span(row: &mut [f32], a: f32, b: f32, weight: f32) {
    let w = row.len() as f32;
    let (a, b) = (a.clamp(0.0, w), b.clamp(0.0, w));
    if b <= a {
        return;
    }
    let (ia, ib) = (a.floor() as usize, b.floor() as usize);
    if ia == ib {
        let last = row.len() - 1;
        row[ia.min(last)] += (b - a) * weight;
        return;
    }
    row[ia] += (ia as f32 + 1.0 - a) * weight;
    let end = ib.min(row.len());
    for v in &mut row[ia + 1..end] {
        *v += weight;
    }
    if ib < row.len() {
        row[ib] += (b - ib as f32) * weight;
    }
}

/// Three box blurs of `radius` px (close to a Gaussian), worked only over
/// the box round what's covered (a cross's strokes, a row of stars).
fn blur(src: &[f32], w: usize, h: usize, radius: f32) -> Vec<f32> {
    let r = radius.round().max(1.0) as usize;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if src[y * w + x] > 0.0 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 {
        return vec![0.0; w * h];
    }
    let pad = 3 * r;
    let (x0, y0, x1, y1) = (
        x0.saturating_sub(pad),
        y0.saturating_sub(pad),
        (x1 + pad).min(w),
        (y1 + pad).min(h),
    );
    let (bw, bh) = (x1 - x0, y1 - y0);
    let mut a: Vec<f32> = (0..bh)
        .flat_map(|y| src[(y0 + y) * w + x0..(y0 + y) * w + x1].iter().copied())
        .collect();
    let mut b = vec![0f32; a.len()];
    for _ in 0..3 {
        box_pass_rows(&a, &mut b, bw, bh, r);
        box_pass_cols(&b, &mut a, bw, bh, r);
    }
    let mut out = vec![0f32; w * h];
    for y in 0..bh {
        out[(y0 + y) * w + x0..(y0 + y) * w + x1].copy_from_slice(&a[y * bw..(y + 1) * bw]);
    }
    out
}

/// Across each row, a running sum: O(r + w) a row.
fn box_pass_rows(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let norm = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let (src, dst) = (&src[y * w..(y + 1) * w], &mut dst[y * w..(y + 1) * w]);
        let mut sum = 0f32;
        for &v in src.iter().take(r + 1) {
            sum += v;
        }
        for (x, d) in dst.iter_mut().enumerate() {
            *d = sum * norm;
            if x + r + 1 < w {
                sum += src[x + r + 1];
            }
            if x >= r {
                sum -= src[x - r];
            }
        }
    }
}

/// Down each column the same, whole rows at a time so reads stay sequential
/// (a column-at-a-time pass misses the cache on every pixel of a tall sprite).
fn box_pass_cols(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut sum = vec![0f32; w];
    for y in 0..=r.min(h - 1) {
        for (s, &v) in sum.iter_mut().zip(&src[y * w..(y + 1) * w]) {
            *s += v;
        }
    }
    for y in 0..h {
        for (d, &s) in dst[y * w..(y + 1) * w].iter_mut().zip(&sum) {
            *d = s * norm;
        }
        if y + r + 1 < h {
            for (s, &v) in sum.iter_mut().zip(&src[(y + r + 1) * w..(y + r + 2) * w]) {
                *s += v;
            }
        }
        if y >= r {
            for (s, &v) in sum.iter_mut().zip(&src[(y - r) * w..(y - r + 1) * w]) {
                *s -= v;
            }
        }
    }
}
