//! Box drawn in grease pencil round a picture (rounds 20 and 21,
//! `r20-box.html`, B; PickBox.swift): a pick's box, and the grid selection's
//! second box over it. Each name draws one of three:
//!
//! - **Four:** four separate sides, crossing at the corners.
//! - **Loop:** one stroke round, its end running past its start.
//! - **Two:** down and across, then across and up, meeting at the corners.

use crate::{Profile, Pt, Random, ceil_index, hash, index_ratio, lerp, non_zero, pt, ribbon};

/// How far outside picture a box may draw: yellow box 8 pt, corner jitter,
/// overshoot up to 12 pt, stroke width and wobble, tilt on a wide picture.
pub const REACH: f64 = 32.0;

/// Hand-drawn box style.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKind {
    /// Four separate sides crossing corners.
    Four,
    /// One stroke round, end running past start.
    Loop,
    /// Two strokes meeting at corners.
    Two,
}

/// How tight box corners and overshoot stay.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxFit {
    /// Full overshoot and corner jitter.
    Loose,
    /// Short overshoot and corner jitter.
    Tight,
}

/// One name's box: kind, outlines and tilt.
#[derive(Clone, Debug, PartialEq)]
pub struct PickBox {
    /// Chosen box style.
    pub kind: BoxKind,
    /// Each stroke as filled outline, before tilt, in picture coords.
    pub strokes: Vec<Vec<Pt>>,
    /// Tilt round picture centre, degrees clockwise.
    pub tilt: f64,
}

const PROFILE: Profile = Profile(&[(0.0, 1.4), (0.05, 2.9), (0.85, 2.6), (1.0, 0.9)]);

/// Pick in grid: 3 pt out.
pub fn pick_box_grid(w: f64, h: f64, name: &str) -> PickBox {
    pick_box(w, h, 3.0, name, BoxFit::Loose, 1.0)
}

/// Pick in strip: 2 pt out, overshoots kept short.
pub fn pick_box_strip(w: f64, h: f64, name: &str) -> PickBox {
    pick_box(w, h, 2.0, name, BoxFit::Tight, 1.0)
}

/// Grid selection: second box, 8 pt out, 4 pt line (page's "Yellow line"
/// over its 2.6 pt stroke).
pub fn pick_box_selection(w: f64, h: f64, name: &str) -> PickBox {
    pick_box(w, h, 8.0, &format!("{name}\u{00B7}second"), BoxFit::Loose, 4.0 / 2.6)
}

fn seed(name: &str) -> u32 {
    hash(&format!("{name}\u{00B7}box"))
}

fn kind_of(share: f64) -> BoxKind {
    if share < 0.36 {
        BoxKind::Four
    } else if share < 0.7 {
        BoxKind::Loop
    } else {
        BoxKind::Two
    }
}

/// Box style name draws.
pub fn box_kind(name: &str) -> BoxKind {
    kind_of(Random::new(seed(name)).next())
}

/// Stroke centrelines for `kind`; corners moved `over` outside.
fn box_ways(
    kind: BoxKind,
    corners: &[Pt; 4],
    over: f64,
    random: &mut Random,
) -> Vec<Vec<Pt>> {
    // `from` moved `distance` further from `to`.
    let ext = |from: Pt, to: Pt, distance: f64| {
        let (dx, dy) = (from.x - to.x, from.y - to.y);
        let length = non_zero(dx.hypot(dy));
        pt(from.x + dx / length * distance, from.y + dy / length * distance)
    };
    let at = |start: Pt, end: Pt, share: f64| {
        pt(lerp(start.x, end.x, share), lerp(start.y, end.y, share))
    };

    match kind {
        BoxKind::Four => (0..4)
            .map(|index| {
                let (start, end) = (corners[index], corners[(index + 1) % 4]);
                let from = ext(start, end, lerp(-2.0, over * 0.6, random.next()));
                let to = ext(end, start, lerp(-1.0, over, random.next()));
                vec![from, to]
            })
            .collect(),
        BoxKind::Loop => {
            let start_share = lerp(0.1, 0.4, random.next());
            let mut end = at(
                corners[0],
                corners[1],
                0.95f64.min(start_share + lerp(0.1, 0.3, random.next())),
            );
            end.y += random.jitter(2.5);
            vec![vec![
                at(corners[0], corners[1], start_share),
                corners[1],
                corners[2],
                corners[3],
                corners[0],
                end,
            ]]
        }
        BoxKind::Two => {
            let a0 = ext(corners[3], corners[0], lerp(-2.0, over * 0.5, random.next()));
            let a2 = ext(corners[1], corners[0], lerp(0.0, over, random.next()));
            let b0 = ext(corners[1], corners[2], lerp(-4.0, 2.0, random.next()));
            let b2 = ext(corners[3], corners[2], lerp(0.0, over, random.next()));
            vec![vec![a0, corners[0], a2], vec![b0, corners[2], b2]]
        }
    }
}

