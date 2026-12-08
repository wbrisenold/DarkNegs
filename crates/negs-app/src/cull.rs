//! One frame measured for the Library's cull (`CullAnalyzer.swift`): the
//! photograph decoded at 1024 px, EXIF read, then `negs-cull`'s blur,
//! exposure and dHash maths.
//!
//! macOS measures the same crate through `spektrafilm-native` and adds
//! Vision's faces, eyes and saliency. Linux has no such framework, so a
//! frame keeps the pixel metrics and gets no face or subject record: the
//! Closed Eyes and Back Focus chips stay empty, and subject-focus verdicts
//! never override the tile rule. The Mac's own RAW preview comes from Image
//! I/O; here a RAW decodes through its embedded preview.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use negs_cull::{blur, exposure, grouping, hash};
use negs_library::cull::{self, Analysis, Blur, Exposure};

use crate::model::is_raw;
use crate::thumbnail;

/// The size every frame is measured at, as upstream detects at.
pub const ANALYSIS_PIXEL_SIZE: u32 = 1024;

/// Decodes and measures one photograph. Off the UI thread: a RAW preview and
/// a 1024 px Laplacian are tens of milliseconds.
pub fn analyze_frame(path: &Path) -> Result<Analysis, String> {
    let decoded = if is_raw(path) {
        thumbnail::raw_preview(path, ANALYSIS_PIXEL_SIZE)
    } else {
        thumbnail::decode_file(path, ANALYSIS_PIXEL_SIZE, false)
    }
    .map_err(|error| format!("{}: {error}", path.display()))?;
    if decoded.width == 0 || decoded.height == 0 {
        return Err(format!("{}: empty frame", path.display()));
    }
    let mut rgb = Vec::with_capacity(decoded.rgba.len() / 4 * 3);
    for pixel in decoded.rgba.chunks_exact(4) {
        rgb.extend_from_slice(&pixel[..3]);
    }
    let frame = image::RgbImage::from_raw(decoded.width, decoded.height, rgb).ok_or_else(|| format!("{}: frame size", path.display()))?;
    let dynamic = image::DynamicImage::ImageRgb8(frame);
    let gray = dynamic.to_luma8();
    let facts = Facts::read(path);

    let intent = blur::ExifIntent {
        aperture: facts.aperture,
        focal_length_mm: facts.focal_length_mm,
        shutter_speed: facts.shutter_speed.clone(),
    };
    let measured_blur = blur::compute_blur(&gray, Some(&intent));
    let measured_exposure = exposure::compute_exposure(&gray);
    let phash = hash::to_hex(&hash::dhash(&dynamic));

    Ok(Analysis {
        blur: Some(Blur {
            laplacian_variance: measured_blur.laplacian_variance,
            mean_tile_variance: measured_blur.mean_tile_variance,
            max_tile_variance: measured_blur.max_tile_variance,
            p95_tile_variance: measured_blur.p95_tile_variance,
            sharp_tile_fraction: measured_blur.sharp_tile_fraction,
            largest_sharp_cluster: measured_blur.largest_sharp_cluster,
            bokeh_likely: measured_blur.bokeh_likely,
            shake_risk: measured_blur.shake_risk,
            is_blurry: measured_blur.is_blurry,
        }),
        exposure: Some(Exposure {
            mean_luminance: measured_exposure.mean_luminance,
            pct_underexposed: measured_exposure.pct_underexposed,
            pct_overexposed: measured_exposure.pct_overexposed,
            verdict: measured_exposure.verdict,
        }),
        phash: Some(phash),
        pixel_width: Some(decoded.width),
        pixel_height: Some(decoded.height),
        capture_timestamp: facts.timestamp,
        capture_day: facts.capture_day,
        camera: facts.camera,
        lens: facts.lens,
        iso: facts.iso,
        aperture: facts.aperture,
        shutter_speed: facts.shutter_speed,
        focal_length_mm: facts.focal_length_mm,
        ..Default::default()
    })
}

/// Duplicate and scene labels from the stored timestamp and dHash alone, so
/// changing a threshold never decodes a frame again (`cull_regroup`).
/// `entries` is `(path, timestamp, phash)`.
pub fn regroup(entries: &[(PathBuf, i64, Option<String>)], settings: &cull::Settings) -> (BTreeMap<PathBuf, Option<String>>, BTreeMap<PathBuf, Option<String>>) {
    let dup_entries: Vec<grouping::DupEntry> = entries
        .iter()
        .enumerate()
        .map(|(index, (_, timestamp, phash))| grouping::DupEntry {
            index,
            timestamp: *timestamp,
            phash: phash.as_deref().and_then(hash::from_hex),
        })
        .collect();
    let duplicates = grouping::find_duplicate_groups(&dup_entries, grouping::DUPLICATE_WINDOW_SECS, settings.duplicate_threshold as u32);
    let scenes = grouping::find_scene_groups(&dup_entries, settings.scene_window_secs);
    let mut out_duplicates = BTreeMap::new();
    let mut out_scenes = BTreeMap::new();
    for (index, (path, _, _)) in entries.iter().enumerate() {
        out_duplicates.insert(path.clone(), duplicates.get(&index).cloned());
        out_scenes.insert(path.clone(), scenes.get(&index).cloned());
    }
    (out_duplicates, out_scenes)
}

