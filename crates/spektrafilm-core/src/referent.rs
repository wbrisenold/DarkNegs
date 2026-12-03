//! Referent's colours on Blender AgX's tone map.
//!
//! Referent (Cullen Kelly Color) is a viewing LUT: its output is a finished
//! Rec.709 / BT.1886 image, with its own tone curve baked into the colour. AgX
//! and Referent therefore cannot be stacked — that renders the image twice.
//! This mode splits Referent along its neutral axis instead: evaluate the LUT
//! in its intended LogC3 / AWG3 encoding, decode the Rec.709 result to
//! BT.1886-linear light, then rescale that colour by the ratio that makes its
//! luminance match AgX's. AgX owns contrast and roll-off; Referent owns hue
//! and chroma.
//!
//! The LUT is a third-party product that is free but not redistributable, so
//! it is never vendored or baked into `data/`: it is loaded at runtime from
//! the user's Resolve installation (or `NEGS_REFERENT_LUT`). Builds without it
//! keep working; the caller falls back to plain Blender AgX Base.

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

/// Linear sRGB to linear ARRI Wide Gamut 3: the primaries the LogC3 Referent
/// LUTs are authored in.
const SRGB_TO_AWG3: [[f64; 3]; 3] = [
    [0.631_362_1, 0.270_812_36, 0.097_915_89],
    [0.036_753_58, 0.793_071_75, 0.170_135_22],
    [0.017_339_19, 0.148_795_57, 0.833_812_4],
];

/// The original Referent LogC3 / AWG3 viewing LUT (ARRI LogC3 to Rec.709
/// BT.1886, 33³). The V2 derivatives are not used: they are not the original
/// Referent transform.
const LUT_FILE_NAMES: [&str; 1] = ["Referent_LogC3_to_Rec709.cube"];

/// Where Resolve installs Luma Production's Referent viewing LUTs on macOS.
const RESOLVE_REFERENT_DIR: &str = "/Library/Application Support/Blackmagic Design/DaVinci Resolve/LUT/Luma Production LUTs/Viewing and Output/Referent";

type CubeCacheEntry = (u64, u128, Arc<Lut3d>);
static CUBE_CACHE: OnceLock<Mutex<HashMap<PathBuf, CubeCacheEntry>>> = OnceLock::new();

/// Replace a linear scan's output rendering with Referent's colour and AgX's
/// tone, leaving linear values the caller encodes once.
///
/// `output_color_space` names the primaries `image` is in, as
/// [`crate::agx_blender::apply`] reads it. Fails when no Referent LUT is
/// installed or it cannot be parsed; the caller should then fall back to
/// [`crate::agx_blender::apply`] rather than leave the image linear.
pub fn apply(image: &mut ImageBuf, output_color_space: &str) -> Result<(), String> {
    let path = resolve_lut_path().ok_or_else(|| {
        format!(
            "Referent LUT not found; set NEGS_REFERENT_LUT or install it in {RESOLVE_REFERENT_DIR}"
        )
    })?;
    let lut = load_cube(&path)?;
    apply_with_lut(image, output_color_space, &lut);
    Ok(())
}

/// [`apply`] with an already-loaded table, so the pixel path can be tested
/// without a licensed LUT installed.
fn apply_with_lut(image: &mut ImageBuf, output_color_space: &str, lut: &Lut3d) {
    let srgb = RgbColourspace::output("sRGB");
    let output = RgbColourspace::output(output_color_space);
    let into_rec709 = colorspace::icc_rgb_to_rgb(output, srgb);
    let from_rec709 = colorspace::icc_rgb_to_rgb(srgb, output);

    image.data.par_chunks_exact_mut(3).for_each(|px| {
        let linear_rec709 =
            colorspace::mat3_vec_f64(&into_rec709, [to_f64(px[0]), to_f64(px[1]), to_f64(px[2])]);
        let out = transplant(
            referent_linear(lut, linear_rec709),
            crate::agx_blender::tone(linear_rec709),
        );
        let display = colorspace::mat3_vec_f64(&from_rec709, out);
        for channel in 0..3 {
            px[channel] = from_f64(display[channel]);
        }
    });
}

