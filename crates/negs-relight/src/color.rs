//! Light colour: sRGB decode, temperature and tint, luminance normalisation.

/// Decodes an sRGB component the way the reference decodes its hex value.
pub fn decode(value: f32) -> f32 {
    value.clamp(0.0, 1.0).powf(2.2)
}

/// Rec.709 luminance.
pub fn luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// The light's linear colour, normalised so its luminance is exactly 1.
///
/// Temperature and Tint shift the colour in sRGB before it is decoded, so a
/// warm light does not also become a brighter one.
pub fn light_colour(srgb: [f32; 3], temperature: f32, tint: f32) -> [f32; 3] {
    let t = (temperature / 100.0).clamp(-1.0, 1.0);
    let ti = (tint / 100.0).clamp(-1.0, 1.0);
    // The reference's own coefficients: 0.45 on the red/blue axis, 0.35 on
    // the green/magenta one, then luminance normalisation so brightness is
    // the light's Intensity alone.
    let shifted = [
        (srgb[0] * (1.0 + 0.45 * t + 0.15 * ti)).clamp(0.0, 1.0),
        (srgb[1] * (1.0 - 0.35 * ti)).clamp(0.0, 1.0),
        (srgb[2] * (1.0 - 0.45 * t + 0.15 * ti)).clamp(0.0, 1.0),
    ];
    let linear = shifted.map(decode);
    let level = luminance(linear);
    if level < 1e-4 {
        return [1.0, 1.0, 1.0];
    }
    linear.map(|v| v / level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_stays_white_and_normalised() {
        let colour = light_colour([1.0, 1.0, 1.0], 0.0, 0.0);
        assert!((colour[0] - 1.0).abs() < 1e-5);
        assert!((luminance(colour) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn temperature_warms_without_brightening() {
        let warm = light_colour([1.0, 1.0, 1.0], 60.0, 0.0);
        assert!(warm[0] > warm[2]);
        assert!((luminance(warm) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn tint_shifts_green_and_magenta() {
        let magenta = light_colour([1.0, 1.0, 1.0], 0.0, 80.0);
        let green = light_colour([1.0, 1.0, 1.0], 0.0, -80.0);
        assert!(magenta[1] < green[1]);
        assert!((luminance(magenta) - 1.0).abs() < 1e-5);
        assert!((luminance(green) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_black_light_falls_back_to_white() {
        assert_eq!(light_colour([0.0, 0.0, 0.0], 0.0, 0.0), [1.0, 1.0, 1.0]);
    }
}