/// Box round `width` × `height` picture, `outset` outside. `fit` keeps
/// corners and overshoots small (strip); `weight` scales stroke.
pub fn pick_box(
    width: f64,
    height: f64,
    outset: f64,
    name: &str,
    fit: BoxFit,
    weight: f64,
) -> PickBox {
    let mut random = Random::new(seed(name));
    let kind = kind_of(random.next());
    let (over, cj) = match fit {
        BoxFit::Tight => (4.0, 1.5),
        BoxFit::Loose => (12.0, 2.6),
    };
    let mut corners = [Pt::default(); 4];
    for (index, (corner_x, corner_y)) in [
        (-outset, -outset),
        (width + outset, -outset),
        (width + outset, height + outset),
        (-outset, height + outset),
    ]
    .into_iter()
    .enumerate()
    {
        let offset_x = random.jitter(cj);
        let offset_y = random.jitter(cj);
        corners[index] = pt(corner_x + offset_x, corner_y + offset_y);
    }
    let ways = box_ways(kind, &corners, over, &mut random);
    let scale = lerp(0.85, 1.2, random.next()) * weight;
    let tilt = random.jitter(0.6);
    let wobble = lerp(0.3, 0.9, random.next());
    let period = lerp(70.0, 150.0, random.next());
    let phase = random.next() * std::f64::consts::TAU;

    let mut strokes = Vec::with_capacity(ways.len());
    for way in ways {
        // Each leg in ~3 pt steps, bowed slightly.
        let mut points = Vec::new();
        for index in 0..way.len() - 1 {
            let (start, end) = (way[index], way[index + 1]);
            let length = non_zero((end.x - start.x).hypot(end.y - start.y));
            let steps = 2usize.max(ceil_index(length / 3.0));
            let (nx, ny) = (-(end.y - start.y) / length, (end.x - start.x) / length);
            let bow = random.jitter(2.2f64.min(length * 0.012));
            for step in 0..steps {
                let share = index_ratio(step, steps);
                let bend = (std::f64::consts::PI * share).sin() * bow;
                points.push(pt(
                    lerp(start.x, end.x, share) + nx * bend,
                    lerp(start.y, end.y, share) + ny * bend,
                ));
            }
        }
        points.push(way[way.len() - 1]);
        let points = smooth_points(&points, 2);
        // Slow wobble across line, by distance along it.
        let mut along = 0.0;
        let mut wobbled = Vec::with_capacity(points.len());
        for index in 0..points.len() {
            let point = points[index];
            if index > 0 {
                along += (point.x - points[index - 1].x)
                    .hypot(point.y - points[index - 1].y);
            }
            let (before, after) = (
                points[index.saturating_sub(1)],
                points[(index + 1).min(points.len() - 1)],
            );
            let (tx, ty) = (after.x - before.x, after.y - before.y);
            let tl = non_zero(tx.hypot(ty));
            let offset = wobble * (std::f64::consts::TAU * along / period + phase).sin();
            wobbled.push(pt(
                point.x - ty / tl * offset,
                point.y + tx / tl * offset,
            ));
        }
        strokes.push(ribbon(&wobbled, |share| PROFILE.width(share) * scale));
    }
    PickBox { kind, strokes, tilt }
}

