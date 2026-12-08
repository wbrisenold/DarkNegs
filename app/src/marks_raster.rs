//! The strip's and grid's hand-drawn marks as cached sprites.
//!
//! GPUI 0.2.2 tessellates every `paint_path` with lyon on the CPU, each
//! frame: about 7 µs a polygon, so a sheet of rated, picked, selected
//! thumbnails scrolling at 60 fps would spend 15–20 ms a frame on stars
//! alone. Instead each mark group is rasterised once (nonzero winding, four
//! sub-scanlines per pixel with exact horizontal coverage, the halo a real
//! blur as Direct2D's) into a straight-alpha BGRA8 `RenderImage` at the
//! window's scale, and painted as one sprite per group per frame:
//!
//! - **stars**: a photograph's row, independent of the frame's size (so a
//!   Size slider drag reuses them);
//! - **cross**, **pick box**, **selection box**: at the frame's size.
//!
//! A sprite is made on the frame the mark is first needed and comes from the
//! cache after, so a mark is never drawn one way on one frame and another the
//! next: its ink, its anchor and its halo stay as they were as it warms in.
//! Sprites live in a bounded `Lru`; one let go is released from the atlas
//! through the same queue as thumbnails (`thumbs::release`).

use std::sync::Arc;

use gpui::{Bounds, Hsla, Pixels, Point, RenderImage, Rgba, Window, point, px, size};
use negs_app::sheet_rules::Lru;
use negs_marks::Pt;

use crate::color_display::bgra_to_render_image;
use crate::marks_gpui::BoxInk;

/// Sub-scanlines per pixel row.
const SUB: usize = 4;
/// How far a halo reaches past its mark, in DIPs.
const HALO_REACH: f32 = 4.0;

/// A mark group's sprite: its image and where it sits relative to the
/// anchor it was made for (DIPs).
pub struct Sprite {
    image: Option<Arc<RenderImage>>,
    pub offset: (f32, f32),
    pub size: (f32, f32),
}

impl Drop for Sprite {
    fn drop(&mut self) {
        if let Some(image) = self.image.take() {
            crate::thumbs::release(image);
        }
    }
}

impl Sprite {
    pub fn paint(&self, window: &mut Window, anchor: Point<Pixels>) {
        let Some(image) = &self.image else { return };
        let bounds = Bounds {
            origin: point(anchor.x + px(self.offset.0), anchor.y + px(self.offset.1)),
            size: size(px(self.size.0), px(self.size.1)),
        };
        let _ = window.paint_image(bounds, Default::default(), image.clone(), 0, false);
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    Stars { name: String, rating: u8, scale: u32, color: u32 },
    Cross { name: String, w: u32, h: u32, scale: u32, color: u32 },
    Box { kind: u8, name: String, w: u32, h: u32, scale: u32, color: u32 },
}

fn q(v: f32) -> u32 {
    (v * 4.0).round().max(0.0) as u32
}

fn color_key(c: Hsla) -> u32 {
    let r: Rgba = c.into();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b(r.r) << 24) | (b(r.g) << 16) | (b(r.b) << 8) | b(r.a)
}

fn rgba(c: Hsla) -> [f32; 4] {
    let r: Rgba = c.into();
    [r.r, r.g, r.b, r.a]
}

pub struct MarkSprites {
    lru: Lru<Key, Arc<Sprite>>,
    pub made: u64,
}

impl Default for MarkSprites {
    fn default() -> Self {
        Self { lru: Lru::new(96 << 20, 1500), made: 0 }
    }
}

impl MarkSprites {
    /// Everything goes (the theme or the window's scale changed).
    pub fn clear(&mut self) {
        self.lru.clear();
    }

    /// The mark's sprite, made if the cache hasn't one: `None` only for a
    /// mark too large to rasterise at all (`render`'s cap, beyond any library
    /// tile), which the caller draws as paths, as the Mac does.
    fn get_or_make(&mut self, key: Key, make: impl FnOnce() -> Option<Sprite>) -> Option<Arc<Sprite>> {
        if let Some(s) = self.lru.get(&key) {
            return Some(s.clone());
        }
        let sprite = Arc::new(make()?);
        self.made += 1;
        let bytes = (sprite.size.0 * sprite.size.1 * 4.0 * 4.0) as usize;
        self.lru.insert(key, sprite.clone(), bytes.max(64));
        Some(sprite)
    }

