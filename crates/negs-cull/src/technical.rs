//! Facet's `TechnicalAnalyzer`, ported from `analyzers/technical.py` and
//! `analyzers/image_cache.py`.
//!
//! The input is an RGB8 preview, the same pixel buffer the app already decodes
//! for analysis. Everything below is deterministic: the same bytes give the
//! same numbers on every platform.
//!
//! Facet runs OpenCV on BGR frames. The port reproduces OpenCV's 8-bit
//! `BGR2GRAY` fixed-point conversion, its `BORDER_REFLECT_101` border, its
//! 3×3 Laplacian, its 256-bin histogram arithmetic (including numpy's linear
//! percentile), its `filter2D` noise kernel, and its HSV quantisation, because
//! the frozen parity fixture was produced by Facet's own code.

/// An RGB8 image: row-major, three bytes per pixel.
#[derive(Debug, Clone, Copy)]
pub struct Rgb8Image<'a> {
    pub width: usize,
    pub height: usize,
    pub data: &'a [u8],
}

impl<'a> Rgb8Image<'a> {
    /// Wraps a buffer, rejecting one whose length is not `width * height * 3`.
    pub fn new(width: usize, height: usize, data: &'a [u8]) -> Option<Self> {
        (width > 0 && height > 0 && data.len() == width * height * 3)
            .then_some(Self { width, height, data })
    }

    /// `(r, g, b)` at `index` in row-major pixel order.
    #[inline]
    pub fn pixel(&self, index: usize) -> (u8, u8, u8) {
        let offset = index * 3;
        (
            self.data[offset],
            self.data[offset + 1],
            self.data[offset + 2],
        )
    }

    /// OpenCV's 8-bit `BGR2GRAY` fixed-point conversion, in RGB order.
    pub fn gray(&self) -> Vec<u8> {
        (0..self.width * self.height)
            .map(|index| {
                let pixel = &self.data[index * 3..index * 3 + 3];
                let r = pixel[0] as u32;
                let g = pixel[1] as u32;
                let b = pixel[2] as u32;
                // R2Y, G2Y, B2Y and yuv_shift from OpenCV's color.simd_helpers.hpp.
                ((r * 4899 + g * 9617 + b * 1868 + 8192) >> 14) as u8
            })
            .collect()
    }
}

/// `BORDER_REFLECT_101`, as OpenCV reflects it: `gfedcb|abcdefgh|gfedcba`.
#[inline]
fn reflect101(index: isize, length: isize) -> usize {
    if length == 1 {
        return 0;
    }
    let period = 2 * (length - 1);
    let mut value = index % period;
    if value < 0 {
        value += period;
    }
    if value >= length {
        value = period - value;
    }
    value as usize
}

/// Population variance of the 3×3 Laplacian, as
/// `meanStdDev(cv2.Laplacian(gray, CV_16S))` squared.
pub fn laplacian_variance(width: usize, height: usize, gray: &[u8]) -> f64 {
    let (w, h) = (width as isize, height as isize);
    let mut sum = 0.0;
    let mut sum_squared = 0.0;
    let count = (width * height) as f64;
    for y in 0..h {
        for x in 0..w {
            let center = gray[(y * w + x) as usize] as f64;
            let left = gray[(y * w + reflect101(x - 1, w) as isize) as usize] as f64;
            let right = gray[(y * w + reflect101(x + 1, w) as isize) as usize] as f64;
            let up = gray[reflect101(y - 1, h) * w as usize + x as usize] as f64;
            let down = gray[reflect101(y + 1, h) * w as usize + x as usize] as f64;
            let laplacian = 4.0 * center - left - right - up - down;
            sum += laplacian;
            sum_squared += laplacian * laplacian;
        }
    }
    let mean = sum / count;
    (sum_squared / count - mean * mean).max(0.0)
}

/// A 256-bin histogram of the grey image.
pub fn histogram(width: usize, height: usize, gray: &[u8]) -> [u64; 256] {
    debug_assert_eq!(gray.len(), width * height);
    let mut bins = [0u64; 256];
    for &value in gray {
        bins[value as usize] += 1;
    }
    bins
}

