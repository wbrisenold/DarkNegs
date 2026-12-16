//! Four fixed-size scope rasters.
//!
//! One binning pass over the frame, then each raster painted from its own bin
//! plane, so a mode switch never re-reads pixels.

use crate::color::{chroma, colour_at_chroma, luma_code};
use crate::frame::Frame;
use crate::num::{clamped_u8, index_f32, rounded_index};

/// Raster width, pixels.
pub const SCOPE_W: usize = 256;
/// Raster height, pixels.
pub const SCOPE_H: usize = 256;
/// Bytes in one RGBA8 raster.
pub const PLANE_BYTES: usize = SCOPE_W * SCOPE_H * 4;

const PLANE_PIXELS: usize = SCOPE_W * SCOPE_H;

/// One parade panel per channel; five-column gutters between.
const PARADE_PANEL: usize = 82;
const PARADE_GREEN_START: usize = PARADE_PANEL + 5;
const PARADE_GREEN_END: usize = PARADE_GREEN_START + PARADE_PANEL;
const PARADE_BLUE_START: usize = PARADE_GREEN_END + 5;

/// Vectorscope geometry, in raster pixels.
const VECTOR_CENTRE: f32 = 128.0;
const VECTOR_RADIUS: f32 = 127.0;
const VECTOR_INNER_RING: f32 = 64.0;
const VECTOR_RING_HALF_WIDTH: f32 = 0.8;
const VECTOR_AXIS_ALPHA: f32 = 40.0;

/// Five panel modes, in hover-bar order.
#[expect(
    clippy::exhaustive_enums,
    reason = "closed panel-mode set; callers match every variant"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Luma waveform, white trace.
    Luma,
    /// RGB waveform, three channels over one another.
    Rgb,
    /// RGB parade, one 82-column panel per channel.
    Parade,
    /// Cb/Cr vectorscope with graticule.
    Vector,
    /// RGB histogram, drawn by the UI from [`crate::Histogram`].
    Histogram,
}

impl Mode {
    /// Every mode, hover-bar order.
    pub const ALL: [Mode; 5] = [
        Mode::Luma,
        Mode::Rgb,
        Mode::Parade,
        Mode::Vector,
        Mode::Histogram,
    ];

    /// Hover-bar label.
    pub fn label(self) -> &'static str {
        match self {
            Mode::Luma => "L",
            Mode::Rgb => "RGB",
            Mode::Parade => "P",
            Mode::Vector => "V",
            Mode::Histogram => "H",
        }
    }
}

/// Four rasters, each exactly [`PLANE_BYTES`] long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planes {
    /// RGB waveform.
    pub rgb: Vec<u8>,
    /// Luma waveform.
    pub luma: Vec<u8>,
    /// RGB parade.
    pub parade: Vec<u8>,
    /// Cb/Cr vectorscope.
    pub vector: Vec<u8>,
}

impl Planes {
    /// Raster a mode displays, `None` for [`Mode::Histogram`], which the UI
    /// draws from [`crate::Histogram`].
    pub fn plane(&self, mode: Mode) -> Option<&[u8]> {
        match mode {
            Mode::Luma => Some(&self.luma),
            Mode::Rgb => Some(&self.rgb),
            Mode::Parade => Some(&self.parade),
            Mode::Vector => Some(&self.vector),
            Mode::Histogram => None,
        }
    }
}

