//! The develop panel's diagnostic overlays, painted over the photograph: a
//! port of `ImageScopes` in `macos/Sources/NegsApp/Histogram.swift`. The
//! scopes count the pixels; these paint what a tone or a hue does.

/// A diagnostic overlay on the photograph: the Mac's `DiagnosticOverlayMode`,
/// one at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Overlay {
    /// The photograph as developed.
    #[default]
    Off,
    /// Clipped highlights red, crushed shadows blue.
    Clipping,
    /// Exposure bands, dark blue to dark red.
    FalseColour,
    /// Saturation bands, near-neutral to over-saturated.
    Saturation,
    /// Skin-hue guide: yellow on the line, magenta and green off it.
    SkinTone,
    /// Low-chroma highlights that can still be white balanced.
    Neutral,
}

impl Overlay {
    /// The five overlays the panel offers, in its order.
    pub const ALL: [Overlay; 5] = [Overlay::Clipping, Overlay::FalseColour, Overlay::Saturation, Overlay::SkinTone, Overlay::Neutral];

    /// The short label the tool row shows.
    pub fn label(self) -> &'static str {
        match self {
            Overlay::Off => "Off",
            Overlay::Clipping => "Clip",
            Overlay::FalseColour => "False",
            Overlay::Saturation => "Sat",
            Overlay::SkinTone => "Skin",
            Overlay::Neutral => "Neutral",
        }
    }

    /// The full name, for help text and tests.
    pub fn title(self) -> &'static str {
        match self {
            Overlay::Off => "No overlay",
            Overlay::Clipping => "Clipping indicators",
            Overlay::FalseColour => "False colour",
            Overlay::Saturation => "Saturation overlay",
            Overlay::SkinTone => "Skin-tone overlay",
            Overlay::Neutral => "Highlight neutrals",
        }
    }

    /// The stored key, as the Mac writes `diagnosticOverlayMode`.
    pub fn key(self) -> &'static str {
        match self {
            Overlay::Off => "off",
            Overlay::Clipping => "clipping",
            Overlay::FalseColour => "falseColor",
            Overlay::Saturation => "saturation",
            Overlay::SkinTone => "skinTone",
            Overlay::Neutral => "neutralCandidates",
        }
    }

    /// A stored key; anything else is no overlay.
    pub fn from_key(key: &str) -> Overlay {
        Overlay::ALL.into_iter().find(|mode| mode.key() == key).unwrap_or(Overlay::Off)
    }

    /// The overlay is painted over the photograph.
    pub fn shown(self) -> bool {
        self != Overlay::Off
    }
}

/// A painted overlay: premultiplied RGBA8, row-major, top row first, exactly
/// the shown crop's shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Raster {
    /// Paints `mode` over encoded RGBA8 pixels of the shown crop. `wide` says
    /// the pixels have Rec. 2020 primaries with the sRGB curve, as the helper
    /// names them; everything here works in Rec. 709.
    pub fn paint(mode: Overlay, source: &[u8], width: usize, height: usize, wide: bool) -> Option<Raster> {
        if mode == Overlay::Off || width == 0 || height == 0 || source.len() < width * height * 4 {
            return None;
        }
        let mut rgba = vec![0u8; width * height * 4];
        for (pixel, out) in source.chunks_exact(4).take(width * height).zip(rgba.chunks_exact_mut(4)) {
            let rgb = rec709([pixel[0], pixel[1], pixel[2]], wide);
            let painted = match mode {
                Overlay::Clipping => clipping(rgb),
                Overlay::FalseColour => false_colour(rgb),
                Overlay::Saturation => saturation(rgb),
                Overlay::SkinTone => skin_tone(rgb),
                Overlay::Neutral => neutral(rgb),
                Overlay::Off => None,
            };
            if let Some([r, g, b, a]) = painted {
                let premultiply = |value: u8| (value as u32 * a as u32 / 255) as u8;
                out.copy_from_slice(&[premultiply(r), premultiply(g), premultiply(b), a]);
            }
        }
        Some(Raster { width, height, rgba })
    }
}