    /// The `rating` stars of `name`'s row at a frame's foot: anchored at the
    /// first star's centre.
    pub fn stars(&mut self, name: &str, rating: u8, scale: f32, color: Hsla) -> Option<Arc<Sprite>> {
        let key = Key::Stars { name: name.to_string(), rating, scale: q(scale), color: color_key(color) };
        self.get_or_make(key, || {
            let (layers, origin, extent) = star_plan(name, rating, color);
            render(&layers, origin, extent, scale)
        })
    }

    /// A reject's cross over a `w` × `h` picture, anchored at its top left.
    pub fn cross(&mut self, name: &str, w: f32, h: f32, scale: f32, color: Hsla) -> Option<Arc<Sprite>> {
        let key = Key::Cross { name: name.to_string(), w: q(w), h: q(h), scale: q(scale), color: color_key(color) };
        self.get_or_make(key, || {
            let (layers, origin, extent) = cross_plan(name, w, h, color);
            render(&layers, origin, extent, scale)
        })
    }

    /// A pick's or the selection's box round a `w` × `h` picture, anchored
    /// at its top left.
    pub fn pick_box(&mut self, kind: BoxInk, name: &str, w: f32, h: f32, scale: f32, color: Hsla) -> Option<Arc<Sprite>> {
        let key = Key::Box { kind: kind as u8, name: name.to_string(), w: q(w), h: q(h), scale: q(scale), color: color_key(color) };
        self.get_or_make(key, || {
            let (layers, origin, extent) = box_plan(kind, name, w, h, color);
            render(&layers, origin, extent, scale)
        })
    }
}

/// The stars of `rating`: one layer of hand-drawn outlines, and the DIP box
/// (anchored at the first star's centre) they cover.
fn star_plan(name: &str, rating: u8, color: Hsla) -> (Vec<Layer>, (f32, f32), (f32, f32)) {
    let step = (negs_marks::STAR_SIZE + negs_marks::STAR_GAP) as f32;
    let half = negs_marks::STAR_SIZE as f32 / 2.0 + 1.5;
    let width = (rating.min(5) as f32 - 1.0).max(0.0) * step + 2.0 * half;
    let mut polys = vec![];
    for i in 0..rating.min(5) as usize {
        for stroke in negs_marks::star_strokes(name, i) {
            polys.push(stroke.iter().map(|p| (p.x as f32 + i as f32 * step, p.y as f32)).collect::<Vec<_>>());
        }
    }
    (vec![Layer { polys, color: rgba(color), halo: true }], (-half, -half), (width, 2.0 * half))
}

/// A reject's cross over a `w` × `h` picture and the DIP box that covers it.
fn cross_plan(name: &str, w: f32, h: f32, color: Hsla) -> (Vec<Layer>, (f32, f32), (f32, f32)) {
    let strokes = negs_marks::cross_strokes(w as f64, h as f64, name);
    // Each stroke at its own strength: one layer each.
    let layers: Vec<Layer> = strokes
        .iter()
        .map(|s| {
            let mut c = rgba(color);
            c[3] *= s.opacity as f32;
            Layer { polys: vec![to_f32(&s.outline)], color: c, halo: true }
        })
        .collect();
    (layers, (-HALO_REACH * 2.0, -HALO_REACH * 2.0), (w + HALO_REACH * 4.0, h + HALO_REACH * 4.0))
}

/// A pick's or the selection's box round a `w` × `h` picture, tilted, and the
/// DIP box that covers it.
fn box_plan(kind: BoxInk, name: &str, w: f32, h: f32, color: Hsla) -> (Vec<Layer>, (f32, f32), (f32, f32)) {
    let (wd, hd) = (w as f64, h as f64);
    let pick = match kind {
        BoxInk::Strip => negs_marks::pick_box_strip(wd, hd, name),
        BoxInk::Grid => negs_marks::pick_box_grid(wd, hd, name),
        BoxInk::Selection => negs_marks::pick_box_selection(wd, hd, name),
    };
    let (sin, cos) = pick.tilt.to_radians().sin_cos();
    let (cx, cy) = (wd * 0.5, hd * 0.5);
    let polys = pick
        .strokes
        .iter()
        .filter(|s| s.len() >= 3)
        .map(|s| {
            s.iter()
                .map(|p| {
                    let (dx, dy) = (p.x - cx, p.y - cy);
                    ((dx * cos - dy * sin + cx) as f32, (dx * sin + dy * cos + cy) as f32)
                })
                .collect()
        })
        .collect();
    let reach = negs_marks::REACH as f32;
    (vec![Layer { polys, color: rgba(color), halo: false }], (-reach, -reach), (w + 2.0 * reach, h + 2.0 * reach))
}