/// What the camera wrote down, as the analysis stores it (`CullEXIF`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    pub aperture: Option<f64>,
    pub shutter_speed: Option<String>,
    pub focal_length_mm: Option<f64>,
    pub timestamp: Option<i64>,
    pub capture_day: Option<String>,
}

impl Facts {
    pub fn read(path: &Path) -> Facts {
        let Some(metadata) = spektrafilm_io::read_metadata(path) else { return Facts::default() };
        let exif = &metadata.exif;
        let ratio = |value: Option<(u32, u32)>| value.filter(|&(_, d)| d != 0).map(|(n, d)| n as f64 / d as f64).filter(|v| *v > 0.0 && v.is_finite());
        let shutter = ratio(exif.exposure_time.as_ref().map(|r| (r.n, r.d))).map(shutter_text);
        let (timestamp, capture_day) = match exif.date_time_original.as_deref().and_then(cull::exif_time) {
            Some((seconds, day)) => (Some(seconds), Some(day)),
            None => match std::fs::metadata(path).and_then(|m| m.modified()) {
                Ok(modified) => {
                    let seconds = cull::seconds_of(modified);
                    (Some(seconds), Some(cull::day_of(seconds)))
                }
                Err(_) => (None, None),
            },
        };
        Facts {
            camera: crate::photo_facts::PhotoFacts::camera(metadata.make.as_deref(), metadata.model.as_deref()),
            lens: exif.lens_model.clone(),
            iso: exif.iso_speed_ratings.map(u32::from).or(exif.iso_speed),
            aperture: ratio(exif.fnumber.as_ref().map(|r| (r.n, r.d))),
            shutter_speed: shutter,
            focal_length_mm: ratio(exif.focal_length.as_ref().map(|r| (r.n, r.d))),
            timestamp,
            capture_day,
        }
    }
}

/// `0.008` reads as `1/125`; a whole second or more as `2` (`shutterText`).
pub fn shutter_text(seconds: f64) -> String {
    if seconds <= 0.0 {
        return "0".into();
    }
    if seconds >= 1.0 {
        return if seconds.round() == seconds { format!("{}", seconds as i64) } else { format!("{seconds:.1}") };
    }
    format!("1/{}", (1.0 / seconds).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_photo(tag: &str, width: u32, height: u32) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("negs-cull-frame-{tag}-{}.jpg", std::process::id()));
        let mut image = image::RgbImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let check = ((x / 8) ^ (y / 8)) & 1 == 0;
                image.put_pixel(x, y, image::Rgb([if check { 200 } else { 55 }; 3]));
            }
        }
        image.save(&path).unwrap();
        path
    }

    #[test]
    fn a_sharp_frame_reads_sharp_with_its_hash_and_exposure() {
        let path = write_photo("sharp", 640, 480);
        let analysis = analyze_frame(&path).expect("frame");
        let blur = analysis.blur.as_ref().expect("blur");
        assert!(blur.laplacian_variance > 100.0, "checkerboard reads sharp: {}", blur.laplacian_variance);
        assert!(!cull::is_blurry(&analysis, &cull::Settings::default()));
        assert_eq!(analysis.exposure.as_ref().map(|e| e.verdict.as_str()), Some("Normal"));
        let phash = analysis.phash.clone().expect("hash");
        assert_eq!(phash.len(), 36, "dHash writes 18 bytes as hex");
        assert_eq!(analysis.pixel_width, Some(640));
        assert_eq!(analysis.pixel_height, Some(480));
        assert!(analysis.subject_focus.is_none(), "no Vision on Linux");
        assert!(!analysis.is_empty());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_flat_frame_reads_blurry() {
        let path = std::env::temp_dir().join(format!("negs-cull-flat-{}.jpg", std::process::id()));
        image::RgbImage::from_pixel(320, 240, image::Rgb([120, 120, 120])).save(&path).unwrap();
        let analysis = analyze_frame(&path).expect("frame");
        assert!(cull::is_blurry(&analysis, &cull::Settings::default()));
        assert_eq!(cull::blur_intent(&analysis), cull::BlurIntent::OutOfFocus);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn shutter_speeds_read_as_the_mac_writes_them() {
        assert_eq!(shutter_text(0.008), "1/125");
        assert_eq!(shutter_text(1.0 / 2000.0), "1/2000");
        assert_eq!(shutter_text(2.0), "2");
        assert_eq!(shutter_text(1.3), "1.3");
        assert_eq!(shutter_text(0.0), "0");
    }
}
