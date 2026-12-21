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

use std::sync::{Arc, Mutex};

use gpui::{Bounds, Hsla, Pixels, Point, RenderImage, Rgba, Window, point, px, size};
use negs_app::sheet_rules::Lru;
use negs_marks::Pt;

use crate::color_display::bgra_to_render_image;
use crate::marks_gpui::BoxInk;

/// `d6d3dd76`'s rasteriser, kept as the fidelity reference the suite compares
/// against: every mark the app draws must come out the same.
#[cfg(test)]
#[path = "marks_raster_ref.rs"]
mod reference;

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
        let _ = window.paint_image(bounds, bounds, Default::default(), image.clone(), 0, false);
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    Stars {
        name: String,
        rating: u8,
        scale: u32,
        color: u32,
    },
    Cross {
        name: String,
        w: u32,
        h: u32,
        scale: u32,
        color: u32,
    },
    Box {
        kind: u8,
        name: String,
        w: u32,
        h: u32,
        scale: u32,
        color: u32,
    },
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
        Self {
            lru: Lru::new(96 << 20, 1500),
            made: 0,
        }
    }
}

/// A mark the page will ask for, named as it will look it up.
#[derive(Clone, Copy)]
pub enum Mark<'a> {
    Stars {
        name: &'a str,
        rating: u8,
        scale: f32,
        color: Hsla,
    },
    Cross {
        name: &'a str,
        w: f32,
        h: f32,
        scale: f32,
        color: Hsla,
    },
    Box {
        kind: BoxInk,
        name: &'a str,
        w: f32,
        h: f32,
        scale: f32,
        color: Hsla,
    },
}

impl Mark<'_> {
    fn key(&self) -> Key {
        match *self {
            Mark::Stars {
                name,
                rating,
                scale,
                color,
            } => Key::Stars {
                name: name.to_string(),
                rating,
                scale: q(scale),
                color: color_key(color),
            },
            Mark::Cross {
                name,
                w,
                h,
                scale,
                color,
            } => Key::Cross {
                name: name.to_string(),
                w: q(w),
                h: q(h),
                scale: q(scale),
                color: color_key(color),
            },
            Mark::Box {
                kind,
                name,
                w,
                h,
                scale,
                color,
            } => Key::Box {
                kind: kind as u8,
                name: name.to_string(),
                w: q(w),
                h: q(h),
                scale: q(scale),
                color: color_key(color),
            },
        }
    }

    fn make(&self) -> Option<Sprite> {
        match *self {
            Mark::Stars {
                name,
                rating,
                scale,
                color,
            } => {
                let (layers, origin, extent) = star_plan(name, rating, color);
                render(&layers, origin, extent, scale)
            }
            Mark::Cross {
                name,
                w,
                h,
                scale,
                color,
            } => {
                let (layers, origin, extent) = cross_plan(name, w, h, color);
                render(&layers, origin, extent, scale)
            }
            Mark::Box {
                kind,
                name,
                w,
                h,
                scale,
                color,
            } => {
                let (layers, origin, extent) = box_plan(kind, name, w, h, color);
                render(&layers, origin, extent, scale)
            }
        }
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
    fn get_or_make(
        &mut self,
        key: Key,
        make: impl FnOnce() -> Option<Sprite>,
    ) -> Option<Arc<Sprite>> {
        if let Some(s) = self.lru.get(&key) {
            return Some(s.clone());
        }
        let sprite = Arc::new(make()?);
        self.store(key, sprite.clone());
        Some(sprite)
    }

    fn store(&mut self, key: Key, sprite: Arc<Sprite>) {
        self.made += 1;
        let bytes = (sprite.size.0 * sprite.size.1 * 4.0 * 4.0) as usize;
        self.lru.insert(key, sprite, bytes.max(64));
    }

    /// Makes every mark of a page the cache lacks, one per core: sixteen big
    /// rejects cost one sprite's time, not sixteen. A mark this misses is
    /// still made on request, so baking only ever saves time.
    pub fn bake(&mut self, marks: &[Mark<'_>]) {
        let mut missing: Vec<(Key, Mark<'_>)> = Vec::with_capacity(marks.len());
        for &mark in marks {
            let key = mark.key();
            if self.lru.get(&key).is_none() && !missing.iter().any(|(k, _)| *k == key) {
                missing.push((key, mark));
            }
        }
        if missing.is_empty() {
            return;
        }
        // A sprite is its own buffer work, so the page's marks split by count
        // across the cores and meet again in the order they were asked for.
        let cores = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(missing.len())
            .min(SCRATCH_KEPT)
            .max(1);
        let chunk = missing.len().div_ceil(cores);
        let made: Vec<(Key, Option<Sprite>)> = std::thread::scope(|scope| {
            let handles: Vec<_> = missing
                .chunks(chunk)
                .map(|part| {
                    scope.spawn(move || {
                        part.iter()
                            .map(|(key, mark)| (key.clone(), mark.make()))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });
        for (key, sprite) in made {
            if let Some(sprite) = sprite {
                self.store(key, Arc::new(sprite));
            }
        }
    }

    /// The `rating` stars of `name`'s row at a frame's foot: anchored at the
    /// first star's centre.
    pub fn stars(
        &mut self,
        name: &str,
        rating: u8,
        scale: f32,
        color: Hsla,
    ) -> Option<Arc<Sprite>> {
        let mark = Mark::Stars {
            name,
            rating,
            scale,
            color,
        };
        self.get_or_make(mark.key(), || mark.make())
    }

    /// A reject's cross over a `w` × `h` picture, anchored at its top left.
    pub fn cross(
        &mut self,
        name: &str,
        w: f32,
        h: f32,
        scale: f32,
        color: Hsla,
    ) -> Option<Arc<Sprite>> {
        let mark = Mark::Cross {
            name,
            w,
            h,
            scale,
            color,
        };
        self.get_or_make(mark.key(), || mark.make())
    }

    /// A pick's or the selection's box round a `w` × `h` picture, anchored
    /// at its top left.
    pub fn pick_box(
        &mut self,
        kind: BoxInk,
        name: &str,
        w: f32,
        h: f32,
        scale: f32,
        color: Hsla,
    ) -> Option<Arc<Sprite>> {
        let mark = Mark::Box {
            kind,
            name,
            w,
            h,
            scale,
            color,
        };
        self.get_or_make(mark.key(), || mark.make())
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
            polys.push(
                stroke
                    .iter()
                    .map(|p| (p.x as f32 + i as f32 * step, p.y as f32))
                    .collect::<Vec<_>>(),
            );
        }
    }
    (
        vec![Layer {
            polys,
            color: rgba(color),
            halo: true,
        }],
        (-half, -half),
        (width, 2.0 * half),
    )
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
            Layer {
                polys: vec![to_f32(&s.outline)],
                color: c,
                halo: true,
            }
        })
        .collect();
    (
        layers,
        (-HALO_REACH * 2.0, -HALO_REACH * 2.0),
        (w + HALO_REACH * 4.0, h + HALO_REACH * 4.0),
    )
}

/// A pick's or the selection's box round a `w` × `h` picture, tilted, and the
/// DIP box that covers it.
fn box_plan(
    kind: BoxInk,
    name: &str,
    w: f32,
    h: f32,
    color: Hsla,
) -> (Vec<Layer>, (f32, f32), (f32, f32)) {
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
                    (
                        (dx * cos - dy * sin + cx) as f32,
                        (dx * sin + dy * cos + cy) as f32,
                    )
                })
                .collect()
        })
        .collect();
    let reach = negs_marks::REACH as f32;
    (
        vec![Layer {
            polys,
            color: rgba(color),
            halo: false,
        }],
        (-reach, -reach),
        (w + 2.0 * reach, h + 2.0 * reach),
    )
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
#[derive(Default)]
struct Runs {
    rows: Vec<Vec<(u32, u32)>>,
}