fn to_f32(points: &[Pt]) -> Vec<(f32, f32)> {
    points.iter().map(|p| (p.x as f32, p.y as f32)).collect()
}

/// One colour's polygons, filled nonzero, optionally over a dark halo.
struct Layer {
    polys: Vec<Vec<(f32, f32)>>,
    color: [f32; 4],
    halo: bool,
}

/// The x-runs a mask may be nonzero in, row by row: sorted, disjoint, `[x0, x1)`.
#[derive(Default, Clone)]
struct Runs {
    rows: Vec<Vec<(u32, u32)>>,
}

impl Runs {
    fn new(rows: usize) -> Self {
        Self { rows: vec![Vec::new(); rows] }
    }

    /// Adds `[x0, x1)` to `row`, left to right and merged into the run it
    /// touches: what the passes emit and the transpose fills.
    fn push(&mut self, row: usize, x0: u32, x1: u32) {
        if x0 >= x1 {
            return;
        }
        let runs = &mut self.rows[row];
        if let Some(last) = runs.last_mut()
            && x0 <= last.1
        {
            last.1 = last.1.max(x1);
            return;
        }
        runs.push((x0, x1));
    }

    /// Adds `[x0, x1)` to `row` wherever it belongs, merged into every run it
    /// touches. Coverage emits sub-scanlines of one row out of x order, so it
    /// cannot use `push`.
    fn insert(&mut self, row: usize, x0: u32, x1: u32) {
        if x0 >= x1 {
            return;
        }
        let runs = &mut self.rows[row];
        let mut at = runs.partition_point(|r| r.0 < x0);
        if at > 0 && runs[at - 1].1 >= x0 {
            at -= 1;
        }
        let (mut lo, mut hi) = (x0, x1);
        while at < runs.len() && runs[at].0 <= hi {
            lo = lo.min(runs[at].0);
            hi = hi.max(runs[at].1);
            runs.remove(at);
        }
        runs.insert(at, (lo, hi));
    }

    /// Both masks', row by row: what either may reach.
    fn union(&self, other: &Runs) -> Runs {
        let mut out = Runs::new(self.rows.len());
        for (row, runs) in self.rows.iter().enumerate() {
            let mut all: Vec<(u32, u32)> = runs.iter().chain(other.rows[row].iter()).copied().collect();
            all.sort_unstable();
            for (x0, x1) in all {
                out.push(row, x0, x1);
            }
        }
        out
    }

    /// The same mask's runs down each column, as `Runs` indexed by column.
    fn transposed(&self, columns: usize) -> Runs {
        let mut out = Runs::new(columns);
        for (row, runs) in self.rows.iter().enumerate() {
            for &(x0, x1) in runs {
                for x in x0..x1 {
                    out.push(x as usize, row as u32, row as u32 + 1);
                }
            }
        }
        out
    }
}

/// Sorted spans, touching ones merged, pushed into `runs`' `y`.
fn push_merged(runs: &mut Runs, y: usize, spans: &[(u32, u32)]) {
    let mut i = 0;
    while i < spans.len() {
        let (x0, mut x1) = spans[i];
        i += 1;
        while i < spans.len() && spans[i].0 <= x1 {
            x1 = x1.max(spans[i].1);
            i += 1;
        }
        if x0 < x1 {
            runs.push(y, x0, x1);
        }
    }
}

