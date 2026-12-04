//! Borrowed input frame: encoded RGBA8, explicit row stride.

/// Display-encoded RGBA8 frame, borrowed from caller's preview buffer.
///
/// Row-major, four bytes per pixel, top row first. `stride` is bytes between
/// starts of consecutive rows, so a padded GPU read-back is analysed without a
/// copy.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    data: &'a [u8],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Frame<'a> {
    /// View tightly packed frame (`stride == width * 4`).
    ///
    /// `None` when buffer cannot hold `height` rows of `width` pixels. Zero
    /// width or height is accepted and yields empty scopes.
    pub fn new(data: &'a [u8], width: usize, height: usize) -> Option<Self> {
        Self::with_stride(data, width, height, width.checked_mul(4)?)
    }

    /// View frame whose rows may be padded.
    ///
    /// `None` when `stride` is shorter than one pixel row, or buffer cannot hold
    /// the last row.
    pub fn with_stride(data: &'a [u8], width: usize, height: usize, stride: usize) -> Option<Self> {
        let row_bytes = width.checked_mul(4)?;
        if stride < row_bytes {
            return None;
        }
        if height > 0 {
            let needed = stride.checked_mul(height - 1)?.checked_add(row_bytes)?;
            if data.len() < needed {
                return None;
            }
        }
        Some(Self {
            data,
            width,
            height,
            stride,
        })
    }

    /// Width in pixels.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Bytes between starts of consecutive rows.
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// RGBA bytes of row `y`; exactly `width * 4`, padding excluded.
    pub(crate) fn row(&self, y: usize) -> &'a [u8] {
        let start = y * self.stride;
        &self.data[start..start + self.width * 4]
    }
}
