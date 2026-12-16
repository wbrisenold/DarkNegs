//! Marks drawn in pencil, as geometry: the stroke under a word, rings,
//! hand-drawn stars, the reject's cross, the pick's box. Each is a port of the
//! macOS app's Swift (`Theme.swift` `PencilStroke` and `PencilRing`,
//! `HandStar.swift`, `RejectCross.swift`, `PickBox.swift`), with the same hash
//! and random numbers in the same order, so a photograph gets the same star,
//! cross and box on both. Plain Rust: the Windows app turns these into Direct2D
//! geometry (`ui/d2d.rs`).

mod cross;
mod pencil;
mod pick;
mod star;

pub use cross::{CrossKind, CrossStroke, cross_kind, cross_strokes};
pub use pencil::{PENCIL_HEIGHT, PENCIL_WIDTH, HIGHLIGHTER_WIDTH, RING_LINE_WIDTH, RING_OUTSET, Radii, Style, pencil, ring, ring_tilt};
pub use pick::{BoxFit, BoxKind, PickBox, REACH, box_kind, pick_box, pick_box_grid, pick_box_selection, pick_box_strip};
pub use star::{STAR_GAP, STAR_SIZE, star_path, star_seed, star_strokes};

/// Point in mark geometry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt {
    /// X coordinate.
    pub x: f64,
    /// Y coordinate.
    pub y: f64,
}

/// Build [`Pt`].
pub const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Axis-aligned rectangle in mark geometry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Rect {
    /// Build [`Rect`].
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    /// Right edge.
    pub fn max_x(&self) -> f64 {
        self.x + self.w
    }
    /// Bottom edge.
    pub fn max_y(&self) -> f64 {
        self.y + self.h
    }
    /// Horizontal middle.
    pub fn mid_x(&self) -> f64 {
        self.x + self.w / 2.0
    }
    /// Vertical middle.
    pub fn mid_y(&self) -> f64 {
        self.y + self.h / 2.0
    }
}

/// One path step, as Core Graphics and Direct2D take them.
#[expect(
    clippy::exhaustive_enums,
    reason = "closed path-command set; every renderer handles every variant"
)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    /// Move pen to point.
    Move(Pt),
    /// Straight line to point.
    Line(Pt),
    /// Two control points, then end.
    Cubic(Pt, Pt, Pt),
    /// Close subpath.
    Close,
}

/// Outline to fill or line to stroke.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path(pub Vec<Seg>);

impl Path {
    /// A closed polygon through `points`, as Swift's `addLines` + `closeSubpath`.
    pub fn polygon(points: &[Pt]) -> Self {
        let mut segs = Vec::with_capacity(points.len() + 1);
        for (i, &p) in points.iter().enumerate() {
            segs.push(if i == 0 { Seg::Move(p) } else { Seg::Line(p) });
        }
        if !points.is_empty() {
            segs.push(Seg::Close);
        }
        Path(segs)
    }

    /// Every figure closed.
    pub fn closed(&self) -> bool {
        matches!(self.0.last(), Some(Seg::Close))
    }

    /// Tightest box round the path (Bézier extremes, not control points), as
    /// `boundingBoxOfPath`. `None` when empty.
    pub fn bounds(&self) -> Option<Rect> {
        let mut b: Option<(f64, f64, f64, f64)> = None;
        let mut add = |p: Pt| {
            b = Some(b.map_or((p.x, p.y, p.x, p.y), |(x0, y0, x1, y1)| (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y))));
        };
        let mut at = pt(0.0, 0.0);
        for seg in &self.0 {
            match *seg {
                Seg::Move(p) | Seg::Line(p) => {
                    add(p);
                    at = p;
                }
                Seg::Cubic(c1, c2, p) => {
                    add(p);
                    for t in cubic_extremes(at, c1, c2, p) {
                        add(cubic_at(at, c1, c2, p, t));
                    }
                    at = p;
                }
                Seg::Close => {}
            }
        }
        b.map(|(x0, y0, x1, y1)| Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

fn cubic_at(start: Pt, first: Pt, second: Pt, end: Pt, share: f64) -> Pt {
    let inverted = 1.0 - share;
    let blend = |p0: f64, p1: f64, p2: f64, p3: f64| {
        inverted * inverted * inverted * p0
            + 3.0 * inverted * inverted * share * p1
            + 3.0 * inverted * share * share * p2
            + share * share * share * p3
    };
    pt(
        blend(start.x, first.x, second.x, end.x),
        blend(start.y, first.y, second.y, end.y),
    )
}

/// Parameters in (0, 1) where a cubic turns in x or y.
fn cubic_extremes(start: Pt, first: Pt, second: Pt, end: Pt) -> impl Iterator<Item = f64> {
    let roots = |p0: f64, p1: f64, p2: f64, p3: f64| {
        // Derivative coefficients, over 3.
        let (qa, qb, qc) = (
            -p0 + 3.0 * p1 - 3.0 * p2 + p3,
            2.0 * (p0 - 2.0 * p1 + p2),
            p1 - p0,
        );
        let mut out = [f64::NAN; 2];
        if qa.abs() < 1e-12 {
            if qb.abs() > 1e-12 {
                out[0] = -qc / qb;
            }
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            if disc >= 0.0 {
                let root = disc.sqrt();
                out = [(-qb + root) / (2.0 * qa), (-qb - root) / (2.0 * qa)];
            }
        }
        out
    };
    let [x0, x1] = roots(start.x, first.x, second.x, end.x);
    let [y0, y1] = roots(start.y, first.y, second.y, end.y);
    [x0, x1, y0, y1].into_iter().filter(|t| *t > 0.0 && *t < 1.0)
}

// MARK: The page's numbers (RejectCross.swift)

/// FNV-1a over the name's UTF-16 units, as the mockup pages hash it.
pub fn hash(name: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for unit in name.encode_utf16() {
        h = (h ^ u32::from(unit)).wrapping_mul(16_777_619);
    }
    h
}

/// mulberry32, as pages' `rng`.
#[derive(Clone, Copy, Debug)]
pub struct Random {
    state: u32,
}

impl Random {
    /// Seed generator with `seed`.
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }
    /// Next value in `0.0..1.0`.
    #[expect(
        clippy::should_implement_trait,
        reason = "name comes from reference port; value generator, not iterator"
    )]
    pub fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let s = self.state;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(0b11_1101 | t))) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    /// ±`m`, evenly.
    fn jitter(&mut self, m: f64) -> f64 {
        (self.next() - 0.5) * 2.0 * m
    }
}