/// numpy's linear percentile over a histogram, matching
/// `np.percentile(gray, q)` value for value.
pub fn histogram_percentile(bins: &[u64; 256], q: f64) -> f64 {
    let count: u64 = bins.iter().sum();
    if count == 0 {
        return 0.0;
    }
    let mut cumulative = [0u64; 256];
    let mut running = 0u64;
    for (index, &value) in bins.iter().enumerate() {
        running += value;
        cumulative[index] = running;
    }
    let n = count as f64;
    let quantile = q / 100.0;
    let virtual_index = (n - 1.0) * quantile;
    let previous = virtual_index.floor();
    let gamma = virtual_index - previous;
    let following = (previous as u64 + 1).min(count - 1);
    // searchsorted(cum, value, 'right'): first bin whose cumulative count exceeds value.
    let search = |value: u64| {
        cumulative
            .iter()
            .position(|&total| total > value)
            .unwrap_or(255) as f64
    };
    let low = search(previous as u64);
    let high = search(following);
    let diff = high - low;
    if gamma >= 0.5 {
        high - diff * (1.0 - gamma)
    } else {
        low + diff * gamma
    }
}

/// Population standard deviation from a histogram, matching `np.std`.
pub fn histogram_std(bins: &[u64; 256]) -> f64 {
    let count: u64 = bins.iter().sum();
    if count == 0 {
        return 0.0;
    }
    let n = count as f64;
    let mut mean = 0.0;
    for (value, &bin) in bins.iter().enumerate() {
        mean += value as f64 * bin as f64;
    }
    mean /= n;
    let mut variance = 0.0;
    for (value, &bin) in bins.iter().enumerate() {
        let delta = value as f64 - mean;
        variance += bin as f64 * delta * delta;
    }
    (variance / n).sqrt()
}

/// Facet's `get_sharpness_data`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sharpness {
    pub raw_variance: f64,
    pub normalized: f64,
}

/// Laplacian-variance sharpness, normalised as `min(10, variance / 50)`.
pub fn sharpness_data(image: &Rgb8Image<'_>) -> Sharpness {
    let gray = image.gray();
    sharpness_of(image.width, image.height, &gray)
}

/// `sharpness_data` over a grey plane already converted.
fn sharpness_of(width: usize, height: usize, gray: &[u8]) -> Sharpness {
    let variance = laplacian_variance(width, height, gray);
    Sharpness {
        raw_variance: variance,
        normalized: (variance / 50.0).min(10.0),
    }
}

/// `get_iso_adjusted_sharpness`: compensate the variance expectation at high ISO.
pub fn iso_adjusted_sharpness(raw_variance: f64, iso: Option<f64>) -> f64 {
    match iso {
        Some(iso) if iso > 100.0 => raw_variance * (1.0 + 0.15 * (iso / 100.0).log2()),
        _ => raw_variance,
    }
}

/// Facet's histogram metrics, `get_histogram_data`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistogramMetrics {
    pub spread: f64,
    pub mean_luminance: f64,
    pub bimodality: f64,
    pub exposure_score: f64,
    pub shadow_clipped: u8,
    pub highlight_clipped: u8,
    pub channel_clip_shadow_pct: f64,
    pub channel_clip_highlight_pct: f64,
}

/// Biased Fisher kurtosis, as `scipy.stats.kurtosis(..., fisher=True)`.
fn kurtosis(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / n;
    let mut m2 = 0.0;
    let mut m4 = 0.0;
    for &value in values {
        let delta = value - mean;
        m2 += delta * delta;
        m4 += delta * delta * delta * delta;
    }
    m2 /= n;
    m4 /= n;
    if m2 <= 0.0 {
        0.0
    } else {
        m4 / (m2 * m2) - 3.0
    }
}

/// Exposure, spread, clipping and bimodality, exactly as `get_histogram_data`.
pub fn histogram_metrics(image: &Rgb8Image<'_>) -> HistogramMetrics {
    let gray = image.gray();
    let bins = histogram(image.width, image.height, &gray);
    histogram_of(image, &bins)
}