impl Runs {
    /// Empty, with room for `rows` rows, keeping what each row's list holds.
    fn reset(&mut self, rows: usize) {
        if self.rows.len() != rows {
            self.rows = vec![Vec::new(); rows];
        } else {
            for runs in &mut self.rows {
                runs.clear();
            }
        }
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
}

/// Sorted `spans`, those that touch merged, into `out`.
fn merge_into(out: &mut Vec<(u32, u32)>, spans: &[(u32, u32)]) {
    for &(x0, x1) in spans {
        match out.last_mut() {
            Some(last) if x0 <= last.1 => last.1 = last.1.max(x1),
            _ => out.push((x0, x1)),
        }
    }
}

/// One frame's coverage, sum or halo: the values a mark can reach, packed row
/// by row into the runs that can be nonzero. A cross inks a few percent of its
/// box, so a dense grid spends a pass on cache lines and page tables for pixels
/// nothing reads; here a run's values are contiguous and a pass walks them in
/// order.
#[derive(Default)]
struct Field {
    w: usize,
    h: usize,
    /// Per row, the x-runs it holds: sorted, disjoint, `[x0, x1)`.
    runs: Runs,
    /// Per row, each run's first index in `data`.
    offs: Vec<Vec<u32>>,
    /// The values, run after run, row after row.
    data: Vec<f32>,
}

impl Field {
    /// Empty `w` × `h`, keeping the buffers' capacity.
    fn open(&mut self, w: usize, h: usize) {
        self.runs.reset(h);
        if self.offs.len() != h {
            self.offs = vec![Vec::new(); h];
        } else {
            for offs in &mut self.offs {
                offs.clear();
            }
        }
        self.w = w;
        self.h = h;
        self.data.clear();
    }

    /// Adds `[a, b)` to row `y`, zeroed, and returns its first index. `a < b`,
    /// and no run already in `y` may touch it, or `offs` and `runs` part ways.
    fn push_run(&mut self, y: usize, a: u32, b: u32) -> usize {
        let base = self.data.len();
        self.runs.push(y, a, b);
        self.offs[y].push(base as u32);
        self.data.resize(base + (b - a) as usize, 0.0);
        base
    }

    /// The value at `(x, y)`: zero outside the runs.
    #[cfg(test)]
    fn at(&self, y: usize, x: usize) -> f32 {
        let (runs, offs) = (&self.runs.rows[y], &self.offs[y]);
        for (i, &(a, b)) in runs.iter().enumerate() {
            if (x as u32) >= a && (x as u32) < b {
                return self.data[offs[i] as usize + x - a as usize];
            }
        }
        0.0
    }