/// Width along a stroke, from keyframes `(t, width)` eased between.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Profile(pub(crate) &'static [(f64, f64)]);

impl Profile {
    pub(crate) fn width(&self, t: f64) -> f64 {
        let keys = self.0;
        for i in 1..keys.len() {
            if t <= keys[i].0 {
                let ((t0, w0), (t1, w1)) = (keys[i - 1], keys[i]);
                return lerp(w0, w1, smooth((t - t0) / (t1 - t0)));
            }
        }
        keys[keys.len() - 1].1
    }
}

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// The page's `x || 1`.
pub(crate) fn non_zero(x: f64) -> f64 {
    if x == 0.0 { 1.0 } else { x }
}

/// `part / whole` as `f64`; stroke sizes small.
pub(crate) fn index_ratio(part: usize, whole: usize) -> f64 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "stroke counts small; fraction needs low precision"
    )]
    let ratio = part as f64 / whole as f64;
    ratio
}

/// Positive length rounded up to step count.
pub(crate) fn ceil_index(value: f64) -> usize {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "length finite and non-negative"
    )]
    let index = value.ceil() as usize;
    index
}

/// Varying-width stroke along any centreline, as filled outline with round
/// ends: `width(t)` at share `t` along (PickBox.ribbon).
pub(crate) fn ribbon(points: &[Pt], width: impl Fn(f64) -> f64) -> Vec<Pt> {
    let count = points.len();
    if count < 2 {
        return Vec::new();
    }
    let mut lengths = vec![0.0; count];
    for i in 1..count {
        lengths[i] = lengths[i - 1]
            + (points[i].x - points[i - 1].x).hypot(points[i].y - points[i - 1].y);
    }
    let total = non_zero(lengths[count - 1]);
    let (mut left, mut right) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let (mut tangent, mut half) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for i in 0..count {
        let (before, after) = (
            points[i.saturating_sub(1)],
            points[(i + 1).min(count - 1)],
        );
        let (tx, ty) = (after.x - before.x, after.y - before.y);
        let length = non_zero(tx.hypot(ty));
        let width_half = width(lengths[i] / total) / 2.0;
        tangent.push(pt(tx / length, ty / length));
        half.push(width_half);
        left.push(pt(
            points[i].x - ty / length * width_half,
            points[i].y + tx / length * width_half,
        ));
        right.push(pt(
            points[i].x + ty / length * width_half,
            points[i].y - tx / length * width_half,
        ));
    }
    // Half circle round `point`, left side to right, bulging along `t` × `d`.
    let cap = |point: Pt, direction: Pt, radius: f64, side: f64| {
        (1..6).map(move |step| {
            let angle = f64::from(step) / 6.0 * std::f64::consts::PI;
            let (cosine, sine) = (angle.cos(), angle.sin());
            pt(
                point.x + (-direction.y * cosine * side) * radius
                    + direction.x * sine * radius * side,
                point.y + (direction.x * cosine * side) * radius
                    + direction.y * sine * radius * side,
            )
        })
    };
    let mut out = Vec::with_capacity(2 * count + 10);
    out.extend_from_slice(&left);
    out.extend(cap(points[count - 1], tangent[count - 1], half[count - 1], 1.0));
    out.extend(right.iter().rev());
    out.extend(cap(points[0], tangent[0], half[0], -1.0));
    out
}

#[cfg(test)]
pub(crate) mod testing {
    use super::Pt;

    /// First point, one a third round, last, against page numbers (two places).
    pub(crate) fn check_outline(label: &str, points: &[Pt], count: usize, want: [(f64, f64); 3]) {
        assert_eq!(points.len(), count, "{label}: point count");
        let n = points.len();
        for (p, w) in [points[0], points[n / 3], points[n - 1]].iter().zip(want) {
            assert!((p.x - w.0).abs() < 0.006 && (p.y - w.1).abs() < 0.006, "{label}: {p:?} against {w:?}");
        }
    }
}
