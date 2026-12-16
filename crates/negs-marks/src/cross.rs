//! Reject's cross (round 14, `r14-reject.html`; RejectCross.swift): one of two
//! hand-drawn crosses, chosen from the file name, with its own bow, wobble,
//! weight and retrace.
//!
//! - **Loose:** drawn fast. Each stroke starts short of one corner, runs past
//!   the other and ends in a flick; the second is a little lighter.
//! - **Gone over twice:** a thinner line traced again just beside itself.

use crate::{Profile, Pt, Random, hash, index_ratio, lerp, pt};

/// Hand-drawn cross style.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossKind {
    /// Fast loose stroke.
    Loose,
    /// Thinner line traced twice.
    Twice,
}

/// One stroke: filled outline, drawn in `paper` at `opacity`.
#[derive(Clone, Debug, PartialEq)]
pub struct CrossStroke {
    /// Filled outline points.
    pub outline: Vec<Pt>,
    /// Alpha at draw.
    pub opacity: f64,
}

/// One cross style. Lengths in points.
#[derive(Clone, Copy)]
struct Style {
    inset: f64,
    jitter: f64,
    /// How far short of first corner a stroke starts (+), as range.
    start: Option<(f64, f64)>,
    /// How far short of last corner stroke ends: − runs past it.
    end: Option<(f64, f64)>,
    /// Bow at middle, share of stroke length.
    bow: f64,
    /// Chance stroke bows other way.
    bow_flip: f64,
    wobble: f64,
    passes: usize,
    retrace: f64,
    pass_opacity: f64,
    profile: Profile,
    scale: f64,
    opacity: f64,
    /// Second stroke width scale and opacity, if they differ.
    second: Option<(f64, f64)>,
}

const LOOSE: Style = Style {
    inset: 12.0,
    jitter: 3.0,
    start: Some((10.0, 24.0)),
    end: Some((-14.0, -5.0)),
    bow: 0.0,
    bow_flip: 0.5,
    wobble: 0.0,
    passes: 1,
    retrace: 0.0,
    pass_opacity: 1.0,
    profile: Profile(&[(0.0, 2.2), (0.1, 3.0), (0.7, 2.4), (1.0, 0.2)]),
    scale: 1.0,
    opacity: 0.9,
    second: None,
};

const TWICE: Style = Style {
    inset: 8.0,
    jitter: 2.0,
    start: None,
    end: None,
    bow: 0.02,
    bow_flip: 0.3,
    wobble: 0.45,
    passes: 2,
    retrace: 0.0,
    pass_opacity: 1.0,
    profile: Profile(&[(0.0, 0.7), (0.12, 1.7), (0.8, 1.5), (1.0, 0.4)]),
    scale: 1.0,
    opacity: 0.95,
    second: None,
};

/// Style a name draws, with its own spread (page's `mixed`).
fn style(random: &mut Random) -> (CrossKind, Style) {
    if random.next() < 0.5 {
        let mut style = LOOSE;
        style.scale = lerp(0.85, 1.15, random.next());
        style.bow = lerp(0.025, 0.05, random.next());
        style.wobble = lerp(0.5, 1.0, random.next());
        style.second = Some((lerp(0.8, 1.0, random.next()), 0.8));
        return (CrossKind::Loose, style);
    }
    let mut style = TWICE;
    style.scale = lerp(0.85, 1.2, random.next());
    style.retrace = lerp(1.2, 2.3, random.next());
    style.pass_opacity = lerp(0.55, 0.8, random.next());
    (CrossKind::Twice, style)
}

/// Cross style name draws.
pub fn cross_kind(name: &str) -> CrossKind {
    style(&mut Random::new(hash(name))).0
}