/// Each point but ends moved to mean of `k` either side.
fn smooth_points(points: &[Pt], k: usize) -> Vec<Pt> {
    (0..points.len())
        .map(|index| {
            if index == 0 || index == points.len() - 1 {
                return points[index];
            }
            let (mut sum_x, mut sum_y, mut count) = (0.0, 0.0, 0.0);
            for point in
                &points[index.saturating_sub(k)..=(index + k).min(points.len() - 1)]
            {
                sum_x += point.x;
                sum_y += point.y;
                count += 1.0;
            }
            pt(sum_x / count, sum_y / count)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check_outline;
    use crate::{Path, Rect};

    struct Photo {
        name: &'static str,
        size: (f64, f64),
        outset: f64,
        fit: BoxFit,
        weight: f64,
        hash: u32,
        kind: BoxKind,
        tilt: f64,
        strokes: &'static [(usize, [(f64, f64); 3])],
    }

    /// From PickBoxTests.swift: page's `boxPaths` on same names.
    const FROM_THE_PAGE: &[Photo] = &[
        Photo { name: "DSC_6435.NEF", size: (264.0, 176.0), outset: 3.0, fit: BoxFit::Loose, weight: 1.0, hash: 2_056_138_581, kind: BoxKind::Four, tilt: -0.59, strokes: &[
            (206, [(-8.41, -0.79), (193.73, -2.11), (-8.74, -0.88)]),
            (138, [(268.14, -1.58), (264.9, 136.16), (268.24, -1.9)]),
            (202, [(269.28, 181.45), (69.25, 177.21), (269.6, 181.55)]),
            (136, [(-4.62, 177.63), (-4.02, 43.08), (-4.71, 177.95)]),
        ] },
        Photo { name: "DSC_5784.NEF", size: (266.0, 176.0), outset: 3.0, fit: BoxFit::Loose, weight: 1.0, hash: 1_189_942_715, kind: BoxKind::Loop, tilt: 0.0, strokes: &[
            (668, [(70.5, -2.14), (-1.59, 174.03), (70.19, -2.23)]),
        ] },
        Photo { name: "DSC_6448.NEF", size: (117.0, 176.0), outset: 3.0, fit: BoxFit::Loose, weight: 1.0, hash: 1_833_535_613, kind: BoxKind::Loop, tilt: 0.56, strokes: &[
            (452, [(38.51, -3.2), (0.39, 124.35), (38.13, -3.32)]),
        ] },
        Photo { name: "DSC_7006.NEF", size: (264.0, 176.0), outset: 3.0, fit: BoxFit::Loose, weight: 1.0, hash: 1_275_140_550, kind: BoxKind::Two, tilt: -0.13, strokes: &[
            (318, [(-4.46, 182.24), (130.35, -0.59), (-4.55, 182.61)]),
            (316, [(267.83, 1.74), (127.29, 176.95), (267.92, 1.36)]),
        ] },
        // Strip: 2 pt out, tight.
        Photo { name: "IMG_0001.JPG", size: (210.0, 140.0), outset: 2.0, fit: BoxFit::Tight, weight: 1.0, hash: 1_738_235_033, kind: BoxKind::Four, tilt: -0.15, strokes: &[
            (158, [(-1.63, -0.65), (152.78, 1.22), (-2.01, -0.75)]),
            (108, [(213.05, 1.02), (210.9, 108.06), (213.16, 0.64)]),
            (156, [(210.36, 140.7), (56.28, 139.43), (210.75, 140.8)]),
            (108, [(-3.16, 140.76), (-0.51, 34.3), (-3.27, 141.14)]),
        ] },
        Photo { name: "DSC_7007.NEF", size: (100.0, 140.0), outset: 2.0, fit: BoxFit::Tight, weight: 1.0, hash: 969_449_513, kind: BoxKind::Two, tilt: 0.27, strokes: &[
            (182, [(-0.93, 144.85), (29.92, 0.0), (-1.03, 145.27)]),
            (180, [(100.66, -0.05), (65.64, 141.42), (100.79, -0.46)]),
        ] },
        // Selection: name + "·second", 8 pt out, weight 4 / 2.6.
        Photo { name: "DSC_6435.NEF\u{00B7}second", size: (264.0, 176.0), outset: 8.0, fit: BoxFit::Loose, weight: 4.0 / 2.6, hash: 4_080_007_402, kind: BoxKind::Loop, tilt: 0.08, strokes: &[
            (688, [(96.6, -7.38), (-4.56, 138.58), (95.97, -7.58)]),
        ] },
        Photo { name: "DSC_5784.NEF\u{00B7}second", size: (266.0, 176.0), outset: 8.0, fit: BoxFit::Loose, weight: 4.0 / 2.6, hash: 2_258_131_768, kind: BoxKind::Four, tilt: -0.43, strokes: &[
            (206, [(-13.07, -6.6), (189.88, -7.2), (-13.69, -6.75)]),
            (144, [(271.51, -10.8), (271.41, 131.71), (271.65, -11.43)]),
            (208, [(278.52, 183.19), (71.65, 183.21), (279.15, 183.33)]),
            (144, [(-8.15, 182.6), (-7.56, 40.08), (-8.31, 183.22)]),
        ] },
    ];

    #[test]
    fn matches_the_drawing() {
        for photo in FROM_THE_PAGE {
            assert_eq!(seed(photo.name), photo.hash, "{}", photo.name);
            assert_eq!(box_kind(photo.name), photo.kind, "{}", photo.name);
            let b = pick_box(photo.size.0, photo.size.1, photo.outset, photo.name, photo.fit, photo.weight);
            assert_eq!(b.kind, photo.kind, "{}", photo.name);
            assert!((b.tilt - photo.tilt).abs() < 0.006, "{}: tilt {}", photo.name, b.tilt);
            assert_eq!(b.strokes.len(), photo.strokes.len(), "{}", photo.name);
            for (points, (count, want)) in b.strokes.iter().zip(photo.strokes) {
                check_outline(photo.name, points, *count, *want);
            }
        }
    }

    #[test]
    fn grid_strip_and_selection_are_the_pages_settings() {
        let (w, h) = (264.0, 176.0);
        assert_eq!(pick_box_grid(w, h, "DSC_6435.NEF"), pick_box(w, h, 3.0, "DSC_6435.NEF", BoxFit::Loose, 1.0));
        assert_eq!(pick_box_strip(w, h, "DSC_6435.NEF"), pick_box(w, h, 2.0, "DSC_6435.NEF", BoxFit::Tight, 1.0));
        assert_eq!(pick_box_selection(w, h, "DSC_6435.NEF"), pick_box(w, h, 8.0, "DSC_6435.NEF\u{00B7}second", BoxFit::Loose, 4.0 / 2.6));
        assert_ne!(pick_box_grid(w, h, "DSC_6435.NEF"), pick_box_grid(w, h, "DSC_6436.NEF"));
        assert_ne!(pick_box_grid(w, h, "DSC_6435.NEF").strokes, pick_box_selection(w, h, "DSC_6435.NEF").strokes);
    }

    #[test]
    fn all_three_boxes_turn_up() {
        let names: Vec<String> = (0..40).map(|n| format!("DSC_{}.NEF", 7000 + n)).collect();
        let kinds: Vec<BoxKind> = names.iter().map(|n| box_kind(n)).collect();
        // Page draws 16 four, 10 loop, 14 two of these.
        assert_eq!(kinds.iter().filter(|k| **k == BoxKind::Four).count(), 16);
        assert_eq!(kinds.iter().filter(|k| **k == BoxKind::Loop).count(), 10);
        assert_eq!(kinds.iter().filter(|k| **k == BoxKind::Two).count(), 14);
        for (name, kind) in names.iter().zip(kinds) {
            let want = match kind {
                BoxKind::Four => 4,
                BoxKind::Loop => 1,
                BoxKind::Two => 2,
            };
            assert_eq!(pick_box_grid(200.0, 140.0, name).strokes.len(), want, "{name}");
        }
    }

    /// Tilted box bounds, as `Box.path(in:)` turns it.
    fn tilted_bounds(pick: &PickBox, width: f64, height: f64) -> Rect {
        let (sine, cosine) = (
            pick.tilt.to_radians().sin(),
            pick.tilt.to_radians().cos(),
        );
        let points: Vec<Pt> = pick
            .strokes
            .iter()
            .flatten()
            .map(|point| {
                let (dx, dy) = (point.x - width / 2.0, point.y - height / 2.0);
                pt(
                    dx * cosine - dy * sine + width / 2.0,
                    dx * sine + dy * cosine + height / 2.0,
                )
            })
            .collect();
        Path::polygon(&points).bounds().unwrap()
    }

    #[test]
    fn stays_within_its_reach() {
        for index in 0..40 {
            let name = format!("DSC_{}.NEF", 7000 + index);
            for (width, height) in [(86.0, 140.0), (264.0, 176.0), (540.0, 360.0)] {
                for box_ in [
                    pick_box_grid(width, height, &name),
                    pick_box_strip(width, height, &name),
                    pick_box_selection(width, height, &name),
                ] {
                    let bounds = tilted_bounds(&box_, width, height);
                    // Round the picture, never into it.
                    assert!(
                        bounds.x <= 4.0
                            && bounds.y <= 4.0
                            && bounds.max_x() >= width - 4.0
                            && bounds.max_y() >= height - 4.0,
                        "{name} {width}×{height} {bounds:?}"
                    );
                    // Room for halo blur.
                    let margin = -REACH + 4.0;
                    assert!(
                        bounds.x >= margin
                            && bounds.y >= margin
                            && bounds.max_x() <= width - margin
                            && bounds.max_y() <= height - margin,
                        "{name} {width}×{height} {bounds:?}"
                    );
                }
            }
        }
        assert!(
            pick_box_grid(0.0, 0.0, "DSC_6435.NEF")
                .strokes
                .iter()
                .flatten()
                .all(|point| point.x.is_finite())
        );
    }
}