/// Rasterises `layers` over the DIP rect at `origin` of `extent` at `scale`.
/// The halos of every layer that has one are one blur, under all fills. Every
/// pass works the runs a layer may ink, not the whole frame: a cross or a box
/// inks a few percent of its box, so the rest stays untouched.
fn render(layers: &[Layer], origin: (f32, f32), extent: (f32, f32), scale: f32) -> Option<Sprite> {
    let (w, h) = ((extent.0 * scale).ceil().max(1.0) as usize, (extent.1 * scale).ceil().max(1.0) as usize);
    if w * h > 4096 * 4096 {
        return None;
    }
    let to_px = |p: &Vec<(f32, f32)>| -> Vec<(f32, f32)> { p.iter().map(|&(x, y)| ((x - origin.0) * scale, (y - origin.1) * scale)).collect() };
    let (covers, runs): (Vec<Vec<f32>>, Vec<Runs>) =
        layers.iter().map(|l| coverage(&l.polys.iter().map(to_px).collect::<Vec<_>>(), w, h)).unzip();
    let image = |bgra: Vec<u8>| Sprite { image: Some(bgra_to_render_image(bgra, w as u32, h as u32)), offset: origin, size: (w as f32 / scale, h as f32 / scale) };
    // One colour and no halo (the boxes): the colour at the coverage's strength.
    if layers.len() == 1 && !layers[0].halo {
        let c = layers[0].color;
        let (r, g, b) = ((c[0].clamp(0.0, 1.0) * 255.0).round() as u8, (c[1].clamp(0.0, 1.0) * 255.0).round() as u8, (c[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        let mut bgra = vec![0u8; w * h * 4];
        let mut any = false;
        for (y, spans) in runs[0].rows.iter().enumerate() {
            for &(x0, x1) in spans {
                for x in x0 as usize..x1 as usize {
                    let v = covers[0][y * w + x];
                    if v > 0.0 {
                        any = true;
                        bgra[(y * w + x) * 4..(y * w + x) * 4 + 4]
                            .copy_from_slice(&[b, g, r, ((v.min(1.0) * c[3]) * 255.0).round() as u8]);
                    }
                }
            }
        }
        return any.then(|| image(bgra));
    }
    // A row at a time: the ink every layer reaches, and the coverage the halo
    // blurs. Both are runs, so each later pass knows where to look.
    let mut sum = vec![0f32; w * h];
    let mut ink = Runs::new(h);
    let mut haloing = Runs::new(h);
    let mut spans: Vec<(u32, u32)> = Vec::with_capacity(8);
    let mut haloed: Vec<(u32, u32)> = Vec::with_capacity(8);
    {
        for y in 0..h {
            spans.clear();
            haloed.clear();
            for (i, layer) in layers.iter().enumerate() {
                let row = &runs[i].rows[y];
                if row.is_empty() {
                    continue;
                }
                spans.extend_from_slice(row);
                if !layer.halo {
                    continue;
                }
                haloed.extend_from_slice(row);
                for &(x0, x1) in row {
                    for x in x0 as usize..x1 as usize {
                        let s = &mut sum[y * w + x];
                        *s = (*s + covers[i][y * w + x]).min(1.0);
                    }
                }
            }
            if spans.is_empty() {
                continue;
            }
            spans.sort_unstable();
            push_merged(&mut ink, y, &spans);
            haloed.sort_unstable();
            push_merged(&mut haloing, y, &haloed);
        }
    }
    let halo = if haloing.rows.iter().all(|r| r.is_empty()) {
        None
    } else {
        let strength = layers.iter().filter(|l| l.halo).map(|l| l.color[3]).fold(0.0f32, f32::max).max(0.4);
        let (halo, halo_runs) = blur(&sum, w, h, (1.6 * scale).max(1.0), &haloing);
        Some((halo, halo_runs, 0.62 * strength))
    };
    // Every pixel a stroke or its halo reaches, and separately the pixels a
    // stroke's coverage can touch: most of a halo is over nothing but paper,
    // where the blend is the halo's black at its own strength.
    let wet = match &halo {
        Some((_, halo_runs, _)) => ink.union(halo_runs),
        None => ink.clone(),
    };
    let mut bgra = vec![0u8; w * h * 4];
    let mut any = false;
    {
        for y in 0..h {
            let (wruns, iruns) = (&wet.rows[y], &ink.rows[y]);
            if wruns.is_empty() {
                continue;
            }
            let mut k = 0;
            for &(a, b) in wruns {
                let end = b as usize;
                let mut x = a as usize;
                while x < end {
                    while k < iruns.len() && (iruns[k].1 as usize) <= x {
                        k += 1;
                    }
                    let (next, inked) = match iruns.get(k) {
                        Some(&(x0, x1)) if (x0 as usize) <= x => ((x1 as usize).min(end), true),
                        Some(&(x0, _)) => ((x0 as usize).min(end), false),
                        None => (end, false),
                    };
                    let next = next.max(x + 1).min(end);
                    if inked {
                        for i in x..next {
                            let mut c = [0f32; 4];
                            let mut touched = false;
                            if let Some((hpx, _, alpha)) = &halo {
                                let a = hpx[y * w + i] * alpha;
                                if a > 0.0 {
                                    c[3] = a;
                                    touched = true;
                                }
                            }
                            for (layer, cov) in layers.iter().zip(&covers) {
                                let v = cov[y * w + i];
                                if v <= 0.0 {
                                    continue;
                                }
                                let a = v.min(1.0) * layer.color[3];
                                let keep = 1.0 - a;
                                c[0] = layer.color[0] * a + c[0] * keep;
                                c[1] = layer.color[1] * a + c[1] * keep;
                                c[2] = layer.color[2] * a + c[2] * keep;
                                c[3] = a + c[3] * keep;
                                touched = true;
                            }
                            if !touched {
                                continue;
                            }
                            let alpha = c[3].clamp(0.0, 1.0);
                            if alpha <= 1.0 / 512.0 {
                                continue;
                            }
                            any = true;
                            let inv = 255.0 / alpha;
                            let p = &mut bgra[(y * w + i) * 4..(y * w + i) * 4 + 4];
                            p[0] = (c[2] * inv).clamp(0.0, 255.0).round() as u8;
                            p[1] = (c[1] * inv).clamp(0.0, 255.0).round() as u8;
                            p[2] = (c[0] * inv).clamp(0.0, 255.0).round() as u8;
                            p[3] = (alpha * 255.0).round() as u8;
                        }
                    } else if let Some((hpx, _, alpha)) = &halo {
                        // The halo alone: black, at its strength.
                        for i in x..next {
                            let a = (hpx[y * w + i] * alpha).clamp(0.0, 1.0);
                            if a <= 1.0 / 512.0 {
                                continue;
                            }
                            any = true;
                            let p = &mut bgra[(y * w + i) * 4..(y * w + i) * 4 + 4];
                            p[0] = 0;
                            p[1] = 0;
                            p[2] = 0;
                            p[3] = (a * 255.0).round() as u8;
                        }
                    }
                    x = next;
                }
            }
        }
    }
    any.then(|| image(bgra))
}

/// Coverage of `polys` (pixel coordinates) on a `w` × `h` grid, nonzero, and
/// the x-runs of each row that may be nonzero.
fn coverage(polys: &[Vec<(f32, f32)>], w: usize, h: usize) -> (Vec<f32>, Runs) {
    let mut cov = vec![0f32; w * h];
    let mut runs = Runs::new(h);
    // Edges as (x0, y0, x1, y1, direction), top to bottom.
    let mut edges: Vec<(f32, f32, f32, f32, i32)> = vec![];
    for poly in polys {
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.1 - b.1).abs() < 1e-6 {
                continue;
            }
            if a.1 < b.1 { edges.push((a.0, a.1, b.0, b.1, 1)) } else { edges.push((b.0, b.1, a.0, a.1, -1)) }
        }
    }
    if edges.is_empty() {
        return (cov, runs);
    }
    let top = edges.iter().map(|e| e.1).fold(f32::INFINITY, f32::min).max(0.0);
    let bottom = edges.iter().map(|e| e.3).fold(f32::NEG_INFINITY, f32::max).min(h as f32);
    let weight = 1.0 / SUB as f32;
    let first = (top * SUB as f32).floor() as usize;
    let last = ((bottom * SUB as f32).ceil() as usize).min(h * SUB);
    if last <= first {
        return (cov, runs);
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
                let (a, b) = (pair[0].0.max(0.0), pair[1].0.min(w as f32));
                if b > a {
                    runs.insert(sub / SUB, a as u32, (b.ceil() as u32).min(w as u32));
                }
            }
        }
    }
    (cov, runs)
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

