//! The Library page's contact sheet (`LibraryBrowser.swift`): a justified
//! mosaic whose rows chase a 205 pt height, or a square grid sized by the
//! toolbar's Size, each tile under a 31 pt caption. Pure, so a test can
//! measure it without a window.
//!
//! Frames are the pictures' boxes; the caption hangs under each, and a row
//! advances by its picture plus the caption plus the gap.

use crate::sheet_rules::Rect;
use std::ops::Range;

/// The page's padding: 14 at the top and sides, 20 under the last caption
/// (`LibraryBrowser`'s own `.padding`).
pub const SIDE: f64 = 14.0;
pub const TOP: f64 = 14.0;
pub const BOTTOM: f64 = 20.0;

/// Between pictures across a row, and between two grid columns.
pub const GAP: f64 = 10.0;
/// Between two grid rows; the mosaic answers to `MOSAIC_GAP` between them.
pub const GRID_ROW_GAP: f64 = 12.0;

/// The caption under every tile: the name and its marks, then the technical
/// line.
pub const CAPTION: f64 = 31.0;

/// The mosaic's row height to chase, and the ceilings a full and a short row
/// stop at, so a panorama cannot take the page.
pub const MOSAIC_TARGET: f64 = 205.0;
pub const MOSAIC_MAX: f64 = 286.0;
pub const MOSAIC_LAST_MAX: f64 = 232.0;

/// Shapes closer to a panorama than 2.6:1 or to a strip than 0.62:1 keep the
/// tile they are given.
const ASPECT: (f64, f64) = (0.62, 2.6);

/// The Size control's range, its step and its default: the square grid's
/// cells, as the toolbar's slider sizes them.
pub const TILE: (f64, f64) = (110.0, 260.0);
pub const TILE_DEFAULT: f64 = 176.0;
pub const TILE_STEP: f64 = 30.0;

pub fn clamp_tile(size: f64) -> f64 {
    if size.is_finite() { size.clamp(TILE.0, TILE.1) } else { TILE_DEFAULT }
}

/// A photograph's width ÷ height as its tile keeps it: a shape the header
/// couldn't read is a 3:2 one.
fn aspect(ratio: f64) -> f64 {
    let ratio = if ratio.is_finite() { ratio } else { 1.5 };
    ratio.clamp(ASPECT.0, ASPECT.1)
}

/// The sheet's tiles in page coordinates: `x` from the left, `y` down from
/// the page's top (scrolled by the view). `columns` is how many pictures a
/// row holds, the step the arrow keys move by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryLayout {
    pub frames: Vec<Rect>,
    /// The whole page's height, its padding included.
    pub height: f64,
    pub columns: usize,
}

impl LibraryLayout {
    /// The mosaic: photographs packed into rows at their own shapes, a full
    /// row brought to `MOSAIC_TARGET` and taken on the next picture when that
    /// lands nearer the target than stopping short does. The last row keeps
    /// its natural height and stays on the left.
    pub fn mosaic(ratios: &[f64], width: f64) -> LibraryLayout {
        let inner = (width - SIDE * 2.0).max(1.0);
        let mut layout = LibraryLayout { frames: Vec::with_capacity(ratios.len()), height: 0.0, columns: 0 };
        let mut y = TOP;
        let mut start = 0usize;
        while start < ratios.len() {
            let mut end = start;
            let mut sum = 0.0;
            let mut full = false;
            while end < ratios.len() {
                let next = sum + aspect(ratios[end]);
                let gaps = GAP * (end - start) as f64;
                if next * MOSAIC_TARGET + gaps < inner {
                    sum = next;
                    end += 1;
                    continue;
                }
                full = true;
                // Take this one too when that leaves the row nearer the
                // target height than stopping short of it does.
                let with = ((inner - gaps) / next / MOSAIC_TARGET).ln().abs();
                let without = ((inner - gaps + GAP) / sum.max(0.2) / MOSAIC_TARGET).ln().abs();
                if end == start || with <= without {
                    sum = next;
                    end += 1;
                }
                break;
            }
            let count = end - start;
            let natural = (inner - GAP * count.saturating_sub(1) as f64) / sum.max(0.2);
            let ceiling = if full { MOSAIC_MAX } else { MOSAIC_LAST_MAX };
            let height = natural.min(ceiling).round().max(1.0);
            let mut x = SIDE;
            for &ratio in &ratios[start..end] {
                let w = (aspect(ratio) * height).max(1.0);
                layout.frames.push(Rect::new(x, y, w, height));
                x += w + GAP;
            }
            if layout.columns == 0 {
                layout.columns = count;
            }
            y += height + CAPTION + GAP;
            start = end;
        }
        layout.height = if layout.frames.is_empty() { 0.0 } else { y - GAP + BOTTOM };
        layout
    }

