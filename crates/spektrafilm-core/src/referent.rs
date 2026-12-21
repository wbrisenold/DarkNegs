//! Referent's colours on Blender `AgX`'s tone map.
//!
//! Referent (Cullen Kelly Color) is a viewing LUT: its output is a finished
//! Rec.709 / BT.1886 image, with its own tone curve baked into the colour. `AgX`
//! and Referent therefore cannot be stacked — that renders the image twice.
//! This mode splits Referent instead: evaluate the LUT in its intended
//! `LogC3` / AWG3 encoding, decode the Rec.709 result to BT.1886-linear light,
//! and transplant its hue onto `AgX`'s pixel. `AgX` owns contrast, roll-off and
//! the saturation level; Referent owns hue.
//!
//! The free LUT ships with Negs: the original 33³ cube is embedded from
//! `data/luts/referent/`. An installed copy (`NEGS_REFERENT_LUT`, Resolve)
//! still wins, so a newer Referent can replace it.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use rayon::prelude::*;
use spektrafilm_math::{
    colorspace::{self, RgbColourspace},
    image::ImageBuf,
    precision::{from_f64, to_f64},
};

use crate::lut::Lut3d;

/// Linear sRGB to linear ARRI Wide Gamut 3: the primaries the `LogC3` Referent
/// LUTs are authored in.
const SRGB_TO_AWG3: [[f64; 3]; 3] = [
    [0.631_362_1, 0.270_812_36, 0.097_915_89],
    [0.036_753_58, 0.793_071_75, 0.170_135_22],
    [0.017_339_19, 0.148_795_57, 0.833_812_4],
];

/// The original Referent `LogC3` / AWG3 viewing LUT (ARRI `LogC3` to Rec.709
/// BT.1886, 33³). The V2 derivatives are not used: they are not the original
/// Referent transform.
const LUT_FILE_NAMES: [&str; 1] = ["Referent_LogC3_to_Rec709.cube"];

/// The original cube, embedded so the look runs without an install.
const EMBEDDED_CUBE: &str =
    include_str!("../../../data/luts/referent/Referent_LogC3_to_Rec709.cube");

/// Where host installs Referent viewing LUTs.
const RESOLVE_REFERENT_DIR: &str = "/Library/Application Support/Blackmagic Design/DaVinci Resolve/LUT/Luma Production LUTs/Viewing and Output/Referent";

type CubeCacheEntry = (u64, u128, Arc<Lut3d>);
static CUBE_CACHE: OnceLock<Mutex<HashMap<PathBuf, CubeCacheEntry>>> = OnceLock::new();

/// Replace a linear scan's output rendering with Referent's colour and `AgX`'s
/// tone, leaving linear values the caller encodes once.
///
/// `output_color_space` names the primaries `image` is in, as
/// [`crate::agx_blender::apply`] reads it. Uses an installed LUT when there is
/// one, else the bundled cube. Fails when an installed LUT cannot be parsed;
/// the caller should then fall back to [`crate::agx_blender::apply`] rather
/// than leave the image linear.
pub fn apply(image: &mut ImageBuf, output_color_space: &str) -> Result<(), String> {
    let lut = match resolve_lut_path() {
        Some(path) => load_cube(&path)?,
        None => embedded_lut()?,
    };
    apply_with_lut(image, output_color_space, &lut);
    Ok(())
}