/// Bin `frame` once, paint all four rasters.
///
/// Single pass is deliberate: the panel switches modes without touching the
/// frame again; an empty frame yields four fully transparent rasters.
///
/// Density maps logarithmically per plane: `ln(1 + count)` scaled so the densest
/// cell reaches 255, an empty cell stays transparent. The parade shares one
/// scale across its three panels so the channels stay comparable.
pub fn planes(frame: &Frame<'_>) -> Planes {
    let mut out = Planes {
        rgb: vec![0; PLANE_BYTES],
        luma: vec![0; PLANE_BYTES],
        parade: vec![0; PLANE_BYTES],
        vector: vec![0; PLANE_BYTES],
    };

    let (width, height) = (frame.width(), frame.height());
    if width == 0 || height == 0 {
        return out;
    }

    let columns: Vec<usize> = (0..width).map(|x| x * SCOPE_W / width).collect();
    let panels: Vec<usize> = (0..width).map(|x| x * PARADE_PANEL / width).collect();
    let max_x = index_f32(SCOPE_W) - 1.0;
    let max_y = index_f32(SCOPE_H) - 1.0;
    let mut bins = Bins::new();

    for y in 0..height {
        for (x, px) in frame.row(y).as_chunks::<4>().0.iter().enumerate() {
            let (r, g, b) = (px[0], px[1], px[2]);
            let column = columns[x];

            let (red, green, blue) = (usize::from(r), usize::from(g), usize::from(b));
            bins.red[(SCOPE_H - 1 - red) * SCOPE_W + column] += 1;
            bins.green[(SCOPE_H - 1 - green) * SCOPE_W + column] += 1;
            bins.blue[(SCOPE_H - 1 - blue) * SCOPE_W + column] += 1;
            bins.luma[(SCOPE_H - 1 - usize::from(luma_code(r, g, b))) * SCOPE_W + column] += 1;

            let panel = panels[x];
            bins.parade[(SCOPE_H - 1 - red) * SCOPE_W + panel] += 1;
            bins.parade[(SCOPE_H - 1 - green) * SCOPE_W + PARADE_GREEN_START + panel] += 1;
            bins.parade[(SCOPE_H - 1 - blue) * SCOPE_W + PARADE_BLUE_START + panel] += 1;

            let [mut cb, mut cr] = chroma([r, g, b]);
            let radius_sq = cb * cb + cr * cr;
            if radius_sq > VECTOR_RADIUS * VECTOR_RADIUS {
                let scale = VECTOR_RADIUS / radius_sq.sqrt();
                cb *= scale;
                cr *= scale;
            }
            let vx = rounded_index(f64::from((cb + VECTOR_CENTRE).round().clamp(0.0, max_x)));
            let vy = rounded_index(f64::from((VECTOR_CENTRE - cr).round().clamp(0.0, max_y)));
            bins.vector[vy * SCOPE_W + vx] += 1;
        }
    }

    let luts = Luts {
        red: LogLut::new(&bins.red),
        green: LogLut::new(&bins.green),
        blue: LogLut::new(&bins.blue),
        luma: LogLut::new(&bins.luma),
        parade: LogLut::new(&bins.parade),
        vector: LogLut::new(&bins.vector),
    };

    for y in 0..SCOPE_H {
        for x in 0..SCOPE_W {
            let index = y * SCOPE_W + x;
            let offset = index * 4;

            let red = luts.red.alpha(bins.red[index]);
            let green = luts.green.alpha(bins.green[index]);
            let blue = luts.blue.alpha(bins.blue[index]);
            if red > 0 || green > 0 || blue > 0 {
                out.rgb[offset] = red;
                out.rgb[offset + 1] = green;
                out.rgb[offset + 2] = blue;
                out.rgb[offset + 3] = red.max(green).max(blue);
            }

            let luma = luts.luma.alpha(bins.luma[index]);
            if luma > 0 {
                out.luma[offset] = 255;
                out.luma[offset + 1] = 255;
                out.luma[offset + 2] = 255;
                out.luma[offset + 3] = luma;
            }

            let parade = luts.parade.alpha(bins.parade[index]);
            if parade > 0 {
                let channel = if x < PARADE_PANEL {
                    0
                } else if x < PARADE_GREEN_END {
                    1
                } else {
                    2
                };
                out.parade[offset + channel] = 255;
                out.parade[offset + 3] = parade;
            }

            let pixel = vector_pixel(x, y, bins.vector[index], &luts.vector);
            out.vector[offset..offset + 4].copy_from_slice(&pixel);
        }
    }

    out
}