    fn bytes(&self) -> usize {
        self.data.capacity() * 4 + self.offs.iter().map(|o| o.capacity() * 4).sum::<usize>()
    }
}

/// The buffers one rasteriser run needs, kept for the next mark.
#[derive(Default)]
struct Scratch {
    cov: Vec<Field>,
    sum: Field,
    blur: [Field; 2],
}

impl Scratch {
    fn bytes(&self) -> usize {
        self.cov.iter().map(Field::bytes).sum::<usize>()
            + self.sum.bytes()
            + self.blur[0].bytes()
            + self.blur[1].bytes()
    }
}

/// As many scratches as a page's marks may rasterise at once; `bake` never
/// runs more, and the pool holds at most `SCRATCH_HELD` bytes of them.
const SCRATCH_KEPT: usize = 12;
/// The pool's ceiling: a mark's buffers are only as big as its runs.
const SCRATCH_HELD: usize = 96 << 20;

static SCRATCH: Mutex<Vec<Scratch>> = Mutex::new(Vec::new());

/// Rasterises `layers` over the DIP rect at `origin` of `extent` at `scale`.
/// A mark's halos are one blur, under all its fills. Every pass works the runs
/// a layer may ink, not the whole frame: a cross or a box inks a few percent of
/// its box, so the rest stays untouched.
fn render(layers: &[Layer], origin: (f32, f32), extent: (f32, f32), scale: f32) -> Option<Sprite> {
    let mut scratch = SCRATCH
        .lock()
        .expect("lock poisoned")
        .pop()
        .unwrap_or_default();
    let sprite = render_in(layers, origin, extent, scale, &mut scratch);
    let mut pool = SCRATCH.lock().expect("lock poisoned");
    let held: usize = pool.iter().map(Scratch::bytes).sum();
    if pool.len() < SCRATCH_KEPT && held + scratch.bytes() <= SCRATCH_HELD {
        pool.push(scratch);
    }
    sprite
}

fn render_in(
    layers: &[Layer],
    origin: (f32, f32),
    extent: (f32, f32),
    scale: f32,
    scratch: &mut Scratch,
) -> Option<Sprite> {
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
    while scratch.cov.len() < layers.len() {
        scratch.cov.push(Field::default());
    }
    for i in 0..layers.len() {
        let polys: Vec<Vec<(f32, f32)>> = layers[i].polys.iter().map(to_px).collect();
        coverage(&polys, w, h, &mut scratch.cov[i]);
    }
    let image = |bgra: Vec<u8>| Sprite {
        image: Some(bgra_to_render_image(bgra, w as u32, h as u32)),
        offset: origin,
        size: (w as f32 / scale, h as f32 / scale),
    };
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
        let field = &scratch.cov[0];
        for y in 0..h {
            for (k, &(x0, x1)) in field.runs.rows[y].iter().enumerate() {
                let base = field.offs[y][k] as usize;
                for x in x0..x1 {
                    let v = field.data[base + (x - x0) as usize];
                    if v > 0.0 {
                        any = true;
                        let i = y * w + x as usize;
                        bgra[i * 4..i * 4 + 4].copy_from_slice(&[
                            b,
                            g,
                            r,
                            ((v.min(1.0) * c[3]) * 255.0).round() as u8,
                        ]);
                    }
                }
            }
        }
        return any.then(|| image(bgra));
    }
    // A row at a time: every layer's ink, summed once for the halo's blur. The
    // sum's runs are then the pixels a stroke covers and the blur's are those
    // grown by the halo's reach, so each later pass knows where to look.
    debug_assert!(
        layers.iter().all(|l| l.halo),
        "a haloed mark's layers all halo"
    );
    let sum = &mut scratch.sum;
    sum.open(w, h);
    let mut spans: Vec<(u32, u32)> = Vec::with_capacity(8);
    let mut bands: Vec<(u32, u32)> = Vec::with_capacity(8);
    for y in 0..h {
        spans.clear();
        for cell in &scratch.cov[..layers.len()] {
            spans.extend_from_slice(&cell.runs.rows[y]);
        }
        if spans.is_empty() {
            continue;
        }
        spans.sort_unstable();
        bands.clear();
        merge_into(&mut bands, &spans);
        for &(a, b) in &bands {
            let base = sum.push_run(y, a, b);
            let band = &mut sum.data[base..base + (b - a) as usize];
            for cell in &scratch.cov[..layers.len()] {
                for (k, &(x0, x1)) in cell.runs.rows[y].iter().enumerate() {
                    let (lo, hi) = (x0.max(a) as usize, x1.min(b) as usize);
                    if lo >= hi {
                        continue;
                    }
                    let from = cell.offs[y][k] as usize;
                    for x in lo..hi {
                        let s = &mut band[x - a as usize];
                        *s = (*s + cell.data[from + x - x0 as usize]).min(1.0);
                    }
                }
            }
        }
    }
    let strength = layers
        .iter()
        .map(|l| l.color[3])
        .fold(0.0f32, f32::max)
        .max(0.4);
    let [mid, out] = &mut scratch.blur;
    blur(&scratch.sum, (1.6 * scale).max(1.0), mid, out);
    let halo = &scratch.blur[1];
    let alpha = 0.62 * strength;
    let mut bgra = vec![0u8; w * h * 4];
    let mut any = false;
    let mut rows: Vec<Vec<f32>> = vec![Vec::new(); layers.len()];
    let mut hrow: Vec<f32> = Vec::new();
    for y in 0..h {
        let (iruns, wruns) = (&scratch.sum.runs.rows[y], &halo.runs.rows[y]);
        if wruns.is_empty() {
            continue;
        }
        for (i, cell) in scratch.cov[..layers.len()].iter().enumerate() {
            let row = &mut rows[i];
            if row.len() != w {
                row.resize(w, 0.0);
            }
            row.fill(0.0);
            for (k, &(x0, x1)) in cell.runs.rows[y].iter().enumerate() {
                let at = cell.offs[y][k] as usize;
                row[x0 as usize..x1 as usize]
                    .copy_from_slice(&cell.data[at..at + (x1 - x0) as usize]);
            }
        }
        if hrow.len() != w {
            hrow.resize(w, 0.0);
        }
        hrow.fill(0.0);
        for (k, &(x0, x1)) in wruns.iter().enumerate() {
            let at = halo.offs[y][k] as usize;
            hrow[x0 as usize..x1 as usize].copy_from_slice(&halo.data[at..at + (x1 - x0) as usize]);
        }
        let mut k = 0;
        for &(a, b) in wruns {
            let end = b as usize;
            let mut x = a as usize;
            while x < end {
                while k < iruns.len() && (iruns[k].1 as usize) <= x {
                    k += 1;
                }
                // Up to the next stroke's edge, or the halo's, whichever is first.
                let (next, inked) = match iruns.get(k) {
                    Some(&(x0, x1)) if (x0 as usize) <= x => ((x1 as usize).min(end), true),
                    Some(&(x0, _)) => ((x0 as usize).min(end), false),
                    None => (end, false),
                };
                if inked {
                    for i in x..next {
                        let mut c = [0f32; 4];
                        let h = hrow[i] * alpha;
                        if h > 0.0 {
                            c[3] = h;
                        }
                        for (i2, layer) in layers.iter().enumerate() {
                            let v = rows[i2][i];
                            if v <= 0.0 {
                                continue;
                            }
                            let a = v.min(1.0) * layer.color[3];
                            let keep = 1.0 - a;
                            c[0] = layer.color[0] * a + c[0] * keep;
                            c[1] = layer.color[1] * a + c[1] * keep;
                            c[2] = layer.color[2] * a + c[2] * keep;
                            c[3] = a + c[3] * keep;
                        }
                        let a = c[3].clamp(0.0, 1.0);
                        if a <= 1.0 / 512.0 {
                            continue;
                        }
                        any = true;
                        let inv = 255.0 / a;
                        let p = &mut bgra[(y * w + i) * 4..(y * w + i) * 4 + 4];
                        p[0] = (c[2] * inv).clamp(0.0, 255.0).round() as u8;
                        p[1] = (c[1] * inv).clamp(0.0, 255.0).round() as u8;
                        p[2] = (c[0] * inv).clamp(0.0, 255.0).round() as u8;
                        p[3] = (a * 255.0).round() as u8;
                    }
                } else {
                    // The halo alone: black, at its strength.
                    for i in x..next {
                        let a = (hrow[i] * alpha).clamp(0.0, 1.0);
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
    any.then(|| image(bgra))
}

/// Coverage of `polys` (pixel coordinates) on a `w` × `h` grid into `field`,
/// nonzero, packed to the x-runs each row can be nonzero in.
fn coverage(polys: &[Vec<(f32, f32)>], w: usize, h: usize, field: &mut Field) {
    field.open(w, h);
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
        return;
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
        return;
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
    // The row being filled: the spans covering it, and (in `fill`, once the row
    // is done) the pixel runs they add up to.
    let mut spans: Vec<(f32, f32)> = Vec::with_capacity(16);
    let mut runs: Vec<(u32, u32)> = Vec::with_capacity(4);
    let mut row = usize::MAX;
    for sub in first..last {
        let y = sub / SUB;
        if y != row {
            if row != usize::MAX {
                fill(field, row, &mut runs, &spans, weight);
            }
            spans.clear();
            row = y;
        }
        let yc = (sub as f32 + 0.5) / SUB as f32;
        active.retain(|&i| leaving[i as usize] > sub);
        active.extend_from_slice(&entering[sub - first]);
        crossings.clear();
        for &i in &active {
            let (x0, y0, x1, y1, dir) = edges[i as usize];
            if yc >= y0 && yc < y1 {
                crossings.push((x0 + (yc - y0) * (x1 - x0) / (y1 - y0), dir));
            }
        }
        if crossings.len() < 2 {
            continue;
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding != 0 {
                spans.push((pair[0].0, pair[1].0));
            }
        }
    }
    if row != usize::MAX {
        fill(field, row, &mut runs, &spans, weight);
    }
}

/// Writes row `y`'s `spans` into `field`, over the pixel runs they cover. The
/// spans keep the order coverage made them, so the sums land as they always
/// have; the runs are their pixel extent, sorted and merged.
pub fn fill(
    field: &mut Field,
    y: usize,
    runs: &mut Vec<(u32, u32)>,
    spans: &[(f32, f32)],
    weight: f32,
) {
    runs.clear();
    let w = field.w as f32;
    for &(a, b) in spans {
        let (a, b) = (a.max(0.0), b.min(w));
        if b > a {
            runs.push((a as u32, b.ceil() as u32));
        }
    }
    if runs.is_empty() {
        return;
    }
    runs.sort_unstable();
    let mut n = 0;
    for i in 1..runs.len() {
        if runs[i].0 <= runs[n].1 {
            runs[n].1 = runs[n].1.max(runs[i].1);
        } else {
            n += 1;
            runs[n] = runs[i];
        }
    }
    runs.truncate(n + 1);
    for &(a, b) in runs.iter() {
        field.push_run(y, a, b);
    }
    for &(a, b) in spans {
        let x = a.max(0.0) as u32;
        let Some(k) = runs.iter().position(|&(lo, hi)| x >= lo && x < hi) else {
            continue;
        };
        let (lo, hi) = runs[k];
        let at = field.offs[y][k] as usize;
        add_span(
            &mut field.data[at..at + (hi - lo) as usize],
            lo as usize,
            a,
            b,
            weight,
        );
    }
}

/// Adds one coverage span of `[a, b)` to `row`, whose first pixel is `x0` and
/// last `x0 + row.len()`: a fraction at each end, whole pixels between. The
/// span's own pixels are inside the run, so only its ends can fall short.
fn add_span(row: &mut [f32], x0: usize, a: f32, b: f32, weight: f32) {
    let end = x0 + row.len();
    let (a, b) = (
        a.clamp(x0 as f32, end as f32),
        b.clamp(x0 as f32, end as f32),
    );
    if !(b > a) {
        return;
    }
    let (ia, ib) = (a.floor() as usize, b.floor() as usize);
    if ia == ib {
        row[ia - x0] += (b - a) * weight;
        return;
    }
    row[ia - x0] += (ia as f32 + 1.0 - a) * weight;
    for x in (ia + 1)..ib {
        row[x - x0] += weight;
    }
    if ib < end {
        row[ib - x0] += (b - ib as f32) * weight;
    }
}

/// Three box passes of `radius` px (close to a Gaussian) over `src`'s runs,
/// the halo left in `out`: each pass filters across, then down, and the
/// transposed copy between them keeps both a contiguous walk.
fn blur(src: &Field, radius: f32, mid: &mut Field, out: &mut Field) {
    let r = radius.round().max(1.0) as usize;
    let mut buf: Vec<f32> = Vec::new();
    across(src, r, mid, &mut buf);
    // Five more sweeps, down and across by turns; the last transpose puts the
    // halo back into rows.
    for _ in 0..5 {
        transpose(mid, out);
        across(out, r, mid, &mut buf);
    }
    transpose(mid, out);
}

/// `src` with rows and columns swapped: its rows are its columns' runs, each
/// column's values contiguous from where its count said it starts.
fn transpose(src: &Field, dst: &mut Field) {
    dst.open(src.h, src.w);
    // Each column's length, then where its values start: one cursor a column,
    // which the scatter below also advances.
    let mut at = vec![0u32; dst.h];
    for runs in &src.runs.rows {
        for &(x0, x1) in runs {
            for x in x0..x1 {
                at[x as usize] += 1;
            }
        }
    }
    let mut total = 0;
    for start in at.iter_mut() {
        let n = *start;
        *start = total;
        total += n;
    }
    dst.data.resize(total as usize, 0.0);
    let mut filled = vec![u32::MAX; dst.h];
    for (y, runs) in src.runs.rows.iter().enumerate() {
        for (k, &(x0, x1)) in runs.iter().enumerate() {
            let from = src.offs[y][k] as usize;
            for x in x0..x1 {
                let col = x as usize;
                // `filled` holds the row after the one last written, so a run
                // starts where it no longer matches: one offset a run.
                if filled[col] != y as u32 {
                    dst.offs[col].push(at[col]);
                }
                filled[col] = y as u32 + 1;
                dst.runs.push(col, y as u32, y as u32 + 1);
                dst.data[at[col] as usize] = src.data[from + (x - x0) as usize];
                at[col] += 1;
            }
        }
    }
}

/// A box pass across `src`'s rows, `r` either side, over its runs grown by
/// `r`, which become `dst`'s runs; outside `src`'s runs counts as zero. Each
/// band's window is copied into `buf` first, so the sums walk one contiguous
/// stretch of f32 with no gap to test.
fn across(src: &Field, r: usize, dst: &mut Field, buf: &mut Vec<f32>) {
    let (w, h) = (src.w, src.h);
    dst.open(w, h);
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut bands: Vec<(usize, usize)> = Vec::with_capacity(4);
    for y in 0..h {
        bands.clear();
        bands_of(&mut bands, &src.runs.rows[y], r, w);
        if bands.is_empty() {
            continue;
        }
        for &(a, b) in &bands {
            let base = dst.push_run(y, a as u32, b as u32);
            let lo = a.saturating_sub(r);
            let hi = (b + r).min(w);
            buf.resize(hi - lo, 0.0);
            buf.fill(0.0);
            for (k, &(x0, x1)) in src.runs.rows[y].iter().enumerate() {
                let from = x0 as usize;
                let to = (x1 as usize).min(hi);
                if from >= hi || to <= lo {
                    continue;
                }
                let at = src.offs[y][k] as usize;
                let (f0, t0) = (from.max(lo), to);
                buf[f0 - lo..t0 - lo]
                    .copy_from_slice(&src.data[at + (f0 - from)..at + (t0 - from)]);
            }
            box_sums(
                buf,
                a - lo,
                b - lo,
                r,
                norm,
                &mut dst.data[base..base + (b - a)],
            );
        }
    }
}

/// The box sums of `s`'s `[a, b)` for `r` either side, into `out`. Three
/// stretches: the left edge, where the window is still filling; the body, where
/// it slides whole; and the right edge, where it runs out.
fn box_sums(s: &[f32], a: usize, b: usize, r: usize, norm: f32, out: &mut [f32]) {
    let len = s.len();
    // Empty slice, or a span past its end: nothing to sum, nothing to draw.
    if len == 0 || a >= len {
        return;
    }
    let last = len.saturating_sub(r + 1);
    let mut sum: f32 = s[a.saturating_sub(r)..=(a + r).min(len - 1)].iter().sum();
    for x in a..b.min(r) {
        out[x - a] = sum * norm;
        if let Some(&v) = s.get(x + r + 1) {
            sum += v;
        }
    }
    for x in a.max(r)..b.min(last) {
        out[x - a] = sum * norm;
        sum += s[x + r + 1] - s[x - r];
    }
    for x in a.max(r).max(last)..b {
        out[x - a] = sum * norm;
        sum -= s[x - r];
    }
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

    /// The module's tests rasterise whole pages; the timing test measures a
    /// UI-thread budget, so the suite runs one at a time rather than letting
    /// the harness's parallel tests starve it.
    static SUITE: Mutex<()> = Mutex::new(());

    fn suite() -> std::sync::MutexGuard<'static, ()> {
        SUITE.lock().expect("lock poisoned")
    }

    #[test]
    fn an_empty_span_draws_nothing() {
        let _suite = suite();
        let mut out = [1.0f32; 2];
        box_sums(&[], 0, 0, 2, 1.0, &mut out);
        assert_eq!(out, [1.0, 1.0]);
        let mut out = [1.0f32; 2];
        box_sums(&[1.0, 2.0], 5, 6, 1, 1.0, &mut out);
        assert_eq!(out, [1.0, 1.0]);
    }

    fn ref_layers(layers: &[Layer]) -> Vec<reference::Layer> {
        layers
            .iter()
            .map(|l| reference::Layer {
                polys: l.polys.clone(),
                color: l.color,
                halo: l.halo,
            })
            .collect()
    }

    /// Every mark the app draws, rasterised by this code and by `d6d3dd76`'s
    /// copy of it: the same BGRA, two units a channel at worst, boxes exact.
    #[test]
    fn every_mark_still_matches_d6d3dd76() {
        let _suite = suite();
        let paper = gpui::white();
        let selection = gpui::hsla(0.13, 0.95, 0.55, 1.0);
        let (mut marks, mut worst) = (0usize, (0i32, String::new()));
        let mut check = |label: String,
                         layers: &[Layer],
                         origin: (f32, f32),
                         extent: (f32, f32),
                         scale: f32| {
            let got = render(layers, origin, extent, scale).expect(&label);
            let want = reference::render(&ref_layers(layers), origin, extent, scale).expect(&label);
            let image = got.image.as_ref().expect("sprite");
            let size = image.size(0);
            let (w, h) = (size.width.0 as usize, size.height.0 as usize);
            let got = image.as_bytes(0).expect("frame");
            assert_eq!(
                (w, h, got.len()),
                (want.1, want.2, want.0.len()),
                "{label}: box"
            );
            let (mut d, mut at) = (0i32, 0usize);
            for (i, (a, b)) in got.iter().zip(&want.0).enumerate() {
                let e = (*a as i32 - *b as i32).abs();
                if e > d {
                    (d, at) = (e, i);
                }
            }
            let at = format!(
                "({},{}) {}",
                (at / 4) % w,
                (at / 4) / w,
                ["B", "G", "R", "A"][at % 4]
            );
            if d > worst.0 {
                worst = (d, format!("{label}: {at}"));
            }
            if label.starts_with("box") {
                assert_eq!(d, 0, "{label}: a box must be exact, worst {d} at {at}");
            }
            assert!(d <= 2, "{label}: max delta {d} at {at}");
            marks += 1;
        };
        for scale in [1.0f32, 1.5, 2.0] {
            for name in ["IMG_0001.CR3", "DSC_0001.NEF"] {
                for rating in 1..=5u8 {
                    let (layers, origin, extent) = star_plan(name, rating, paper);
                    check(
                        format!("stars {rating} {name} @{scale}"),
                        &layers,
                        origin,
                        extent,
                        scale,
                    );
                }
                for (w, h) in [(264.0f32, 176.0), (240.0, 360.0), (540.0, 360.0)] {
                    let (layers, origin, extent) = cross_plan(name, w, h, paper);
                    check(
                        format!("cross {w}x{h} {name} @{scale}"),
                        &layers,
                        origin,
                        extent,
                        scale,
                    );
                }
                for (kind, color) in [
                    (BoxInk::Strip, paper),
                    (BoxInk::Grid, paper),
                    (BoxInk::Selection, selection),
                ] {
                    for (w, h) in [(264.0f32, 176.0), (540.0, 360.0)] {
                        let (layers, origin, extent) = box_plan(kind, name, w, h, color);
                        check(
                            format!("box {kind:?} {w}x{h} {name} @{scale}"),
                            &layers,
                            origin,
                            extent,
                            scale,
                        );
                    }
                }
            }
        }
        println!("{marks} marks compared; worst {worst:?}");
    }

    /// The storage's promise: every run inside the ink's reach, sorted and
    /// apart from its neighbour, one offset a run, no value outside one.
    #[test]
    fn a_fields_runs_hold_exactly_the_ink() {
        let _suite = suite();
        let square = vec![vec![(1.5, 1.0), (4.5, 1.0), (4.5, 3.0), (1.5, 3.0)]];
        let mut cell = Field::default();
        coverage(&square, 6, 4, &mut cell);
        let mut values = 0usize;
        let mut total = 0.0f32;
        for (y, runs) in cell.runs.rows.iter().enumerate() {
            assert_eq!(cell.offs[y].len(), runs.len(), "one offset a run, row {y}");
            for (k, &(a, b)) in runs.iter().enumerate() {
                assert!(a < b, "row {y} run {k} holds nothing");
                if k > 0 {
                    assert!(
                        runs[k - 1].1 < a,
                        "row {y} run {k} touches the run before it"
                    );
                }
                assert!(
                    a >= 1 && b <= 5,
                    "row {y} run {k} reaches outside the square's x: {a}..{b}"
                );
                let at = cell.offs[y][k] as usize;
                assert_eq!(at, values, "offsets run with the data, row {y} run {k}");
                let run = &cell.data[at..at + (b - a) as usize];
                assert!(
                    run.iter().all(|v| *v > 0.0),
                    "row {y} run {k} holds a pixel the square misses"
                );
                total += run.iter().sum::<f32>();
                values += run.len();
            }
        }
        assert_eq!(cell.data.len(), values, "no value outside a run");
        assert!((total - 6.0).abs() < 1e-4, "the square's area: {total}");
    }

    /// The ink a mark lights, not just each pixel: the same pixels, over the
    /// same box, in the same strength. A run that moved, doubled or vanished
    /// shifts one of the three.
    #[test]
    fn a_mark_lights_the_same_ink_as_d6d3dd76() {
        let _suite = suite();
        let paper = gpui::white();
        let selection = gpui::hsla(0.13, 0.95, 0.55, 1.0);
        let check =
            |label: &str, layers: &[Layer], origin: (f32, f32), extent: (f32, f32), scale: f32| {
                let got = render(layers, origin, extent, scale).expect(label);
                let want =
                    reference::render(&ref_layers(layers), origin, extent, scale).expect(label);
                let got = got
                    .image
                    .as_ref()
                    .expect("sprite")
                    .as_bytes(0)
                    .expect("frame");
                let w = want.1;
                let ink = |bgra: &[u8]| {
                    let (mut n, mut mass) = (0usize, 0u64);
                    let mut box_ = (usize::MAX, usize::MAX, 0usize, 0usize);
                    for (i, p) in bgra.chunks_exact(4).enumerate() {
                        if p[3] == 0 {
                            continue;
                        }
                        n += 1;
                        mass += p[3] as u64;
                        let (x, y) = (i % w, i / w);
                        box_ = (
                            box_.0.min(x),
                            box_.1.min(y),
                            box_.2.max(x + 1),
                            box_.3.max(y + 1),
                        );
                    }
                    (n, mass, box_)
                };
                let (gn, gm, gbox) = ink(got);
                let (wn, wm, wbox) = ink(&want.0);
                assert_eq!(gbox, wbox, "{label}: the ink's box");
                assert!(
                    gn.abs_diff(wn) <= 8,
                    "{label}: {gn} lit pixels against {wn}"
                );
                let drift = (gm as f64 - wm as f64).abs() / (wm as f64).max(1.0);
                assert!(drift < 0.005, "{label}: ink strength {gm} against {wm}");
            };
        let (cross, origin, extent) = cross_plan("IMG_0001.CR3", 540.0, 360.0, paper);
        check("cross 540x360 @2", &cross, origin, extent, 2.0);
        let (cross, origin, extent) = cross_plan("DSC_0001.NEF", 264.0, 176.0, paper);
        check("cross 264x176 @1", &cross, origin, extent, 1.0);
        let (stars, origin, extent) = star_plan("IMG_0001.CR3", 5, paper);
        check("stars 5 @2", &stars, origin, extent, 2.0);
        let (stars, origin, extent) = star_plan("DSC_0001.NEF", 2, paper);
        check("stars 2 @1", &stars, origin, extent, 1.0);
        let (box_, origin, extent) =
            box_plan(BoxInk::Selection, "IMG_0001.CR3", 540.0, 360.0, selection);
        check("box selection 540x360 @2", &box_, origin, extent, 2.0);
    }

    /// A page's marks are made together, and the page then finds them cached.
    #[test]
    fn bake_makes_a_page_of_marks_once() {
        let _suite = suite();
        let mut sprites = MarkSprites::default();
        let paper = gpui::white();
        let names: Vec<String> = (0..16).map(|i| format!("IMG_{i:04}.CR3")).collect();
        let marks: Vec<Mark<'_>> = names
            .iter()
            .flat_map(|name| {
                [
                    Mark::Stars {
                        name: name.as_str(),
                        rating: 5,
                        scale: 2.0,
                        color: paper,
                    },
                    Mark::Cross {
                        name: name.as_str(),
                        w: 540.0,
                        h: 360.0,
                        scale: 2.0,
                        color: paper,
                    },
                ]
            })
            .collect();
        sprites.bake(&marks);
        assert_eq!(sprites.made, 32, "sixteen frames' stars and crosses");
        assert!(
            sprites.stars(&names[0], 5, 2.0, paper).is_some(),
            "a baked mark is a hit"
        );
        sprites.bake(&marks);
        assert_eq!(sprites.made, 32, "a warm page bakes nothing");
    }

    #[test]
    fn coverage_of_a_square_is_exact_inside_and_fractional_at_its_edges() {
        let _suite = suite();
        let square = vec![vec![(1.5, 1.0), (4.5, 1.0), (4.5, 3.0), (1.5, 3.0)]];
        let mut cell = Field::default();
        coverage(&square, 6, 4, &mut cell);
        let at = |x: usize, y: usize| cell.at(y, x);
        assert!((at(2, 1) - 1.0).abs() < 1e-5 && (at(3, 2) - 1.0).abs() < 1e-5);
        assert!(
            (at(1, 1) - 0.5).abs() < 1e-5,
            "half the pixel: {}",
            at(1, 1)
        );
        assert!((at(4, 2) - 0.5).abs() < 1e-5);
        assert_eq!(at(0, 0), 0.0);
        assert_eq!(at(5, 3), 0.0);
        let total: f32 = (0..4)
            .flat_map(|y| (0..6).map(move |x| (x, y)))
            .map(|(x, y)| cell.at(y, x))
            .sum();
        assert!((total - 6.0).abs() < 1e-4, "area 3 × 2: {total}");
    }

    #[test]
    fn nonzero_winding_fills_a_self_overlapping_star() {
        let _suite = suite();
        // A pentagram drawn in one stroke: its middle is covered twice and
        // must still be filled (nonzero), as Core Graphics and Direct2D fill it.
        let (cx, cy, r) = (20.0f32, 20.0f32, 18.0f32);
        let pts: Vec<(f32, f32)> = (0..5)
            .map(|i| {
                let a = (i as f32 * 144.0 - 90.0).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        let mut cell = Field::default();
        coverage(&[pts], 40, 40, &mut cell);
        assert!(
            cell.at(20, 20) > 0.99,
            "the pentagon in the middle is filled"
        );
        assert_eq!(cell.at(2, 2), 0.0);
    }

    #[test]
    fn star_sprites_ignore_frame_size_and_are_reused() {
        let _suite = suite();
        let mut sprites = MarkSprites::default();
        let paper = gpui::white();
        let a = sprites.stars("DSC_0001.NEF", 3, 2.0, paper).expect("made");
        let b = sprites
            .stars("DSC_0001.NEF", 3, 2.0, paper)
            .expect("cached");
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(sprites.made, 1);
        // Three stars and their halos: about 3 × 14.5 DIP across.
        assert!(a.size.0 > 35.0 && a.size.0 < 50.0, "{:?}", a.size);
        let box_ = sprites
            .pick_box(BoxInk::Selection, "DSC_0001.NEF", 240.0, 160.0, 2.0, paper)
            .expect("box");
        assert!(box_.size.0 >= 240.0 + 2.0 * negs_marks::REACH as f32 - 0.5);
        assert_eq!(
            box_.offset,
            (-(negs_marks::REACH as f32), -(negs_marks::REACH as f32))
        );
    }

    #[test]
    fn every_mark_a_page_needs_is_a_sprite() {
        let _suite = suite();
        let mut sprites = MarkSprites::default();
        let paper = gpui::white();
        // Six strip frames, a rating, a pick and a reject each: in one frame,
        // all made on the frame they are first asked for, so no mark is ever
        // painted as paths beside the sprite of the same mark.
        for i in 0..6 {
            let name = format!("IMG_{i:04}.CR3");
            assert!(sprites.stars(&name, 5, 2.0, paper).is_some(), "stars {i}");
            assert!(
                sprites
                    .pick_box(BoxInk::Grid, &name, 264.0, 176.0, 2.0, paper)
                    .is_some(),
                "pick {i}"
            );
            assert!(
                sprites.cross(&name, 264.0, 176.0, 2.0, paper).is_some(),
                "cross {i}"
            );
        }
        assert_eq!(sprites.made, 18, "each mark made once, then cached");
    }

    #[test]
    fn sprites_are_fast_enough_to_make_on_the_ui_thread() {
        let _suite = suite();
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