/// Locate the installed LogC3 Referent LUT: `NEGS_REFERENT_LUT`, then a LUT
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

/// Parse a `.cube` file into the core interpolator's table layout, cached by
/// path, length and modification time. Only the standard `[0, 1]` domain is
/// accepted: the Referent LogC3 LUTs are authored with it.
pub(crate) fn load_cube(path: &Path) -> Result<Arc<Lut3d>, String> {
    let metadata = fs::metadata(path)
        .map_err(|e| format!("Cannot read Referent LUT {}: {e}", path.display()))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_nanos());
    let cache = CUBE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((len, stamp, lut)) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(path)
        && *len == metadata.len()
        && *stamp == modified
    {
        return Ok(lut.clone());
    }
    let text = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read Referent LUT {}: {e}", path.display()))?;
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
    let lut = Arc::new(Lut3d::from_triplets(n, values));
    let mut entries = cache.lock().unwrap_or_else(|p| p.into_inner());
    entries.insert(path.to_path_buf(), (metadata.len(), modified, lut.clone()));
    Ok(lut)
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

/// Give Referent's colour AgX's luminance.
///
/// AgX contributes exactly one number here — its display luminance, which is
/// the mode's tone — and none of its RGB reaches the output. Referent's colour
/// is scaled by that ratio, so the rendered chromaticity is Referent's, not a
/// blend of the two: every neutral lands on AgX's tone curve while hue and
/// chroma are entirely Referent's. Black and non-finite input falls back to
/// AgX itself, which at that level is the black point rather than a colour.
fn transplant(referent: [f64; 3], agx: [f64; 3]) -> [f64; 3] {
    let referent_y = luminance(referent);
    if !referent_y.is_finite() || referent_y <= 1e-6 {
        return agx;
    }
    let scale = luminance(agx) / referent_y;
    if !scale.is_finite() {
        return agx;
    }
    referent.map(|value| (value * scale).max(0.0))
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
                    text.push_str(&format!(
                        "{} {} {}\n",
                        r as f32 / last,
                        g as f32 / last,
                        b as f32 / last
                    ));
                }
            }
        }
        fs::write(&path, text).unwrap();
        path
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
    /// unmistakably different from AgX's at the same luminance.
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
                    text.push_str(&format!(
                        "{} {} {}\n",
                        r as f32 / last,
                        g as f32 / last * 0.5,
                        b as f32 / last * 0.25
                    ));
                }
            }
        }
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn referent_colour_replaces_agx_colour_instead_of_mixing() {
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
        let scale = luminance(agx) / luminance(referent);

        // Referent's colour, at AgX's luminance, exactly.
        for channel in 0..3 {
            assert!(
                (rendered[channel] - referent[channel] * scale).abs() < 1e-4,
                "channel {channel}: {rendered:?} is not Referent {:?} scaled by AgX's luminance",
                referent.map(|value| value * scale)
            );
        }

        // AgX's own colour is nowhere in the result, at any common brightness:
        // a mix would leave the channels between the two. The blue scene pixel
        // renders warm from Referent, while AgX renders it blue.
        assert!(
            referent[0] > referent[2] * 2.0,
            "test LUT should make the blue pixel warm: {referent:?}"
        );
        let agx_scale = luminance(rendered) / luminance(agx);
        let gap = (0..3)
            .map(|channel| (rendered[channel] - agx[channel] * agx_scale).abs())
            .fold(0.0, f64::max);
        assert!(
            gap > 1e-3,
            "output sits on AgX's colour: {rendered:?} vs {agx:?}"
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn transplant_keeps_agx_luminance_and_referent_chroma() {
        let referent = [0.18, 0.05, 0.02];
        let agx = [0.32, 0.25, 0.22];
        let out = transplant(referent, agx);
        assert!((luminance(out) - luminance(agx)).abs() < 1.0e-9);
        let scale = luminance(agx) / luminance(referent);
        for channel in 0..3 {
            assert!((out[channel] - referent[channel] * scale).abs() < 1.0e-12);
        }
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
        let error = match load_cube(&bad) {
            Ok(_) => panic!("a non-standard domain must be rejected"),
            Err(error) => error,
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
}