/// `histogram_metrics` from an existing grey histogram; the channel clip pass
/// still reads `image`.
fn histogram_of(image: &Rgb8Image<'_>, bins: &[u64; 256]) -> HistogramMetrics {
    let total: u64 = bins.iter().sum();
    let n = total.max(1) as f64;
    let probabilities: [f64; 256] = std::array::from_fn(|index| bins[index] as f64 / n);

    let mut mean = 0.0;
    for (value, &probability) in probabilities.iter().enumerate() {
        mean += value as f64 * probability;
    }
    let mut variance = 0.0;
    for (value, &probability) in probabilities.iter().enumerate() {
        let delta = value as f64 - mean;
        variance += probability * delta * delta;
    }
    let spread = variance.sqrt();
    let mean_luminance = mean / 255.0;

    let shadow_mass: f64 = probabilities[..30].iter().sum();
    let highlight_mass: f64 = probabilities[225..].iter().sum();
    let shadow_clipped = u8::from(shadow_mass > 0.15);
    let highlight_clipped = u8::from(highlight_mass > 0.10);

    let scaled: Vec<f64> = probabilities.iter().map(|value| value * 256.0).collect();
    let bimodality = -kurtosis(&scaled);

    let luminance_penalty = (mean_luminance - 0.5).abs() * 8.0;
    let spread_bonus = (spread / 20.0).min(4.0);
    let bimodality_penalty = (bimodality - 1.0).max(0.0) * 0.6;
    let clipping_penalty = shadow_mass * 4.0 + highlight_mass * 5.0;
    let exposure_score = (7.0 - luminance_penalty + spread_bonus - bimodality_penalty
        - clipping_penalty)
        .clamp(0.0, 10.0);

    let channels: [u64; 256] = {
        let mut red = [0u64; 256];
        let mut green = [0u64; 256];
        let mut blue = [0u64; 256];
        for index in 0..image.width * image.height {
            let (r, g, b) = image.pixel(index);
            red[r as usize] += 1;
            green[g as usize] += 1;
            blue[b as usize] += 1;
        }
        std::array::from_fn(|bin| red[bin].max(green[bin]).max(blue[bin]))
    };
    let percent = |bin: usize| {
        round_to(channels[bin] as f64 / n * 100.0, 4)
    };

    HistogramMetrics {
        spread: round_to(spread, 4),
        mean_luminance: round_to(mean_luminance, 4),
        bimodality: round_to(bimodality, 4),
        exposure_score: round_to(exposure_score, 2),
        shadow_clipped,
        highlight_clipped,
        channel_clip_shadow_pct: percent(0),
        channel_clip_highlight_pct: percent(255),
    }
}

/// Facet's `get_contrast_score`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contrast {
    pub contrast_score: f64,
    pub percentile_contrast: f64,
    pub rms_contrast: f64,
}

/// Percentile range plus RMS contrast, `min(10, p_range * 5 + rms * 20)`.
pub fn contrast_score(image: &Rgb8Image<'_>) -> Contrast {
    let gray = image.gray();
    let bins = histogram(image.width, image.height, &gray);
    contrast_of(&bins)
}

/// `contrast_score` from an existing grey histogram.
fn contrast_of(bins: &[u64; 256]) -> Contrast {
    let p5 = histogram_percentile(bins, 5.0);
    let p95 = histogram_percentile(bins, 95.0);
    let percentile_contrast = (p95 - p5) / 255.0;
    let rms = histogram_std(bins) / 255.0;
    Contrast {
        contrast_score: round_to((percentile_contrast * 5.0 + rms * 20.0).min(10.0), 2),
        percentile_contrast: round_to(percentile_contrast, 4),
        rms_contrast: round_to(rms, 4),
    }
}

/// Immerkaer noise estimate, `get_noise_estimate`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Noise {
    pub noise_sigma: f64,
}

/// The 3×3 Immerkaer kernel's L1 response, scaled to a sigma.
pub fn noise_estimate(image: &Rgb8Image<'_>) -> Noise {
    let gray = image.gray();
    noise_of(image.width, image.height, &gray)
}

/// `noise_estimate` over a grey plane already converted.
fn noise_of(width: usize, height: usize, gray: &[u8]) -> Noise {
    let (w, h) = (width as isize, height as isize);
    // filter2D flips the kernel; the Immerkaer kernel is symmetric, so the
    // response is the same either way.
    let mut total = 0.0;
    for y in 0..h {
        for x in 0..w {
            let at = |dx: isize, dy: isize| {
                gray[reflect101(y + dy, h) * width + reflect101(x + dx, w)] as f64
            };
            let response = at(-1, -1) - 2.0 * at(0, -1) + at(1, -1)
                - 2.0 * at(-1, 0)
                + 4.0 * at(0, 0)
                - 2.0 * at(1, 0)
                + at(-1, 1)
                - 2.0 * at(0, 1)
                + at(1, 1);
            total += response.abs();
        }
    }
    // numpy divides by zero to `inf` for a 2-pixel side rather than raising;
    // the same formula keeps that value.
    let sigma = total * (0.5 * std::f64::consts::PI).sqrt()
        / (6.0 * (w - 2) as f64 * (h - 2) as f64);
    Noise {
        noise_sigma: round_to(sigma, 2),
    }
}

/// Dynamic range in stops from the 2nd and 98th percentiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicRange {
    pub dynamic_range_stops: f64,
}