/// Strokes for picture this size: top left to bottom right, then top right to
/// bottom left, as a hand draws an X.
pub fn cross_strokes(width: f64, height: f64, name: &str) -> Vec<CrossStroke> {
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let mut random = Random::new(hash(name));
    let style = style(&mut random).1;
    let inset = style.inset;
    let corners = [
        (pt(inset, inset), pt(width - inset, height - inset)),
        (pt(width - inset, inset), pt(inset, height - inset)),
    ];
    let mut strokes = Vec::new();
    for (index, (start, end)) in corners.into_iter().enumerate() {
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            continue;
        }
        let (ux, uy) = (dx / length, dy / length);
        let start_offset =
            style.start.map_or(0.0, |range| lerp(range.0, range.1, random.next()));
        let end_offset = style.end.map_or(0.0, |range| lerp(range.0, range.1, random.next()));
        let ax = start.x + ux * start_offset + random.jitter(style.jitter);
        let ay = start.y + uy * start_offset + random.jitter(style.jitter);
        let bx = end.x - ux * end_offset + random.jitter(style.jitter);
        let by = end.y - uy * end_offset + random.jitter(style.jitter);
        let (mut scale, mut opacity) = (style.scale, style.opacity);
        if index == 1
            && let Some(second) = style.second
        {
            (scale, opacity) = second;
        }
        for pass in 0..style.passes {
            let offset = if pass > 0 {
                style.retrace * if random.next() < 0.5 { -1.0 } else { 1.0 }
            } else {
                0.0
            };
            let (nx, ny) = (-uy * offset, ux * offset);
            let from = pt(ax + nx + random.jitter(style.jitter) * 0.4, ay + ny);
            let to = pt(bx + nx, by + ny + random.jitter(style.jitter) * 0.4);
            let outline = outline(from, to, &style, scale, &mut random);
            let pass_opacity = if pass > 0 { style.pass_opacity } else { 1.0 };
            strokes.push(CrossStroke {
                outline,
                opacity: opacity * pass_opacity,
            });
        }
    }
    strokes
}

const OUTLINE_STEPS: usize = 56;