    /// The square grid: cells of `size` across, as many columns as fit (two
    /// at least), each with its caption under it.
    pub fn grid(count: usize, width: f64, size: f64) -> LibraryLayout {
        let size = clamp_tile(size);
        let inner = (width - SIDE * 2.0).max(1.0);
        let columns = (((inner + GAP) / (size + GAP)).floor() as usize).max(2);
        let cell = ((inner - GAP * columns.saturating_sub(1) as f64) / columns as f64).max(1.0);
        let mut layout = LibraryLayout { frames: Vec::with_capacity(count), height: 0.0, columns };
        for index in 0..count {
            let column = index % columns;
            let row = index / columns;
            layout.frames.push(Rect::new(
                SIDE + column as f64 * (cell + GAP),
                TOP + row as f64 * (cell + CAPTION + GRID_ROW_GAP),
                cell,
                cell,
            ));
        }
        let rows = count.div_ceil(columns);
        layout.height = if rows == 0 { 0.0 } else { rows as f64 * (cell + CAPTION) + (rows - 1) as f64 * GRID_ROW_GAP + TOP + BOTTOM };
        layout
    }

    /// The tile at a point in page coordinates: its picture or the caption
    /// hanging under it.
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        self.frames.iter().position(|frame| {
            x >= frame.x && x <= frame.max_x() && y >= frame.y && y <= frame.y + frame.h + CAPTION
        })
    }

    /// The tiles whose rows meet `min_y..max_y`: what the view paints.
    pub fn range(&self, min_y: f64, max_y: f64) -> Range<usize> {
        let mut range: Option<(usize, usize)> = None;
        for (index, frame) in self.frames.iter().enumerate() {
            if frame.y + frame.h + CAPTION < min_y {
                continue;
            }
            if frame.y > max_y {
                break;
            }
            range = match range {
                Some((first, _)) => Some((first, index)),
                None => Some((index, index)),
            };
        }
        match range {
            Some((first, last)) => first..last + 1,
            None => 0..0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mosaic_fills_the_page_and_hangs_a_caption_under_every_tile() {
        let layout = LibraryLayout::mosaic(&[1.5; 8], 1000.0);
        assert_eq!(layout.frames.len(), 8);
        let first = layout.frames[0];
        assert_eq!(first.x, SIDE);
        assert_eq!(first.y, TOP);
        assert!(first.h <= MOSAIC_MAX + 0.5, "a full row stops at the ceiling");
        for frame in &layout.frames {
            assert!((frame.w / frame.h - 1.5).abs() < 0.02, "each keeps its shape");
        }
        let last = layout.frames[7];
        assert!(
            (layout.height - (last.y + last.h + CAPTION + BOTTOM)).abs() < 0.5,
            "the page ends under the last caption"
        );
        assert!(layout.columns >= 1);
    }

    #[test]
    fn a_short_last_row_keeps_the_target_height_and_stays_left() {
        let layout = LibraryLayout::mosaic(&[1.5, 1.5, 1.5], 1000.0);
        assert_eq!(layout.frames.len(), 3);
        assert_eq!(layout.frames[0].y, layout.frames[2].y, "three fit one row");
        let last = layout.frames[2];
        assert!(last.h <= MOSAIC_LAST_MAX + 0.5);
        assert_eq!(LibraryLayout::mosaic(&[], 800.0).height, 0.0);
    }

    #[test]
    fn a_grid_lays_out_squares_in_columns_that_fit() {
        let layout = LibraryLayout::grid(5, 1000.0, 200.0);
        assert_eq!(layout.columns, 4);
        assert_eq!(layout.frames.len(), 5);
        let first = layout.frames[0];
        assert_eq!((first.x, first.y), (SIDE, TOP));
        assert!((first.w - first.h).abs() < 0.001);
        assert_eq!(layout.frames[4].x, SIDE);
        assert!(
            (layout.frames[4].y - (first.y + first.h + CAPTION + GRID_ROW_GAP)).abs() < 0.001,
            "a row advances by the tile and its caption"
        );
        assert!(layout.frames[3].max_x() <= 1000.0 - SIDE + 0.5);
    }

    #[test]
    fn a_point_finds_its_tile_and_the_view_finds_its_rows() {
        let layout = LibraryLayout::grid(9, 600.0, 180.0);
        let frame = layout.frames[4];
        assert_eq!(layout.hit(frame.mid_x(), frame.mid_y()), Some(4));
        assert_eq!(layout.hit(frame.mid_x(), frame.y + frame.h + 5.0), Some(4), "the caption is the tile");
        assert_eq!(layout.hit(-10.0, -10.0), None);
        let visible = layout.range(0.0, frame.h + CAPTION + 1.0);
        assert_eq!(visible.start, 0);
        assert!(visible.end <= layout.columns, "one row's tiles at most");
    }
}
