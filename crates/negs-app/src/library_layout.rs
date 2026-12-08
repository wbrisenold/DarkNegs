//! The Library sheet's geometry (`LibraryGrid.swift`): a justified mosaic at
//! a target row height, or a uniform grid of squares, with hit testing and the
//! rows in view. Pure, so a test can measure it without a window.

use crate::sheet_rules::Rect;
use std::ops::Range;

/// Between cells, and around the sheet.
pub const GAP: f64 = 8.0;
pub const MARGIN: f64 = 16.0;

/// The Size control's range and its step, from the sheet's own.
pub const TILE: (f64, f64) = (96.0, 360.0);
pub const TILE_DEFAULT: f64 = 176.0;
pub const TILE_STEP: f64 = 40.0;

/// The mosaic's target row height from the Size control: a larger row means
/// larger photographs.
pub fn clamp_tile(size: f64) -> f64 {
    if size.is_finite() { size.clamp(TILE.0, TILE.1) } else { TILE_DEFAULT }
}

/// The sheet's cells in sheet coordinates: `x` from the left, `y` down from
/// the top of the sheet (scrolled by the view).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryLayout {
    pub frames: Vec<Rect>,
    /// The whole sheet's height, the margins included.
    pub height: f64,
    /// The uniform grid's columns; the mosaic's rows hold what fits.
    pub columns: usize,
}

impl LibraryLayout {
    /// A justified mosaic: each row's photographs share a height, and its
    /// widths fill the sheet (`LibraryGrid`'s mosaic). The last row keeps the
    /// target height and stays on the left.
    pub fn mosaic(ratios: &[f64], width: f64, target: f64) -> LibraryLayout {
        let target = clamp_tile(target);
        let inner = (width.max(MARGIN * 2.0 + GAP + target) - MARGIN * 2.0).max(target);
        let mut layout = LibraryLayout { frames: Vec::with_capacity(ratios.len()), height: 0.0, columns: 0 };
        let mut y = MARGIN;
        let mut row: Vec<(usize, f64)> = Vec::new();
        let mut ratio_sum = 0.0;
        for (index, ratio) in ratios.iter().enumerate() {
            // A shape the header couldn't read still gets a cell.
            let ratio = if ratio.is_finite() && *ratio > 0.05 { ratio.clamp(0.25, 4.0) } else { 1.5 };
            row.push((index, ratio));
            ratio_sum += ratio;
            let natural = ratio_sum * target + GAP * (row.len() - 1) as f64;
            let last = index + 1 == ratios.len();
            if natural < inner && !last {
                continue;
            }
            // A full row is justified to the sheet; a short last one isn't.
            let height = if natural >= inner { (inner - GAP * (row.len() - 1) as f64) / ratio_sum } else { target };
            let mut x = MARGIN;
            for &(cell, ratio) in &row {
                let w = ratio * height;
                layout.frames.push(Rect::new(x, y, w, height));
                x += w + GAP;
            }
            y += height + GAP;
            row.clear();
            ratio_sum = 0.0;
        }
        layout.height = if layout.frames.is_empty() { 0.0 } else { y - GAP + MARGIN };
        layout
    }

    /// A uniform grid: square cells of `size`, as many columns as fit.
    pub fn grid(count: usize, width: f64, size: f64) -> LibraryLayout {
        let size = clamp_tile(size);
        let inner = (width.max(MARGIN * 2.0 + GAP + size) - MARGIN * 2.0).max(size);
        let columns = (((inner + GAP) / (size + GAP)).floor() as usize).max(1);
        let cell = (inner - GAP * (columns - 1) as f64) / columns as f64;
        let mut layout = LibraryLayout { frames: Vec::with_capacity(count), height: 0.0, columns };
        for index in 0..count {
            let column = index % columns;
            let row = index / columns;
            layout.frames.push(Rect::new(MARGIN + column as f64 * (cell + GAP), MARGIN + row as f64 * (cell + GAP), cell, cell));
        }
        let rows = count.div_ceil(columns);
        layout.height = if rows == 0 { 0.0 } else { rows as f64 * cell + (rows - 1) as f64 * GAP + MARGIN * 2.0 };
        layout
    }

    /// The cell at a point in sheet coordinates.
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        self.frames.iter().position(|frame| frame.contains(x, y))
    }

    /// The cells whose rows meet `min_y..max_y`: what the view paints.
    pub fn range(&self, min_y: f64, max_y: f64) -> Range<usize> {
        let mut range: Option<(usize, usize)> = None;
        for (index, frame) in self.frames.iter().enumerate() {
            if frame.y + frame.h < min_y {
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
    fn a_mosaic_justifies_every_full_row_to_the_sheet() {
        let layout = LibraryLayout::mosaic(&[1.5; 8], 1000.0, 200.0);
        assert_eq!(layout.frames.len(), 8);
        assert!(layout.height > 400.0, "eight photographs at 200 take more than two rows");
        let first_row: Vec<&Rect> = layout.frames.iter().filter(|f| f.y == MARGIN).collect();
        assert!(first_row.len() >= 3, "at 1000 wide, three 3:2 cells fit a row");
        let right = first_row.last().unwrap();
        assert!((right.max_x() - (1000.0 - MARGIN)).abs() < 0.5, "the row fills the sheet");
        for frame in &layout.frames {
            assert!((frame.w / frame.h - 1.5).abs() < 0.001, "each keeps its shape");
        }
    }

    #[test]
    fn a_grid_lays_out_squares_in_columns_that_fit() {
        let layout = LibraryLayout::grid(5, 1000.0, 200.0);
        assert_eq!(layout.columns, 4);
        assert_eq!(layout.frames.len(), 5);
        assert_eq!(layout.frames[4].y, layout.frames[0].y + layout.frames[0].h + GAP);
        assert_eq!(layout.frames[4].x, MARGIN);
        assert!((layout.frames[0].w - layout.frames[0].h).abs() < 0.001);
        assert!(layout.frames[3].max_x() <= 1000.0 - MARGIN + 0.5);
    }

    #[test]
    fn a_point_finds_its_cell_and_the_view_finds_its_rows() {
        let layout = LibraryLayout::grid(9, 600.0, 180.0);
        let frame = layout.frames[4];
        assert_eq!(layout.hit(frame.mid_x(), frame.mid_y()), Some(4));
        assert_eq!(layout.hit(-10.0, -10.0), None);
        let visible = layout.range(0.0, frame.h + MARGIN);
        assert_eq!(visible.start, 0);
        assert!(visible.end <= layout.columns, "one row's cells at most");
        assert_eq!(LibraryLayout::mosaic(&[], 800.0, 180.0).height, 0.0);
    }
}
