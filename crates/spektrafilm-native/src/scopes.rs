//! The Develop panel's scopes, counted from the preview this helper rendered.
//!
//! The client shows the preview through an `IOSurface` and cannot link Rust, so
//! it asks for the scopes here: the preview buffer is already on disk, the crop
//! and quarter turns describe what is displayed, and `negs-scopes` does the
//! counting. One fixed packet goes back — four rasters and four histograms —
//! so switching modes never asks again.

use anyhow::{Context, Result, ensure};
use negs_scopes::{Frame, SCOPE_H, SCOPE_W};
use spektrafilm_io::crop::Crop;
use std::path::Path;

/// Identifies the packet the app decodes.
pub(crate) const MAGIC: &[u8; 8] = b"NEGSSCP1";
/// Histogram bins per channel in the packet.
pub(crate) const BINS: usize = 256;
/// Bounded sample grid: the scopes never read a whole 60 MP frame.
pub(crate) const SAMPLE_BUDGET: usize = 1 << 20;
/// Bytes of one packet: magic, two `u32`s, four bin arrays, four rasters.
pub(crate) const PACKET_BYTES: usize = 16 + 4 * BINS * 4 + 4 * SCOPE_W * SCOPE_H * 4;

/// Builds the packet and writes it to `output`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_packet(
    preview: &[u8],
    width: usize,
    height: usize,
    crop: Option<&Crop>,
    rotate_cw: i32,
    bgra: bool,
    output: &Path,
) -> Result<()> {
    let packet = packet(preview, width, height, crop, rotate_cw, bgra)?;
    std::fs::write(output, packet)
        .with_context(|| format!("Writing scopes to {}", output.display()))
}

/// The packet for one displayed frame.
///
/// `bgra` is for a client that copied its own surface, which is BGRA; the
/// preview file the helper wrote is RGBA.
#[allow(clippy::too_many_arguments)]
pub(crate) fn packet(
    preview: &[u8],
    width: usize,
    height: usize,
    crop: Option<&Crop>,
    rotate_cw: i32,
    bgra: bool,
) -> Result<Vec<u8>> {
    ensure!(
        width > 0 && height > 0 && width <= 8192 && height <= 8192,
        "Invalid preview dimensions"
    );
    ensure!(
        preview.len() == width * height * 4,
        "The preview buffer is {} bytes, expected {}",
        preview.len(),
        width * height * 4
    );

    let display = displayed(preview, width, height, crop, rotate_cw, bgra);
    let frame = Frame::new(&display.rgba, display.width, display.height)
        .context("Sampled scope frame is not a valid RGBA8 buffer")?;
    let histogram = negs_scopes::histogram(&frame);
    let planes = negs_scopes::planes(&frame);

    let mut packet = Vec::with_capacity(PACKET_BYTES);
    packet.extend_from_slice(MAGIC);
    packet.extend_from_slice(&(BINS as u32).to_le_bytes());
    packet.extend_from_slice(&(SCOPE_W as u32).to_le_bytes());
    for channel in [
        histogram.red,
        histogram.green,
        histogram.blue,
        histogram.luma,
    ] {
        for value in channel {
            packet.extend_from_slice(&value.to_le_bytes());
        }
    }
    for plane in [planes.rgb, planes.luma, planes.parade, planes.vector] {
        packet.extend_from_slice(&plane);
    }
    debug_assert_eq!(packet.len(), PACKET_BYTES);
    Ok(packet)
}

/// A bounded RGBA8 copy of the displayed crop, already turned upright.
struct Displayed {
    rgba: Vec<u8>,
    width: usize,
    height: usize,
}