/// Three box passes of `radius` px (close to a Gaussian) over `src`, worked
/// only where `runs` say it can be nonzero: the halo and its own runs.
fn blur(src: &[f32], w: usize, h: usize, radius: f32, runs: &Runs) -> (Vec<f32>, Runs) {
    let r = radius.round().max(1.0) as usize;
    let mut a = vec![0f32; w * h];
    for (y, spans) in runs.rows.iter().enumerate() {
        for &(x0, x1) in spans {
            a[y * w + x0 as usize..y * w + x1 as usize].copy_from_slice(&src[y * w + x0 as usize..y * w + x1 as usize]);
        }
    }
    let mut b = vec![0f32; w * h];
    let mut rows = runs.clone();
    for _ in 0..3 {
        rows = across(&a, &mut b, w, h, r, &rows);
        let cols = rows.transposed(w);
        let out = down(&b, &mut a, w, h, r, &cols);
        rows = out.transposed(h);
    }
    (a, rows)
}

/// A box pass across `src`'s rows, `r` either side, over the runs `rows`
/// gives; where the halo runs to.
fn across(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, rows: &Runs) -> Runs {
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut out = Runs::new(h);
    let mut bands: Vec<(usize, usize)> = Vec::with_capacity(4);
    for y in 0..h {
        bands.clear();
        bands_of(&mut bands, &rows.rows[y], r, w);
        if bands.is_empty() {
            continue;
        }
        let s = &src[y * w..(y + 1) * w];
        let d = &mut dst[y * w..(y + 1) * w];
        for &(a, b) in &bands {
            slide(s, d, r, a, b, norm);
            out.push(y, a as u32, b as u32);
        }
    }
    out
}

