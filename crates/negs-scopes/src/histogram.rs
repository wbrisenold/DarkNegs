//! The per-channel histogram the panel draws as filled areas.

use crate::color::luma_code;
use crate::frame::Frame;

/// Bins per channel.
pub const BINS: usize = 256;

/// Gaussian radius used to smooth each channel: `ceil(3 * sigma)`, sigma 2.
const SMOOTHING_RADIUS: usize = 6;

/// Per-channel bin counts, smoothed and normalised into `0.0..=1.0`.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    /// Red channel.
    pub red: [f32; BINS],
    /// Green channel.
    pub green: [f32; BINS],
    /// Blue channel.
    pub blue: [f32; BINS],
    /// Luma, using the documented integer weights.
    pub luma: [f32; BINS],
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            red: [0.0; BINS],
            green: [0.0; BINS],
            blue: [0.0; BINS],
            luma: [0.0; BINS],
        }
    }
}

/// Bins `frame` into 256 steps per channel, then smooths and normalises each
/// channel independently.
///
/// Every other pixel is sampled, with the phase staggered per row so a
/// half-resolution scan does not band along one column parity. Each channel is
/// smoothed with a sigma-2 Gaussian and divided by its 99th-percentile bin, so
/// one tall spike cannot flatten the rest of the distribution.
pub fn histogram(frame: &Frame) -> Histogram {
    let width = frame.width();
    let mut counts = [[0u64; BINS]; 4];

    for y in 0..frame.height() {
        let row = frame.row(y);
        let first = (y * width) & 1;
        for x in (first..width).step_by(2) {
            let px = &row[x * 4..x * 4 + 4];
            counts[0][px[0] as usize] += 1;
            counts[1][px[1] as usize] += 1;
            counts[2][px[2] as usize] += 1;
            counts[3][luma_code(px[0], px[1], px[2]) as usize] += 1;
        }
    }

    let mut out = Histogram::default();
    let channels = [&mut out.red, &mut out.green, &mut out.blue, &mut out.luma];
    for (counts, channel) in counts.iter().zip(channels) {
        let mut values = counts.map(|count| count as f64);
        smooth(&mut values);
        normalise(&mut values);
        for (slot, value) in channel.iter_mut().zip(values) {
            *slot = value as f32;
        }
    }
    out
}

/// Gaussian kernel of radius 6 for sigma 2, normalised to unit mass.
fn kernel() -> [f64; 2 * SMOOTHING_RADIUS + 1] {
    let sigma_sq = 2.0 * 2.0 * 2.0;
    let mut kernel = [0.0; 2 * SMOOTHING_RADIUS + 1];
    let mut sum = 0.0;
    for (index, weight) in kernel.iter_mut().enumerate() {
        let offset = index as f64 - SMOOTHING_RADIUS as f64;
        *weight = (-offset * offset / sigma_sq).exp();
        sum += *weight;
    }
    for weight in &mut kernel {
        *weight /= sum;
    }
    kernel
}

/// Convolves `values` with the sigma-2 kernel, clamping at the ends.
fn smooth(values: &mut [f64; BINS]) {
    let kernel = kernel();
    let source = *values;
    for (index, value) in values.iter_mut().enumerate() {
        let mut sum = 0.0;
        for (tap, weight) in kernel.iter().enumerate() {
            let sample = index as isize + tap as isize - SMOOTHING_RADIUS as isize;
            let sample = sample.clamp(0, BINS as isize - 1) as usize;
            sum += source[sample] * weight;
        }
        *value = sum;
    }
}

/// Divides by the 99th-percentile bin and clamps to 1, or zeroes an empty
/// channel instead of dividing by zero.
fn normalise(values: &mut [f64; BINS]) {
    let mut sorted = *values;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let index = (((BINS - 1) as f64) * 0.99).round() as usize;
    let peak = sorted[index.min(BINS - 1)];
    if peak > 1e-6 {
        let scale = 1.0 / peak;
        for value in values {
            *value = (*value * scale).min(1.0);
        }
    } else {
        values.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_has_unit_mass_and_is_symmetric() {
        let kernel = kernel();
        assert!((kernel.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        for (left, right) in kernel.iter().zip(kernel.iter().rev()) {
            assert!((left - right).abs() < 1e-15);
        }
    }

    #[test]
    fn smoothing_preserves_the_mass_of_a_central_bin() {
        let mut values = [0.0; BINS];
        values[128] = 10.0;
        let before: f64 = values.iter().sum();
        smooth(&mut values);
        let after: f64 = values.iter().sum();
        assert!((after - before).abs() < 1e-9, "{before} -> {after}");
        assert!(values[127] > 0.0 && values[129] > 0.0);
    }

    #[test]
    fn normalisation_clamps_a_spike_and_keeps_the_shoulders() {
        let mut values = [0.0; BINS];
        for value in values.iter_mut().take(64) {
            *value = 500.0;
        }
        values[255] = 1_000_000.0;
        normalise(&mut values);
        assert!((values[255] - 1.0).abs() < f64::EPSILON);
        assert!(values[10] > 0.9);
    }

    #[test]
    fn an_empty_channel_stays_zero() {
        let mut values = [0.0; BINS];
        normalise(&mut values);
        assert!(values.iter().all(|value| *value == 0.0));
    }
}