/// Samples the displayed crop onto a bounded grid.
///
/// The grid keeps the crop's aspect, the quarter turns set the shown size, and
/// the straightening angle is undone per sample exactly as the canvas draws it.
fn displayed(
    preview: &[u8],
    width: usize,
    height: usize,
    crop: Option<&Crop>,
    rotate_cw: i32,
    bgra: bool,
) -> Displayed {
    let (left, top, area_width, area_height) = crop_area(crop, width, height);
    let (columns, rows) = sample_grid(area_width, area_height);
    let turn = rotate_cw.rem_euclid(4);
    let (shown_width, shown_height) = if turn % 2 == 0 {
        (columns, rows)
    } else {
        (rows, columns)
    };
    let mut rgba = vec![0u8; shown_width * shown_height * 4];

    let angle = -crop.map_or(0.0, |crop| crop.angle).to_radians();
    let (sin, cos) = angle.sin_cos();
    let centre_x = width as f64 / 2.0;
    let centre_y = height as f64 / 2.0;
    let max_x = (width - 1) as f64;
    let max_y = (height - 1) as f64;

    for shown_y in 0..shown_height {
        for shown_x in 0..shown_width {
            let (column, row) = match turn {
                1 => (shown_y, rows - 1 - shown_x),
                2 => (columns - 1 - shown_x, rows - 1 - shown_y),
                3 => (columns - 1 - shown_y, shown_x),
                _ => (shown_x, shown_y),
            };
            let dx = left + (column as f64 + 0.5) * area_width / columns as f64 - centre_x;
            let dy = top + (row as f64 + 0.5) * area_height / rows as f64 - centre_y;
            let x = (centre_x + dx * cos - dy * sin).floor().clamp(0.0, max_x) as usize;
            let y = (centre_y + dx * sin + dy * cos).floor().clamp(0.0, max_y) as usize;
            let source = (y * width + x) * 4;
            let target = (shown_y * shown_width + shown_x) * 4;
            let pixel = &preview[source..source + 4];
            let (r, g, b) = if bgra {
                (pixel[2], pixel[1], pixel[0])
            } else {
                (pixel[0], pixel[1], pixel[2])
            };
            rgba[target..target + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }

    Displayed {
        rgba,
        width: shown_width,
        height: shown_height,
    }
}

/// The crop's rectangle in pixels, rounded as the canvas and exporter round it.
fn crop_area(crop: Option<&Crop>, width: usize, height: usize) -> (f64, f64, f64, f64) {
    let (w, h) = (width as f64, height as f64);
    let Some(crop) = crop else {
        return (0.0, 0.0, w, h);
    };
    if crop.angle != 0.0 {
        // A straightened rectangle keeps its origin and rounds its sides.
        return (
            crop.x * w,
            crop.y * h,
            (crop.width * w).round().clamp(1.0, w),
            (crop.height * h).round().clamp(1.0, h),
        );
    }
    let edge = |fraction: f64, size: f64| (fraction * size).round().clamp(0.0, size);
    let x1 = edge(crop.x + crop.width, w)
        .max(edge(crop.x, w) + 1.0)
        .min(w);
    let y1 = edge(crop.y + crop.height, h)
        .max(edge(crop.y, h) + 1.0)
        .min(h);
    let x0 = edge(crop.x, w).min(x1 - 1.0);
    let y0 = edge(crop.y, h).min(y1 - 1.0);
    (x0, y0, x1 - x0, y1 - y0)
}

/// A sample grid no larger than `SAMPLE_BUDGET`, keeping the crop's aspect.
fn sample_grid(width: f64, height: f64) -> (usize, usize) {
    let width = width.max(1.0);
    let height = height.max(1.0);
    let budget = SAMPLE_BUDGET as f64;
    let columns = (width as usize)
        .min(SAMPLE_BUDGET)
        .min(((budget * width / height).sqrt() as usize).max(1))
        .max(1);
    let rows = (height as usize)
        .min((SAMPLE_BUDGET / columns).max(1))
        .max(1);
    (columns, rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(width: usize, height: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let mut data = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&pixel(x, y));
            }
        }
        data
    }

    fn alpha(packet: &[u8], plane: usize, x: usize, y: usize) -> u8 {
        let start = 16 + 4 * BINS * 4;
        packet[start + plane * SCOPE_W * SCOPE_H * 4 + (y * SCOPE_W + x) * 4 + 3]
    }

    #[test]
    fn the_packet_has_the_documented_layout() {
        let frame = rgba(4, 4, |_, _| [255, 0, 0, 255]);
        let packet = packet(&frame, 4, 4, None, 0, false).unwrap();
        assert_eq!(packet.len(), PACKET_BYTES);
        assert_eq!(&packet[..8], MAGIC);
        assert_eq!(u32::from_le_bytes(packet[8..12].try_into().unwrap()), 256);
        assert_eq!(u32::from_le_bytes(packet[12..16].try_into().unwrap()), 256);
        // Red luma is 54, so the trace sits at row 255 - 54.
        assert_eq!(alpha(&packet, 1, 0, 255 - 54), 255);
        assert_eq!(alpha(&packet, 1, 0, 0), 0);
    }

    #[test]
    fn the_crop_selects_the_displayed_pixels() {
        // White left half, black right half: the crop keeps only white.
        let frame = rgba(8, 4, |x, _| {
            if x < 4 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let crop = Crop {
            x: 0.0,
            y: 0.0,
            width: 0.5,
            height: 1.0,
            angle: 0.0,
        };
        let packet = packet(&frame, 8, 4, Some(&crop), 0, false).unwrap();
        assert_eq!(alpha(&packet, 1, 0, 0), 255);
        assert_eq!(alpha(&packet, 1, 0, 255), 0);
    }

    #[test]
    fn quarter_turns_move_the_trace_upright() {
        // White in the top-left quarter only.
        let frame = rgba(4, 4, |x, y| {
            if x < 2 && y < 2 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let turned = packet(&frame, 4, 4, None, 1, false).unwrap();
        // One clockwise turn puts the white quarter at the top right.
        assert!(alpha(&turned, 1, 128, 0) > 0);
        assert_eq!(alpha(&turned, 1, 0, 0), 0);

        let upright = packet(&frame, 4, 4, None, 0, false).unwrap();
        assert!(alpha(&upright, 1, 0, 0) > 0);
        assert_eq!(alpha(&upright, 1, 128, 0), 0);
    }

    #[test]
    fn bgra_buffers_are_read_as_rgb() {
        let frame = rgba(4, 4, |_, _| [0, 0, 255, 255]);
        let packet = packet(&frame, 4, 4, None, 0, true).unwrap();
        assert_eq!(alpha(&packet, 1, 0, 255 - 54), 255);
    }

    #[test]
    fn a_short_buffer_is_refused() {
        assert!(packet(&[0; 15], 4, 4, None, 0, false).is_err());
    }
}