/// The box sums of `s` for x in `[a, b)`, `r` either side, into `d`. Three
/// stretches: before the window fits at the left, where it moves whole with no
/// branch, and after it reaches the right edge.
fn slide(s: &[f32], d: &mut [f32], r: usize, a: usize, b: usize, norm: f32) {
    let len = s.len();
    let last = len.saturating_sub(r + 1);
    let mut sum = 0f32;
    for k in a.saturating_sub(r)..=(a + r).min(len - 1) {
        sum += s[k];
    }
    for x in a..b.min(r) {
        d[x] = sum * norm;
        if x + r + 1 < len {
            sum += s[x + r + 1];
        }
    }
    for x in a.max(r)..b.min(last) {
        d[x] = sum * norm;
        sum += s[x + r + 1] - s[x - r];
    }
    for x in a.max(r).max(last)..b {
        d[x] = sum * norm;
        sum -= s[x - r];
    }
}

/// A box pass down `src`'s columns, `r` either side, over the runs `cols`
/// gives (indexed by column); where the halo runs to, by column. Each band on
/// its own: a column of a cross holds two, far apart, and one span across both
/// would sweep the empty middle for no pixels.
fn down(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, cols: &Runs) -> Runs {
    let norm = 1.0 / (2 * r + 1) as f32;
    let last = h.saturating_sub(r + 1);
    let mut out = Runs::new(w);
    let mut bands: Vec<(usize, usize)> = Vec::with_capacity(4);
    for x in 0..w {
        bands.clear();
        bands_of(&mut bands, &cols.rows[x], r, h);
        for &(a, b) in &bands {
            let mut sum = 0f32;
            for k in a.saturating_sub(r)..=(a + r).min(h - 1) {
                sum += src[k * w + x];
            }
            for y in a..b.min(r) {
                dst[y * w + x] = sum * norm;
                if y + r + 1 < h {
                    sum += src[(y + r + 1) * w + x];
                }
            }
            for y in a.max(r)..b.min(last) {
                dst[y * w + x] = sum * norm;
                sum += src[(y + r + 1) * w + x] - src[(y - r) * w + x];
            }
            for y in a.max(r).max(last)..b {
                dst[y * w + x] = sum * norm;
                sum -= src[(y - r) * w + x];
            }
            out.push(x, a as u32, b as u32);
        }
    }
    out
}