/// Every Facet technical metric for one frame, from one grey plane and one
/// grey histogram. Same numbers as the individual calls; less work.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Technical {
    pub sharpness: Sharpness,
    pub histogram: HistogramMetrics,
    pub contrast: Contrast,
    pub noise: Noise,
}

/// Measures `sharpness`, `histogram_metrics`, `contrast_score` and
/// `noise_estimate` together. The channel clip pass still reads `image`.
pub fn technical(image: &Rgb8Image<'_>) -> Technical {
    let gray = image.gray();
    let bins = histogram(image.width, image.height, &gray);
    Technical {
        sharpness: sharpness_of(image.width, image.height, &gray),
        histogram: histogram_of(image, &bins),
        contrast: contrast_of(&bins),
        noise: noise_of(image.width, image.height, &gray),
    }
}

/// `get_dynamic_range`: `log2(p98 / p2)`, with p2 floored at 1.
pub fn dynamic_range(image: &Rgb8Image<'_>) -> DynamicRange {
    let gray = image.gray();
    let bins = histogram(image.width, image.height, &gray);
    let mut p2 = histogram_percentile(&bins, 2.0);
    let p98 = histogram_percentile(&bins, 98.0);
    if p2 < 1.0 {
        p2 = 1.0;
    }
    DynamicRange {
        dynamic_range_stops: round_to((p98.max(1.0) / p2).log2(), 2),
    }
}

/// Monochrome detection and mean saturation, `detect_monochrome`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monochrome {
    pub is_monochrome: u8,
    pub mean_saturation: f64,
}

/// Mean HSV saturation below 0.1 counts as monochrome.
pub fn detect_monochrome(image: &Rgb8Image<'_>) -> Monochrome {
    let total = image.width * image.height;
    let mut sum = 0.0;
    for index in 0..total {
        let (r, g, b) = image.pixel(index);
        sum += saturation(r, g, b);
    }
    let mean_saturation = sum / total.max(1) as f64 / 255.0;
    Monochrome {
        is_monochrome: u8::from(mean_saturation < 0.1),
        mean_saturation: round_to(mean_saturation, 4),
    }
}

/// Facet's `get_color_harmony_data`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorHarmony {
    pub raw_entropy: f64,
    pub normalized: f64,
}

/// Shannon entropy of the 180×256 hue/saturation histogram, scaled to 0–10.
pub fn color_harmony(image: &Rgb8Image<'_>) -> ColorHarmony {
    let mut bins = vec![0u64; 180 * 256];
    for index in 0..image.width * image.height {
        let (r, g, b) = image.pixel(index);
        let (hue, saturation) = hue_saturation(r, g, b);
        bins[hue as usize * 256 + saturation as usize] += 1;
    }
    let total: u64 = bins.iter().sum();
    let mut entropy = 0.0;
    if total > 0 {
        let n = total as f64;
        for &count in &bins {
            if count > 0 {
                let p = count as f64 / n;
                entropy -= p * p.log2();
            }
        }
    }
    ColorHarmony {
        raw_entropy: round_to(entropy, 6),
        normalized: (entropy * 10.0 / 15.5).min(10.0),
    }
}

/// OpenCV's 8-bit HSV quantisation: hue in 0–179, saturation in 0–255.
fn hue_saturation(r: u8, g: u8, b: u8) -> (u8, u8) {
    let (r, g, b) = (r as f64, g as f64, b as f64);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let saturation = if max > 0.0 {
        (delta / max * 255.0).round() as u8
    } else {
        0
    };
    if delta == 0.0 {
        return (0, saturation);
    }
    let hue = if max == r {
        60.0 * (g - b) / delta
    } else if max == g {
        120.0 + 60.0 * (b - r) / delta
    } else {
        240.0 + 60.0 * (r - g) / delta
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    (((hue / 2.0).round() as u8).min(179), saturation)
}

/// OpenCV's quantised 8-bit saturation, matching `cvtColor(..., COLOR_BGR2HSV)`.
fn saturation(r: u8, g: u8, b: u8) -> f64 {
    let max = r.max(g).max(b) as f64;
    let min = r.min(g).min(b) as f64;
    if max > 0.0 {
        ((max - min) / max * 255.0).round()
    } else {
        0.0
    }
}

/// Facet rounds stored metrics to a fixed number of decimals; mirror that so
/// parity comparisons and persisted values agree.
fn round_to(value: f64, decimals: u32) -> f64 {
    let factor = 10f64.powi(decimals as i32);
    (value * factor).round() / factor
}
