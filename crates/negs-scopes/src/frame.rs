//! The borrowed input frame: encoded RGBA8 with an explicit row stride.

/// A display-encoded RGBA8 frame, borrowed from the caller's preview buffer.
///
/// The buffer is row-major, four bytes per pixel, top row first. `stride` is
/// the distance in bytes between the start of consecutive rows, which lets a
/// padded GPU read-back be analysed without a copy.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    data: &'a [u8],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Frame<'a> {
    /// Views a tightly packed frame (`stride == width * 4`).
    ///
    /// Returns `None` when the buffer cannot hold `height` rows of `width`
    /// pixels. A zero-width or zero-height frame is accepted and yields empty
    /// scopes.
    pub fn new(data: &'a [u8], width: usize, height: usize) -> Option<Self> {
        Self::with_stride(data, width, height, width.checked_mul(4)?)
    }

    /// Views a frame whose rows may be padded.
    ///
    /// Returns `None` when `stride` is shorter than one row of pixels or the
    /// buffer cannot hold the last row.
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

    /// Frame width in pixels.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Frame height in pixels.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Bytes between the start of consecutive rows.
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// The RGBA bytes of row `y`; exactly `width * 4` bytes, padding excluded.
    pub(crate) fn row(&self, y: usize) -> &'a [u8] {
        let start = y * self.stride;
        &self.data[start..start + self.width * 4]
    }
}