/// The runs of `runs` grown by `r` either way within `0..len`, touching ones
/// merged: where one pass of a box filter can reach.
fn bands_of(out: &mut Vec<(usize, usize)>, runs: &[(u32, u32)], r: usize, len: usize) {
    for &(x0, x1) in runs {
        let lo = (x0 as usize).saturating_sub(r);
        let hi = (x1 as usize + r).min(len);
        if hi <= lo {
            continue;
        }
        match out.last_mut() {
            Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn coverage_of_a_square_is_exact_inside_and_fractional_at_its_edges() {
        let square = vec![vec![(1.5, 1.0), (4.5, 1.0), (4.5, 3.0), (1.5, 3.0)]];
        let (cov, _) = coverage(&square, 6, 4);
        let at = |x: usize, y: usize| cov[y * 6 + x];
        assert!((at(2, 1) - 1.0).abs() < 1e-5 && (at(3, 2) - 1.0).abs() < 1e-5);
        assert!((at(1, 1) - 0.5).abs() < 1e-5, "half the pixel: {}", at(1, 1));
        assert!((at(4, 2) - 0.5).abs() < 1e-5);
        assert_eq!(at(0, 0), 0.0);
        assert_eq!(at(5, 3), 0.0);
        let total: f32 = cov.iter().sum();
        assert!((total - 6.0).abs() < 1e-4, "area 3 × 2: {total}");
    }

    #[test]
    fn nonzero_winding_fills_a_self_overlapping_star() {
        // A pentagram drawn in one stroke: its middle is covered twice and
        // must still be filled (nonzero), as Core Graphics and Direct2D fill it.
        let (cx, cy, r) = (20.0f32, 20.0f32, 18.0f32);
        let pts: Vec<(f32, f32)> = (0..5)
            .map(|i| {
                let a = (i as f32 * 144.0 - 90.0).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        let (cov, _) = coverage(&[pts], 40, 40);
        assert!(cov[20 * 40 + 20] > 0.99, "the pentagon in the middle is filled");
        assert_eq!(cov[2 * 40 + 2], 0.0);
    }

    #[test]
    fn star_sprites_ignore_frame_size_and_are_reused() {
        let mut sprites = MarkSprites::default();
        let paper = gpui::white();
        let a = sprites.stars("DSC_0001.NEF", 3, 2.0, paper).expect("made");
        let b = sprites.stars("DSC_0001.NEF", 3, 2.0, paper).expect("cached");
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(sprites.made, 1);
        // Three stars and their halos: about 3 × 14.5 DIP across.
        assert!(a.size.0 > 35.0 && a.size.0 < 50.0, "{:?}", a.size);
        let box_ = sprites.pick_box(BoxInk::Selection, "DSC_0001.NEF", 240.0, 160.0, 2.0, paper).expect("box");
        assert!(box_.size.0 >= 240.0 + 2.0 * negs_marks::REACH as f32 - 0.5);
        assert_eq!(box_.offset, (-(negs_marks::REACH as f32), -(negs_marks::REACH as f32)));
    }

    #[test]
    fn every_mark_a_page_needs_is_a_sprite() {
        let mut sprites = MarkSprites::default();
        let paper = gpui::white();
        // Six strip frames, a rating, a pick and a reject each: in one frame,
        // all made on the frame they are first asked for, so no mark is ever
        // painted as paths beside the sprite of the same mark.
        for i in 0..6 {
            let name = format!("IMG_{i:04}.CR3");
            assert!(sprites.stars(&name, 5, 2.0, paper).is_some(), "stars {i}");
            assert!(sprites.pick_box(BoxInk::Grid, &name, 264.0, 176.0, 2.0, paper).is_some(), "pick {i}");
            assert!(sprites.cross(&name, 264.0, 176.0, 2.0, paper).is_some(), "cross {i}");
        }
        assert_eq!(sprites.made, 18, "each mark made once, then cached");
    }

    #[test]
    fn sprites_are_fast_enough_to_make_on_the_ui_thread() {
        let mut sprites = MarkSprites::default();
        let started = Instant::now();
        for i in 0..20 {
            let name = format!("IMG_{i:04}.CR3");
            let _ = sprites.stars(&name, 5, 2.0, gpui::white());
            let _ = sprites.pick_box(BoxInk::Grid, &name, 264.0, 176.0, 2.0, gpui::white());
            let _ = sprites.cross(&name, 264.0, 176.0, 2.0, gpui::white());
        }
        let per = started.elapsed().as_secs_f64() * 1000.0 / 20.0;
        println!("{per:.2} ms per frame's three sprites");
        assert!(per < 25.0, "{per:.1} ms");
    }
}