/// One stroke as filled outline: bowed, slightly wobbling line from `a` to
/// `b`, width following profile, round ends.
fn outline(start: Pt, end: Pt, style: &Style, scale: f64, random: &mut Random) -> Vec<Pt> {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let length = dx.hypot(dy);
    let (nx, ny) = (-dy / length, dx / length);
    let bow_size = style.bow * length * (0.6 + 0.8 * random.next());
    let bow = bow_size * if random.next() < style.bow_flip { -1.0 } else { 1.0 };
    let (cx, cy) = (
        start.x.midpoint(end.x) + nx * bow * 2.0,
        start.y.midpoint(end.y) + ny * bow * 2.0,
    );
    let amp = style.wobble * (0.5 + random.next());
    let frequency = 1.2 + 1.6 * random.next();
    let phase = random.next() * std::f64::consts::TAU;
    let mut centre = Vec::with_capacity(OUTLINE_STEPS + 1);
    for index in 0..=OUTLINE_STEPS {
        let share = index_ratio(index, OUTLINE_STEPS);
        let inverted = 1.0 - share;
        let wave = (std::f64::consts::PI * share).sin()
            * amp
            * (std::f64::consts::TAU * frequency * share + phase).sin();
        let point_x = inverted * inverted * start.x
            + 2.0 * inverted * share * cx
            + share * share * end.x
            + nx * wave;
        let point_y = inverted * inverted * start.y
            + 2.0 * inverted * share * cy
            + share * share * end.y
            + ny * wave;
        centre.push((pt(point_x, point_y), style.profile.width(share) * scale));
    }
    let (mut left, mut right) = (
        Vec::with_capacity(OUTLINE_STEPS + 1),
        Vec::with_capacity(OUTLINE_STEPS + 1),
    );
    for index in 0..=OUTLINE_STEPS {
        let (point, width) = centre[index];
        let (before, after) = (
            centre[index.saturating_sub(1)].0,
            centre[(index + 1).min(OUTLINE_STEPS)].0,
        );
        let (tx, ty) = (after.x - before.x, after.y - before.y);
        let tl = if tx.hypot(ty) == 0.0 {
            1.0
        } else {
            tx.hypot(ty)
        };
        let half = width / 2.0;
        left.push(pt(point.x - ty / tl * half, point.y + tx / tl * half));
        right.push(pt(point.x + ty / tl * half, point.y - tx / tl * half));
    }
    // Half circle round `sample`, one side of stroke to other.
    let cap = |sample: (Pt, f64), from: Pt, to: Pt| {
        let a0 = (from.y - sample.0.y).atan2(from.x - sample.0.x);
        let half = sample.1 / 2.0;
        let mut a1 = (to.y - sample.0.y).atan2(to.x - sample.0.x);
        while a1 < a0 {
            a1 += std::f64::consts::TAU;
        }
        if a1 - a0 > 3.3 {
            a1 -= std::f64::consts::TAU;
        }
        (1..6).map(move |step| {
            let angle = lerp(a0, a1, f64::from(step) / 6.0);
            pt(
                sample.0.x + angle.cos() * half,
                sample.0.y + angle.sin() * half,
            )
        })
    };
    let mut points = Vec::with_capacity(2 * OUTLINE_STEPS + 12);
    points.extend_from_slice(&left);
    points.extend(cap(centre[OUTLINE_STEPS], left[OUTLINE_STEPS], right[OUTLINE_STEPS]));
    points.extend(right.iter().rev());
    points.extend(cap(centre[0], right[0], left[0]));
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Path;

    type Photo = (&'static str, u32, [f64; 2], &'static [(f64, f64)], &'static [f64]);

    /// From RejectCrossTests.swift: page script on `mixed(200, 140, name)`:
    /// hash, first two random numbers, each stroke's start and opacity.
    const FROM_THE_PAGE: &[Photo] = &[
        ("DSC_6435.NEF", 2_972_515_683, [0.212_829_355, 0.331_041_164], &[(24.84, 19.71), (173.45, 18.11)], &[0.9, 0.8]),
        ("DSC_5784.NEF", 1_338_732_189, [0.090_616_154, 0.541_751_701], &[(22.24, 24.10), (172.57, 17.38)], &[0.9, 0.8]),
        ("IMG_0001.JPG", 2_515_027_847, [0.705_942_326, 0.111_862_622], &[(5.90, 10.17), (5.79, 11.72), (191.77, 5.74), (191.37, 4.19)], &[0.95, 0.69, 0.95, 0.69]),
        ("DSC_8200.NEF", 2_362_156_491, [0.952_154_420, 0.436_344_665], &[(6.83, 7.86), (5.85, 9.28), (192.66, 8.28), (192.06, 6.88)], &[0.95, 0.66, 0.95, 0.66]),
    ];

    #[test]
    fn matches_the_drawing() {
        for (name, seed, first, starts, opacities) in FROM_THE_PAGE {
            assert_eq!(hash(name), *seed, "{name}");
            let mut random = Random::new(*seed);
            for value in first {
                assert!((random.next() - value).abs() < 1e-9, "{name}");
            }
            let strokes = cross_strokes(200.0, 140.0, name);
            assert_eq!(strokes.len(), starts.len(), "{name}");
            for (stroke, (x, y)) in strokes.iter().zip(starts.iter()) {
                let p = stroke.outline[0];
                assert!((p.x - x).abs() < 0.006 && (p.y - y).abs() < 0.006, "{name}: {p:?} against ({x}, {y})");
            }
            for (stroke, opacity) in strokes.iter().zip(opacities.iter()) {
                assert!((stroke.opacity - opacity).abs() < 0.006, "{name}");
            }
        }
    }

    #[test]
    fn the_same_photograph_always_gets_the_same_cross() {
        let a = cross_strokes(214.0, 140.0, "DSC_6435.NEF");
        assert_eq!(a, cross_strokes(214.0, 140.0, "DSC_6435.NEF"));
        assert_ne!(a, cross_strokes(214.0, 140.0, "DSC_6436.NEF"));
    }

    #[test]
    fn both_crosses_turn_up() {
        let loose = (0..40).filter(|n| cross_kind(&format!("DSC_{}.NEF", 7000 + n)) == CrossKind::Loose).count();
        assert!((8..=32).contains(&loose), "{loose} of 40 loose");
        assert_eq!(cross_strokes(200.0, 140.0, "DSC_6435.NEF").len(), 2);
        assert_eq!(cross_strokes(200.0, 140.0, "IMG_0001.JPG").len(), 4);
        assert_eq!(cross_kind("DSC_6435.NEF"), CrossKind::Loose);
        assert_eq!(cross_kind("IMG_0001.JPG"), CrossKind::Twice);
    }

    #[test]
    fn draws_inside_the_smallest_frames() {
        for n in 0..40 {
            let name = format!("DSC_{}.NEF", 7000 + n);
            for (w, h) in [(86.0, 140.0), (264.0, 176.0), (0.0, 0.0)] {
                for stroke in cross_strokes(w, h, &name) {
                    let b = Path::polygon(&stroke.outline).bounds().unwrap();
                    assert!(b.x.is_finite() && b.y.is_finite(), "{name}");
                    // Loose stroke may run a few points past corner.
                    assert!(b.x + 6.0 >= 0.0 && b.y + 6.0 >= 0.0 && b.max_x() - 6.0 <= w && b.max_y() - 6.0 <= h, "{name} {w}×{h} {b:?}");
                }
            }
        }
    }
}