/// One vectorscope cell: trace where samples landed, else graticule, else
/// transparent.
fn vector_pixel(x: usize, y: usize, count: u32, lut: &LogLut) -> [u8; 4] {
    let dx = index_f32(x) - VECTOR_CENTRE;
    let dy = VECTOR_CENTRE - index_f32(y);

    if count > 0 {
        let [red, green, blue] = colour_at_chroma(dx, dy);
        return [red, green, blue, lut.alpha(count)];
    }

    let axis_distance = dx.abs().min(dy.abs());
    if axis_distance <= 1.0 {
        let alpha = clamped_u8(f64::from(
            (VECTOR_AXIS_ALPHA - axis_distance * 30.0).clamp(0.0, 255.0),
        ));
        return [255, 255, 255, alpha];
    }

    let radius = (dx * dx + dy * dy).sqrt();
    if (radius - VECTOR_RADIUS).abs() < VECTOR_RING_HALF_WIDTH
        || (radius - VECTOR_INNER_RING).abs() < VECTOR_RING_HALF_WIDTH
    {
        return [255, 255, 255, 15];
    }

    // Skin tones run up and to the left of the neutral axis.
    if dx < 0.0 && dy > 0.0 && (dy + 1.53 * dx).abs() < 1.0 {
        return [255, 200, 150, 120];
    }

    [0, 0, 0, 0]
}

/// Log-density mapping: `ln(1 + count) * 255 / ln(1 + peak)`.
struct LogLut {
    peak: u32,
    scale: f64,
}

impl LogLut {
    fn new(bins: &[u32]) -> Self {
        let peak = bins.iter().copied().max().unwrap_or(0);
        let scale = if peak == 0 {
            0.0
        } else {
            255.0 / (1.0 + f64::from(peak)).ln()
        };
        Self { peak, scale }
    }

    fn alpha(&self, count: u32) -> u8 {
        if count == 0 || self.peak == 0 {
            return 0;
        }
        if count >= self.peak {
            return 255;
        }
        clamped_u8((1.0 + f64::from(count)).ln() * self.scale)
    }
}

/// Per-plane counts.
struct Bins {
    red: Vec<u32>,
    green: Vec<u32>,
    blue: Vec<u32>,
    luma: Vec<u32>,
    parade: Vec<u32>,
    vector: Vec<u32>,
}

impl Bins {
    fn new() -> Self {
        let plane = || vec![0u32; PLANE_PIXELS];
        Self {
            red: plane(),
            green: plane(),
            blue: plane(),
            luma: plane(),
            parade: plane(),
            vector: plane(),
        }
    }
}

struct Luts {
    red: LogLut,
    green: LogLut,
    blue: LogLut,
    luma: LogLut,
    parade: LogLut,
    vector: LogLut,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_is_monotone_and_saturates_at_the_peak() {
        let bins = vec![0, 1, 2, 8, 300, 5000];
        let lut = LogLut::new(&bins);
        assert_eq!(lut.alpha(0), 0);
        assert_eq!(lut.alpha(5000), 255);
        let mut previous = 0;
        for count in 0..=5000 {
            let alpha = lut.alpha(count);
            assert!(alpha >= previous, "count {count} fell back to {alpha}");
            previous = alpha;
        }
    }

    #[test]
    fn an_empty_plane_never_lightens() {
        let lut = LogLut::new(&[0, 0, 0]);
        assert_eq!(lut.alpha(0), 0);
        assert_eq!(lut.alpha(7), 0);
    }

    #[test]
    fn graticule_rings_and_axes_are_burnt_in() {
        let lut = LogLut::new(&[0]);
        // Centre column is the vertical axis.
        assert!(vector_pixel(128, 40, 0, &lut)[3] > 0);
        // 64 px out on the diagonal: inner ring.
        assert_eq!(vector_pixel(173, 83, 0, &lut)[3], 15);
        // 127 px out on the diagonal: outer ring.
        assert_eq!(vector_pixel(218, 38, 0, &lut)[3], 15);
        // On the axis, the axis wins: drawn over the ring.
        assert_eq!(vector_pixel(192, 128, 0, &lut)[3], 40);
        // Away from every graticule element.
        assert_eq!(vector_pixel(200, 60, 0, &lut), [0, 0, 0, 0]);
    }
}