/// Compile Referent + AgX into LUT sampled by resident GPU export chain.
pub(crate) fn gpu_scan_lut(output_color_space: &str) -> Result<spektrafilm_gpu::ScanLut, String> {
    const SIZE: usize = 65;
    let lut = match resolve_lut_path() {
        Some(path) => load_cube(&path)?,
        None => embedded_lut()?,
    };
    let to_e_gamut = crate::agx_blender::TO_E_GAMUT;
    let from_e_gamut = colorspace::mat3_inverse(&to_e_gamut);
    let log2_min = crate::agx_blender::LOG2_MIN;
    let log2_span = crate::agx_blender::LOG2_MAX - log2_min;
    let mut data = Vec::with_capacity(SIZE * SIZE * SIZE * 4);
    for b in 0..SIZE {
        for g in 0..SIZE {
            for r in 0..SIZE {
                let allocated = [r, g, b].map(|n| n as f64 / (SIZE - 1) as f64);
                let e_gamut = allocated.map(|v| 2.0f64.powf(log2_min + v * log2_span));
                let linear_rec709 = colorspace::mat3_vec_f64(&from_e_gamut, e_gamut);
                let rendered = transform_rec709(&lut, linear_rec709);
                // Store BT.1886-encoded display codes: the log grid is coarse
                // (0.39 stops per cell), and interpolating encoded values keeps
                // smooth gradients accurate. Shader decodes with ^2.4.
                data.push([
                    rendered[0].max(0.0).powf(1.0 / 2.4) as f32,
                    rendered[1].max(0.0).powf(1.0 / 2.4) as f32,
                    rendered[2].max(0.0).powf(1.0 / 2.4) as f32,
                    0.0,
                ]);
            }
        }
    }
    let srgb = RgbColourspace::output("sRGB");
    let output = RgbColourspace::output(output_color_space);
    Ok(spektrafilm_gpu::ScanLut {
        size: SIZE as u32,
        rgba: data,
        input_to_rec709: colorspace::mat_f32(colorspace::icc_rgb_to_rgb(output, srgb)),
        rec709_to_output: colorspace::mat_f32(colorspace::icc_rgb_to_rgb(srgb, output)),
    })
}

/// [`apply`] with an already-loaded table, so the pixel path can be tested
/// without an installed LUT.
fn apply_with_lut(image: &mut ImageBuf, output_color_space: &str, lut: &Lut3d) {
    let srgb = RgbColourspace::output("sRGB");
    let output = RgbColourspace::output(output_color_space);
    let into_rec709 = colorspace::icc_rgb_to_rgb(output, srgb);
    let from_rec709 = colorspace::icc_rgb_to_rgb(srgb, output);

    image.data.par_chunks_exact_mut(3).for_each(|px| {
        let linear_rec709 =
            colorspace::mat3_vec_f64(&into_rec709, [to_f64(px[0]), to_f64(px[1]), to_f64(px[2])]);
        let out = transform_rec709(lut, linear_rec709);
        let display = colorspace::mat3_vec_f64(&from_rec709, out);
        for channel in 0..3 {
            px[channel] = from_f64(display[channel]);
        }
    });
}

fn transform_rec709(lut: &Lut3d, linear_rec709: [f64; 3]) -> [f64; 3] {
    transplant(
        referent_linear(lut, linear_rec709),
        crate::agx_blender::tone(linear_rec709),
    )
}