/// BT.709 luma of encoded RGB, the integer rule the Mac's overlays share.
fn display_luma([r, g, b]: [u8; 3]) -> u8 {
    ((54 * r as u32 + 183 * g as u32 + 19 * b as u32) >> 8) as u8
}

fn srgb_decode(value: f64) -> f64 {
    if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

fn srgb_encode(value: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 { 12.92 * value } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

/// Rec. 2020 linear -> Rec. 709 linear, the Mac's matrix.
const REC2020_TO_709: [[f64; 3]; 3] = [
    [3.240_454, -1.537_139, -0.498_531],
    [-0.969_266, 1.876_011, 0.041_556],
    [0.055_643, -0.204_026, 1.057_225],
];
const REC709_TO_XYZ: [[f64; 3]; 3] = [
    [0.636_958, 0.144_617, 0.168_881],
    [0.262_700, 0.677_998, 0.059_302],
    [0.028_073, 0.163_020, 0.808_907],
];

/// One encoded pixel in Rec. 709, converting a Rec. 2020 preview as the Mac
/// does.
fn rec709(pixel: [u8; 3], wide: bool) -> [f64; 3] {
    let channel = |value: u8| value as f64 / 255.0;
    let mut rgb = [channel(pixel[0]), channel(pixel[1]), channel(pixel[2])];
    if wide {
        let linear = rgb.map(srgb_decode);
        let xyz = REC709_TO_XYZ.map(|row| row[0] * linear[0] + row[1] * linear[1] + row[2] * linear[2]);
        rgb = std::array::from_fn(|c| srgb_encode(REC2020_TO_709[c][0] * xyz[0] + REC2020_TO_709[c][1] * xyz[1] + REC2020_TO_709[c][2] * xyz[2]));
    }
    rgb
}

fn byte(value: f64) -> u8 {
    (value * 255.0).round() as u8
}

fn colour([r, g, b]: [f64; 3]) -> [u8; 4] {
    [byte(r), byte(g), byte(b), 255]
}

/// Shadows at or below 5% blue, highlights at or above 99.9% luma or an
/// individually clipped channel red.
fn clipping(rgb: [f64; 3]) -> Option<[u8; 4]> {
    let low = 0.05;
    let high = 0.999;
    let luma = display_luma(rgb.map(byte)) as f64 / 255.0;
    let channel_clipped = rgb.iter().copied().fold(0.0, f64::max) >= high;
    if luma <= low {
        Some([12, 34, 230, 230])
    } else if luma >= high || channel_clipped {
        Some([230, 18, 12, 230])
    } else {
        None
    }
}

/// The exposure bands, 0 to 1 luma.
fn false_colour(rgb: [f64; 3]) -> Option<[u8; 4]> {
    let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let bands: [(f64, [f64; 3]); 13] = [
        (0.956, [0.19, 0.01, 0.01]),
        (0.911, [0.26, 0.05, 0.05]),
        (0.836, [0.33, 0.15, 0.07]),
        (0.728, [0.44, 0.25, 0.13]),
        (0.596, [0.62, 0.39, 0.18]),
        (0.457, [0.67, 0.65, 0.22]),
        (0.328, [0.46, 0.46, 0.46]),
        (0.222, [0.18, 0.40, 0.27]),
        (0.140, [0.13, 0.29, 0.21]),
        (0.077, [0.05, 0.17, 0.28]),
        (0.038, [0.05, 0.09, 0.19]),
        (0.019, [0.04, 0.05, 0.10]),
        (0.0, [0.00, 0.04, 0.04]),
    ];
    let band = bands.iter().find(|(edge, _)| luma >= *edge).map(|(_, colour)| *colour).unwrap_or([0.0, 0.04, 0.04]);
    Some(colour(band))
}

/// HSV saturation bands, near-neutral to over-saturated.
fn saturation(rgb: [f64; 3]) -> Option<[u8; 4]> {
    let maximum = rgb[0].max(rgb[1]).max(rgb[2]);
    let minimum = rgb[0].min(rgb[1]).min(rgb[2]);
    let value = if maximum > 0.0 { (maximum - minimum) / maximum } else { 0.0 };
    let bands: [(f64, [f64; 3]); 13] = [
        (0.74, [0.30, 0.01, 0.01]),
        (0.62, [0.37, 0.07, 0.07]),
        (0.50, [0.41, 0.19, 0.16]),
        (0.39, [0.52, 0.25, 0.22]),
        (0.30, [0.62, 0.39, 0.18]),
        (0.22, [0.67, 0.65, 0.22]),
        (0.16, [0.46, 0.46, 0.46]),
        (0.12, [0.18, 0.40, 0.27]),
        (0.08, [0.13, 0.29, 0.21]),
        (0.05, [0.05, 0.17, 0.28]),
        (0.03, [0.05, 0.09, 0.19]),
        (0.01, [0.03, 0.06, 0.12]),
        (0.0, [0.00, 0.04, 0.04]),
    ];
    let band = bands.iter().find(|(edge, _)| value >= *edge).map(|(_, colour)| *colour).unwrap_or([0.0, 0.04, 0.04]);
    Some(colour(band))
}

fn wrapped_degrees(angle: f64) -> f64 {
    let mut value = angle;
    while value > 180.0 {
        value -= 360.0;
    }
    while value < -180.0 {
        value += 360.0;
    }
    value
}

/// The skin-hue guide: the traditional 18.7° line in yellow, greener and
/// magenther hues in green and magenta. Not skin detection.
fn skin_tone(rgb: [f64; 3]) -> Option<[u8; 4]> {
    let maximum = rgb[0].max(rgb[1]).max(rgb[2]);
    let minimum = rgb[0].min(rgb[1]).min(rgb[2]);
    let delta = maximum - minimum;
    if delta <= 0.0001 {
        return None;
    }
    let lightness = (maximum + minimum) / 2.0;
    let mut hue = if maximum == rgb[0] {
        60.0 * ((rgb[1] - rgb[2]) / delta).rem_euclid(6.0)
    } else if maximum == rgb[1] {
        60.0 * ((rgb[2] - rgb[0]) / delta + 2.0)
    } else {
        60.0 * ((rgb[0] - rgb[1]) / delta + 4.0)
    };
    if hue < 0.0 {
        hue += 360.0;
    }
    // MONO-Balance defaults: target 18.7°, skin range 5.74°, deviation 18.53°.
    let skin_range = 2.0 + 0.5 * 0.4 * 18.7;
    let deviation_range = 1.7 + 1.0 * 0.9 * 18.7;
    let hue_delta = wrapped_degrees(hue - 18.7);
    let (mapped_hue, mapped_saturation) = if hue_delta.abs() < skin_range {
        (60.0, 0.9)
    } else if hue_delta > 0.0 && hue_delta.abs() < deviation_range {
        (140.0, 0.6)
    } else if hue_delta < 0.0 && hue_delta.abs() < deviation_range {
        (300.0, 0.7)
    } else {
        return None;
    };
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * mapped_saturation;
    let sector: f64 = mapped_hue / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let match_value = lightness - chroma / 2.0;
    let vivid = match sector.floor() as i32 {
        0 => [chroma, x, 0.0],
        1 => [x, chroma, 0.0],
        2 => [0.0, chroma, x],
        3 => [0.0, x, chroma],
        4 => [x, 0.0, chroma],
        _ => [chroma, 0.0, x],
    };
    Some(colour([vivid[0] + match_value, vivid[1] + match_value, vivid[2] + match_value]))
}

/// Near-neutral, above 10% brightness: a highlight that can still be white
/// balanced.
fn neutral(rgb: [f64; 3]) -> Option<[u8; 4]> {
    let brightness = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let near_neutral = (rgb[0] - rgb[1]).abs() < 0.02 && (rgb[1] - rgb[2]).abs() < 0.02;
    (near_neutral && brightness > 0.1).then_some([0, 230, 0, 255])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(value: u8, alpha: u8) -> [u8; 4] {
        [value, value, value, alpha]
    }

    #[test]
    fn keys_round_trip_and_unknown_is_off() {
        for mode in Overlay::ALL {
            assert_eq!(Overlay::from_key(mode.key()), mode);
            assert!(mode.shown());
        }
        assert_eq!(Overlay::from_key("waveform"), Overlay::Off);
        assert_eq!(Overlay::from_key(""), Overlay::Off);
        assert_eq!(Overlay::Off.key(), "off");
    }

    #[test]
    fn luma_weights_match_the_mac() {
        assert_eq!(display_luma([0, 0, 0]), 0);
        assert_eq!(display_luma([255, 255, 255]), 255);
        assert_eq!(display_luma([255, 0, 0]), 53);
    }

    #[test]
    fn clipping_marks_shadows_blue_and_highlights_red() {
        assert_eq!(clipping([0.0, 0.0, 0.0]), Some([12, 34, 230, 230]));
        let red = clipping([1.0, 0.0, 0.0]).unwrap();
        assert_eq!(&red[..3], &[230, 18, 12], "A clipped channel is a clipped highlight");
        assert_eq!(clipping([0.5, 0.5, 0.5]), None);
        assert_eq!(clipping([1.0, 1.0, 1.0]), Some([230, 18, 12, 230]));
    }

    #[test]
    fn false_colour_runs_dark_blue_to_dark_red() {
        assert_eq!(false_colour([0.0, 0.0, 0.0]).unwrap()[..3], [0, 10, 10], "Below 1.9% is the darkest band");
        let mid = false_colour([128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0]).unwrap();
        assert!(mid[0] > 100 && mid[1] > 90, "Mid grey is the olive band, got {mid:?}");
        let high = false_colour([1.0, 1.0, 1.0]).unwrap();
        assert_eq!(&high[..3], &[48, 3, 3], "White is the clipped red band");
    }

    #[test]
    fn saturation_separates_neutral_from_vivid() {
        let neutral = saturation([0.4, 0.4, 0.4]).unwrap();
        assert_eq!(&neutral[..3], &[0, 10, 10], "Zero saturation is the darkest band");
        let vivid = saturation([1.0, 0.0, 0.0]).unwrap();
        assert_eq!(&vivid[..3], &[77, 3, 3], "Full saturation is the top band");
    }

    #[test]
    fn neutral_highlights_are_green_and_colour_is_not() {
        assert_eq!(neutral([0.5, 0.5, 0.5]), Some([0, 230, 0, 255]));
        assert_eq!(neutral([0.05, 0.05, 0.05]), None, "Too dark to white balance");
        assert_eq!(neutral([0.5, 0.45, 0.5]), None, "Too far from neutral");
    }

    #[test]
    fn skin_guide_follows_the_hue() {
        // A hue just above 18.7° is on the line; a green-grey is not.
        let skin = skin_tone([0.8, 0.6, 0.5]).unwrap();
        assert_eq!(skin[3], 255);
        assert_eq!(skin_tone([0.3, 0.3, 0.3]), None, "Greys have no hue");
        assert_eq!(skin_tone([0.2, 0.5, 0.2]), None, "Green is outside the guide");
    }

    #[test]
    fn paint_is_premultiplied_and_bounded() {
        let pixels: Vec<u8> = (0..4).flat_map(|_| grey(0, 255)).collect();
        let raster = Raster::paint(Overlay::Clipping, &pixels, 2, 2, false).unwrap();
        assert_eq!((raster.width, raster.height), (2, 2));
        assert_eq!(&raster.rgba[..4], &[10, 30, 207, 230]);
        assert!(Raster::paint(Overlay::Off, &pixels, 2, 2, false).is_none());
        assert!(Raster::paint(Overlay::Clipping, &pixels, 2, 3, false).is_none());
    }

    #[test]
    fn wide_pixels_convert_before_choosing_a_band() {
        let white = Raster::paint(Overlay::FalseColour, &[255, 255, 255, 255], 1, 1, true).unwrap();
        assert_eq!(white.rgba[3], 255);
        assert_eq!(&white.rgba[..3], &[48, 3, 3], "White is the top false-colour band");
    }
}