/// Locate the installed `LogC3` Referent LUT: `NEGS_REFERENT_LUT`, then a LUT
/// bundled beside the app's `Resources/LUTs`, then Resolve's LUT folder.
pub fn resolve_lut_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("NEGS_REFERENT_LUT") {
        let explicit = PathBuf::from(explicit);
        if explicit.is_file() {
            return Some(explicit);
        }
    }
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().and_then(Path::parent).map(Path::to_path_buf));
    if let Some(contents) = bundled {
        for name in LUT_FILE_NAMES {
            let candidate = contents.join("Resources/LUTs").join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for name in LUT_FILE_NAMES {
        let candidate = Path::new(RESOLVE_REFERENT_DIR).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Read a `.cube` file into the interpolator's table, cached by path, length
/// and modification time.
pub(crate) fn load_cube(path: &Path) -> Result<Arc<Lut3d>, String> {
    let metadata = fs::metadata(path)
        .map_err(|e| format!("Cannot read Referent LUT {}: {e}", path.display()))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_nanos());
    let cache = CUBE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((len, stamp, lut)) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(path)
        && *len == metadata.len()
        && *stamp == modified
    {
        return Ok(lut.clone());
    }
    let text = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read Referent LUT {}: {e}", path.display()))?;
    let lut = parse_cube(&text)?;
    let mut entries = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    entries.insert(path.to_path_buf(), (metadata.len(), modified, lut.clone()));
    Ok(lut)
}

/// Parse `.cube` text into the interpolator's table. Only the standard
/// `[0, 1]` domain is accepted: the Referent `LogC3` LUTs are authored with it.
fn parse_cube(text: &str) -> Result<Arc<Lut3d>, String> {
    let mut size = None;
    let mut domain_min = [0.0f64; 3];
    let mut domain_max = [1.0f64; 3];
    let mut values = Vec::<f32>::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with("TITLE") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("DOMAIN_MIN") {
            domain_min = parse_triplet(rest, "DOMAIN_MIN")?;
            continue;
        }
        if let Some(rest) = line.strip_prefix("DOMAIN_MAX") {
            domain_max = parse_triplet(rest, "DOMAIN_MAX")?;
            continue;
        }
        if let Some(rest) = line.strip_prefix("LUT_3D_SIZE") {
            let n: usize = rest
                .trim()
                .parse()
                .map_err(|_| "Invalid LUT_3D_SIZE".to_owned())?;
            if !(2..=256).contains(&n) {
                return Err(format!("Unsupported 3D LUT size: {n}"));
            }
            size = Some(n);
            continue;
        }
        if let Some(rest) = line.strip_prefix("LUT_1D_SIZE") {
            let _ = rest;
            return Err("Referent requires a 3D .cube LUT".into());
        }
        let mut parts = line.split_whitespace();
        let mut row = [0.0f64; 3];
        for value in &mut row {
            let Some(token) = parts.next() else {
                return Err(format!("Invalid LUT data row: {line}"));
            };
            *value = token
                .parse()
                .map_err(|_| format!("Invalid LUT data row: {line}"))?;
            if !value.is_finite() {
                return Err(format!("Invalid LUT data row: {line}"));
            }
        }
        if parts.next().is_some() {
            return Err(format!("Invalid LUT data row: {line}"));
        }
        values.extend(row.map(|value| value as f32));
    }
    if domain_min != [0.0; 3] || domain_max != [1.0; 3] {
        return Err("Referent requires a .cube LUT with a [0, 1] domain".into());
    }
    let n = size.ok_or("Missing LUT_3D_SIZE")?;
    if values.len() != n * n * n * 3 {
        return Err(format!(
            "Expected {} LUT entries, found {}",
            n * n * n,
            values.len() / 3
        ));
    }
    // .cube rows enumerate red fastest, which is already `Lut3d`'s layout.
    Ok(Arc::new(Lut3d::from_triplets(n, values)))
}

/// The bundled cube, parsed once.
fn embedded_lut() -> Result<Arc<Lut3d>, String> {
    static LUT: OnceLock<Result<Arc<Lut3d>, String>> = OnceLock::new();
    LUT.get_or_init(|| parse_cube(EMBEDDED_CUBE)).clone()
}

/// Referent's display-linear Rec.709 colour for a scene-linear Rec.709 pixel.
fn referent_linear(lut: &Lut3d, linear_rec709: [f64; 3]) -> [f64; 3] {
    let awg3 = SRGB_TO_AWG3.map(|row| {
        row[0] * linear_rec709[0] + row[1] * linear_rec709[1] + row[2] * linear_rec709[2]
    });
    let code = awg3.map(logc3_encode_ei800);
    let rendered = lut.sample(code);
    // Referent writes an SDR display-referred Rec.709 image, so remove its
    // BT.1886 display EOTF (gamma 2.4) — not the BT.709 scene-light OETF,
    // which would shift the LUT's RGB ratios and therefore its colour.
    rendered.map(|value| value.max(0.0).powf(2.4))
}

/// Give Referent's hue `AgX`'s tone and saturation.
///
/// `referent` is Referent's display-linear colour and `agx` `AgX`'s for the same
/// pixel. `AgX` supplies two numbers — its luminance, which is the mode's tone,
/// and its chroma magnitude, which is the saturation level. Hue comes from
/// Referent, so its colour mapping survives without the higher chroma and the
/// separate tone that made it unstackable.
///
/// The split happens in `OKLab`, where hue and chroma are independent: keep
/// Referent's hue angle, set the chroma distance to `AgX`'s, and take `AgX`'s
/// lightness. The linear result is then scaled to `AgX`'s luminance exactly, so
/// neutrals and coloured pixels both sit on `AgX`'s tone curve, and anything a
/// borrowed hue pushes outside the display range is desaturated toward its
/// neutral rather than clipped. Black, neutral and non-finite input falls back
/// to `AgX`, which at that level is the black point rather than a colour.
fn transplant(referent: [f64; 3], agx: [f64; 3]) -> [f64; 3] {
    let referent_y = luminance(referent);
    let agx_y = luminance(agx);
    if !referent_y.is_finite() || referent_y <= 1e-6 || !agx_y.is_finite() {
        return agx;
    }
    // Referent's colour at AgX's luminance: only its hue direction is used.
    let referent = referent.map(|value| (value * (agx_y / referent_y)).max(0.0));
    let [_, referent_a, referent_b] = oklab(referent);
    let referent_chroma = referent_a.hypot(referent_b);
    if !referent_chroma.is_finite() || referent_chroma <= 1.0e-9 {
        return agx;
    }
    let [agx_l, agx_a, agx_b] = oklab(agx);
    let chroma = agx_a.hypot(agx_b);
    let (hue_cos, hue_sin) = (referent_a / referent_chroma, referent_b / referent_chroma);
    let mut out = from_oklab([agx_l, chroma * hue_cos, chroma * hue_sin]);
    // Setting chroma moves linear luminance, and pinning luminance moves
    // chroma back by a few percent; four passes converge to both at once.
    for _ in 0..4 {
        let y = luminance(out);
        if !y.is_finite() || y <= 1.0e-9 {
            return agx;
        }
        let scaled = out.map(|value| value * (agx_y / y));
        let [lightness, a, b] = oklab(scaled);
        let current = a.hypot(b);
        if !current.is_finite() || current <= 1.0e-12 {
            return agx;
        }
        out = from_oklab([lightness, chroma * a / current, chroma * b / current]);
    }
    fit_display_gamut(out, agx_y).unwrap_or(agx)
}

/// Set the colour's luminance to `target_y` and desaturate it in `OKLab` until
/// it fits `[0, 1]`. The scale is applied *before* the test, so the returned
/// colour has exactly `target_y` and no channel outside the display range.
/// Reducing chroma at a fixed hue angle keeps the hue, where clipping the
/// channels would flatten them and rotate it; a hue borrowed from Referent can
/// sit a few percent outside the range even at `AgX`'s chroma, so this is the
/// usual case rather than an edge case.
fn fit_display_gamut(rgb: [f64; 3], target_y: f64) -> Option<[f64; 3]> {
    let scaled = |colour: [f64; 3]| -> Option<[f64; 3]> {
        let y = luminance(colour);
        if !y.is_finite() || y <= 1.0e-12 {
            return None;
        }
        let colour = colour.map(|value| value * (target_y / y));
        let high = colour.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let low = colour.iter().copied().fold(f64::INFINITY, f64::min);
        (high <= 1.0 + 1.0e-12 && low >= -1.0e-12).then_some(colour)
    };
    if let Some(fitted) = scaled(rgb) {
        return Some(fitted);
    }
    let [lightness, a, b] = oklab(rgb);
    let (mut inside, mut outside) = (0.0f64, 1.0f64);
    for _ in 0..32 {
        let mid = f64::midpoint(inside, outside);
        if scaled(from_oklab([lightness, a * mid, b * mid])).is_some() {
            inside = mid;
        } else {
            outside = mid;
        }
    }
    if inside <= 0.0 {
        return None;
    }
    scaled(from_oklab([lightness, a * inside, b * inside]))
}

/// Linear Rec.709 to `OKLab`, whose a/b axes separate hue from chroma.
#[inline]
fn oklab(rgb: [f64; 3]) -> [f64; 3] {
    let l = 0.412_221_470_8 * rgb[0] + 0.536_332_536_3 * rgb[1] + 0.051_445_992_9 * rgb[2];
    let m = 0.211_903_498_2 * rgb[0] + 0.680_699_545_1 * rgb[1] + 0.107_396_956_6 * rgb[2];
    let s = 0.088_302_461_9 * rgb[0] + 0.281_718_837_6 * rgb[1] + 0.629_978_700_5 * rgb[2];
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// `OKLab` back to linear Rec.709.
#[inline]
fn from_oklab(lab: [f64; 3]) -> [f64; 3] {
    let l = lab[0] + 0.396_337_777_4 * lab[1] + 0.215_803_757_3 * lab[2];
    let m = lab[0] - 0.105_561_345_8 * lab[1] - 0.063_854_172_8 * lab[2];
    let s = lab[0] - 0.089_484_177_5 * lab[1] - 1.291_485_548_0 * lab[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

#[inline]
fn luminance(rgb: [f64; 3]) -> f64 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

fn parse_triplet(rest: &str, name: &str) -> Result<[f64; 3], String> {
    let values: Result<Vec<f64>, _> = rest.split_whitespace().map(str::parse).collect();
    let values = values.map_err(|_| format!("Invalid {name}"))?;
    let [a, b, c]: [f64; 3] = values.try_into().map_err(|_| format!("Invalid {name}"))?;
    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return Err(format!("Invalid {name}"));
    }
    Ok([a, b, c])
}

#[inline]
fn logc3_encode_ei800(x: f64) -> f64 {
    const CUT: f64 = 0.010_591;
    if x > CUT {
        0.247_190 * (5.555_556 * x + 0.052_272).log10() + 0.385_537
    } else {
        5.367_655 * x + 0.092_809
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    /// Write a `.cube` whose output equals its input, so the test isolates the
    /// luminance transplant from any licensed LUT.
    fn identity_cube(name: &str, size: usize) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "negs-referent-{name}-{}-{size}.cube",
            std::process::id()
        ));
        let mut text = format!("LUT_3D_SIZE {size}\n");
        let last = (size - 1) as f32;
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    writeln!(
                        text,
                        "{} {} {}",
                        r as f32 / last,
                        g as f32 / last,
                        b as f32 / last
                    )
                    .expect("write to String");
                }
            }
        }
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn the_bundled_lut_is_the_original_33_grid() {
        let lut = embedded_lut().expect("bundled Referent LUT");
        // The original cube: LogC3(0.18) = 0.391 lands on display code 0.3827.
        assert!((lut.sample([0.391_006_8; 3])[0] - 0.3827).abs() < 2.0e-3);
        let mut previous = -1.0;
        for step in 0..=32 {
            let code = f64::from(step) / 32.0;
            let out = lut.sample([code; 3])[0];
            assert!(
                out.is_finite() && out >= previous - 1.0e-6,
                "neutral falls at {code}"
            );
            previous = out;
        }
    }

    #[test]
    fn neutrals_follow_agx_tone_with_referents_colour_path() {
        // An identity LUT isolates the transplant: Referent's own tone is the
        // LogC3/BT.1886 round trip, and the ratio must still land the neutral
        // exactly on AgX's curve.
        let path = identity_cube("neutral", 4);
        let lut = load_cube(&path).unwrap();
        for scene in [0.02f64, 0.18, 0.5, 1.0, 4.0] {
            let linear = [scene, scene, scene];
            let out = transplant(
                referent_linear(&lut, linear),
                crate::agx_blender::tone(linear),
            );
            let expected = crate::agx_blender::tone(linear);
            assert!(
                (luminance(out) - luminance(expected)).abs() < 5.0e-4,
                "neutral {scene} left AgX's curve: {out:?} vs {expected:?}"
            );
            // The rounded sRGB->AWG3 matrix leaves a ~1e-4 relative channel
            // spread; the ratio must not amplify it.
            let spread = (out[0] - out[1]).abs().max((out[1] - out[2]).abs());
            assert!(
                spread < 5.0e-4 * luminance(out).max(1.0e-3),
                "neutral {scene} shifted hue: {out:?}"
            );
        }
        fs::remove_file(path).ok();
    }

    /// A LUT that tints every sample warm, so Referent's colour is
    /// unmistakably different from `AgX`'s at the same luminance.
    fn tinted_cube(name: &str, size: usize) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "negs-referent-{name}-{}-{size}.cube",
            std::process::id()
        ));
        let mut text = format!("LUT_3D_SIZE {size}\n");
        let last = (size - 1) as f32;
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    writeln!(
                        text,
                        "{} {} {}",
                        r as f32 / last,
                        g as f32 / last * 0.5,
                        b as f32 / last * 0.25
                    )
                    .expect("write to String");
                }
            }
        }
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn referent_hue_survives_at_agx_saturation() {
        let path = tinted_cube("tint", 4);
        let lut = load_cube(&path).unwrap();
        let scene = [0.02, 0.03, 0.5];
        let mut image = ImageBuf::from_data(1, 1, scene.map(from_f64).to_vec());
        apply_with_lut(&mut image, "sRGB", &lut);
        let rendered = [
            to_f64(image.data[0]),
            to_f64(image.data[1]),
            to_f64(image.data[2]),
        ];
        let agx = crate::agx_blender::tone(scene);
        let referent = referent_linear(&lut, scene);
        let referent = referent.map(|value| value * (luminance(agx) / luminance(referent)));
        let [_, ra, rb] = oklab(referent);
        let [_, aa, ab] = oklab(agx);
        let [_, oa, ob] = oklab(rendered);

        // The test LUT is much warmer than AgX renders this blue pixel, so the
        // hue must follow the LUT and the chroma must follow AgX.
        let referent_chroma = ra.hypot(rb);
        let agx_chroma = aa.hypot(ab);
        assert!(
            (referent_chroma - agx_chroma).abs() > 1.0e-2,
            "test needs distinct chroma: referent {referent_chroma}, AgX {agx_chroma}"
        );
        // AgX's saturation level, reduced only where the LUT's hue cannot
        // reach it inside the display gamut at AgX's lightness. Either way it
        // must sit nearer AgX's strength than the LUT's own.
        let rendered_chroma = oa.hypot(ob);
        assert!(
            rendered_chroma <= agx_chroma + 1.0e-3,
            "saturation exceeded AgX's: {rendered_chroma} vs {agx_chroma}"
        );
        assert!(
            (rendered_chroma - agx_chroma).abs() < (rendered_chroma - referent_chroma).abs(),
            "saturation followed Referent ({referent_chroma}) more than AgX ({agx_chroma}): {rendered_chroma}"
        );
        assert!(
            rendered.iter().all(|value| *value <= 1.0 + 1.0e-6),
            "output left the display gamut: {rendered:?}"
        );
        let cosine = (ra * oa + rb * ob) / (referent_chroma * oa.hypot(ob));
        assert!(
            cosine > 1.0 - 1.0e-3,
            "hue did not come from Referent: cosine {cosine}"
        );
        // The pixel path stores f32, so allow its rounding, not more.
        assert!(
            (luminance(rendered) - luminance(agx)).abs() < 1.0e-6,
            "tone did not come from AgX: {rendered:?} vs {agx:?}"
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn transplant_keeps_agx_luminance_and_referent_hue() {
        let referent = [0.18, 0.05, 0.02];
        let agx = [0.32, 0.25, 0.22];
        let out = transplant(referent, agx);
        assert!((luminance(out) - luminance(agx)).abs() < 1.0e-9);

        let [_, ra, rb] = oklab(referent.map(|v| v * (luminance(agx) / luminance(referent))));
        let [_, aa, ab] = oklab(agx);
        let [_, oa, ob] = oklab(out);
        assert!(
            (oa.hypot(ob) - aa.hypot(ab)).abs() < 1.0e-3,
            "saturation should be AgX's: {} vs {}",
            oa.hypot(ob),
            aa.hypot(ab)
        );
        let cosine = (ra * oa + rb * ob) / (ra.hypot(rb) * oa.hypot(ob));
        assert!(cosine > 1.0 - 1.0e-4, "hue should be Referent's: {cosine}");
    }

    #[test]
    fn saturated_colours_stay_inside_the_display_gamut() {
        // Referent's own chroma here is far past white; taking AgX's chroma
        // must bring it back inside the display range instead of clipping it.
        let out = transplant([4.0, 0.05, 0.02], [0.95, 0.60, 0.35]);
        assert!(
            out.iter().all(|value| *value <= 1.0 + 1.0e-6),
            "transplant left the display gamut: {out:?}"
        );
    }

    #[test]
    fn black_and_non_finite_referent_values_fall_back_to_agx() {
        let agx = [0.3, 0.3, 0.3];
        assert_eq!(transplant([0.0, 0.0, 0.0], agx), agx);
        assert_eq!(transplant([f64::NAN, 0.0, 0.0], agx), agx);
        assert_eq!(transplant([1.0e-9, 0.0, 0.0], agx), agx);
    }

    #[test]
    fn cube_loader_rejects_wrong_domain_and_missing_files() {
        let missing = std::env::temp_dir().join("negs-referent-missing.cube");
        assert!(load_cube(&missing).is_err());

        let bad =
            std::env::temp_dir().join(format!("negs-referent-domain-{}.cube", std::process::id()));
        fs::write(
            &bad,
            "LUT_3D_SIZE 2\nDOMAIN_MAX 2 2 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n",
        )
        .unwrap();
        let Err(error) = load_cube(&bad) else {
            panic!("a non-standard domain must be rejected");
        };
        assert!(error.contains("domain"), "{error}");
        fs::remove_file(bad).ok();
    }

    #[test]
    fn logc3_encode_matches_arri_reference_points() {
        assert!((logc3_encode_ei800(0.18) - 0.391_006_8).abs() < 1.0e-4);
        assert!((logc3_encode_ei800(0.0) - 0.092_809).abs() < 1.0e-6);
        assert!((logc3_encode_ei800(1.0) - 0.570_673).abs() < 1.0e-4);
    }

    #[test]
    fn gpu_scan_lut_tracks_referent_agx_transform() {
        let compiled = gpu_scan_lut("sRGB").expect("GPU LUT");
        let lut = Lut3d::from_triplets(
            compiled.size as usize,
            compiled
                .rgba
                .iter()
                .flat_map(|rgba| rgba[..3].iter().copied())
                .collect(),
        );
        let reference = resolve_lut_path()
            .map_or_else(|| embedded_lut(), |path| load_cube(&path))
            .unwrap();
        let mut worst = 0.0f64;
        for i in 0..128 {
            let x = f64::from(i);
            let rgb = [
                ((x * 0.754_877_666).fract() * 12.0).max(1e-4),
                ((x * 0.569_840_296 + 0.23).fract() * 12.0).max(1e-4),
                ((x * 0.438_579_021 + 0.61).fract() * 12.0).max(1e-4),
            ];
            let e_gamut = colorspace::mat3_vec_f64(&crate::agx_blender::TO_E_GAMUT, rgb);
            let allocated = e_gamut.map(|v| {
                ((v.max(1e-10).log2() - crate::agx_blender::LOG2_MIN)
                    / (crate::agx_blender::LOG2_MAX - crate::agx_blender::LOG2_MIN))
                    .clamp(0.0, 1.0)
            });
            let approx = lut.sample(allocated).map(|v| v.max(0.0).powf(2.4));
            let expected = transform_rec709(&reference, rgb);
            for c in 0..3 {
                worst = worst.max((approx[c] - expected[c]).abs());
            }
        }
        assert!(worst < 0.01, "GPU LUT approximation max error {worst}");
    }
}
