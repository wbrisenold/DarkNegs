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
use std::sync::OnceLock;

use negs_cull::{blur, exposure, grouping, hash};
use negs_library::cull::{self, Analysis, Blur, ClosedEyes, Exposure, Face, FaceEyes, SubjectFocus};

use crate::model::is_raw;
use crate::thumbnail;

/// The size every frame is measured at, as upstream detects at.
pub const ANALYSIS_PIXEL_SIZE: u32 = 1024;

/// One face found by the platform detector.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetectedFace {
    /// Normalized box, bottom-left origin: `[x, y, width, height]`.
    pub bounding_box: [f64; 4],
    /// Left eye openness, 0 closed to 1 open.
    pub left_eye_open: f64,
    /// Right eye openness, 0 closed to 1 open.
    pub right_eye_open: f64,
    /// Whether the eyes are closed.
    pub eyes_closed: bool,
}

/// Platform face detector: RGBA frame, width, height -> faces.
pub type FaceDetector = fn(&[u8], u32, u32) -> Option<Vec<DetectedFace>>;

static FACE_DETECTOR: OnceLock<FaceDetector> = OnceLock::new();

/// Registers the platform face detector once. Later calls are ignored.
pub fn set_face_detector(detector: FaceDetector) {
    let _ = FACE_DETECTOR.set(detector);
}

/// A buffer a worker keeps between photographs: the frame compacted from
/// RGBA to RGB. It stays allocated, so a run over a folder decodes each frame
/// but allocates no second one.
#[derive(Default)]
pub struct Scratch {
    rgb: Vec<u8>,
}

/// Decodes and measures one photograph. Off the UI thread: a RAW preview and
/// a 1024 px Laplacian are tens of milliseconds.
pub fn analyze_frame(path: &Path) -> Result<Analysis, String> {
    analyze_frame_with(path, &mut Scratch::default())
}

/// [`analyze_frame`] with a worker's buffers kept across calls.
pub fn analyze_frame_with(path: &Path, scratch: &mut Scratch) -> Result<Analysis, String> {
    let decoded = if is_raw(path) {
        thumbnail::raw_preview(path, ANALYSIS_PIXEL_SIZE)
    } else {
        thumbnail::decode_file(path, ANALYSIS_PIXEL_SIZE, false)
    }
    .map_err(|error| format!("{}: {error}", path.display()))?;
    if decoded.width == 0 || decoded.height == 0 {
        return Err(format!("{}: empty frame", path.display()));
    }
    let thumbnail::Decoded { mut rgba, width, height, .. } = decoded;
    let detected = FACE_DETECTOR.get().and_then(|detector| (*detector)(&rgba, width, height));
    let face_thumbs: Vec<Option<PathBuf>> = detected
        .as_ref()
        .map(|faces| {
            faces
                .iter()
                .enumerate()
                .map(|(index, face)| crop_face_thumbnail(&rgba, width, height, face.bounding_box, path, index))
                .collect()
        })
        .unwrap_or_default();
    if compact_rgb(&mut rgba, width, height).is_none() {
        return Err(format!("{}: frame size", path.display()));
    }
    scratch.rgb = rgba;
    let frame = image::RgbImage::from_raw(width, height, std::mem::take(&mut scratch.rgb)).ok_or_else(|| format!("{}: frame size", path.display()))?;
    let dynamic = image::DynamicImage::ImageRgb8(frame);
    // `to_luma8` runs image's color-space transform and cannot write into a
    // buffer we own, so the grey frame is still one byte per pixel a frame.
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
    let face_boxes: Vec<[f64; 4]> = detected
        .as_ref()
        .map(|faces| faces.iter().map(|face| face.bounding_box).collect())
        .unwrap_or_default();
    let subject_focus = if !face_boxes.is_empty() {
        negs_cull::subject::compute_subject_focus(&gray, &face_boxes, "face").map(subject_focus)
    } else {
        let boxes = saliency_boxes(&gray);
        negs_cull::subject::compute_subject_focus(&gray, &boxes, "saliency").map(subject_focus)
    };
    let closed_eyes = detected.as_ref().map(|faces| ClosedEyes {
        face_count: u32::try_from(faces.len()).unwrap_or(u32::MAX),
        faces: faces
            .iter()
            .map(|face| FaceEyes {
                left_eye_open: face.left_eye_open,
                right_eye_open: face.right_eye_open,
                eyes_closed: face.eyes_closed,
                bounding_box: Some(face.bounding_box),
            })
            .collect(),
        has_closed_eyes: faces.iter().any(|face| face.eyes_closed),
    });
    let faces = detected.as_ref().map(|faces| {
        faces
            .iter()
            .enumerate()
            .map(|(index, face)| Face {
                face_index: u32::try_from(index).unwrap_or(u32::MAX),
                bounding_box: face.bounding_box,
                person_id: None,
                face_thumbnail_path: face_thumbs
                    .get(index)
                    .and_then(|path| path.as_ref())
                    .map(|path| path.to_string_lossy().into_owned()),
            })
            .collect()
    });
    // Give the buffer back to the worker for the next frame.
    scratch.rgb = dynamic.into_rgb8().into_raw();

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
        closed_eyes,
        subject_focus,
        faces,
        pixel_width: Some(width),
        pixel_height: Some(height),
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

/// RGBA to RGB in place: the write index always trails the read index, so a
/// frame is compacted without a second buffer. `None` when the buffer is not
/// `width * height` whole RGBA pixels.
fn compact_rgb(rgba: &mut Vec<u8>, width: u32, height: u32) -> Option<usize> {
    let pixels = rgba.len() / 4;
    if !rgba.len().is_multiple_of(4) || pixels != width as usize * height as usize {
        return None;
    }
    for index in 0..pixels {
        let (read, write) = (index * 4, index * 3);
        rgba[write] = rgba[read];
        rgba[write + 1] = rgba[read + 1];
        rgba[write + 2] = rgba[read + 2];
    }
    rgba.truncate(pixels * 3);
    Some(pixels)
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

/// `negs-cull`'s subject result in the library's record shape.
fn subject_focus(result: negs_cull::types::SubjectFocusResult) -> SubjectFocus {
    SubjectFocus {
        subject_blur_variance: result.subject_blur_variance,
        background_blur_variance: result.background_blur_variance,
        focus_ratio: result.focus_ratio,
        verdict: result.verdict,
        subject_source: result.subject_source,
    }
}

/// Coarse sharpness saliency: the sharpest eighth of an 8×8 grid, boxed.
fn saliency_boxes(gray: &image::GrayImage) -> Vec<[f64; 4]> {
    let (w, h) = (gray.width(), gray.height());
    if w < 8 || h < 8 {
        return vec![[0.25, 0.25, 0.5, 0.5]];
    }
    let (cols, rows) = (8u32, 8u32);
    let mut cells = vec![0.0f64; (cols * rows) as usize];
    let pixels = gray.as_raw();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let center = f64::from(pixels[(y * w + x) as usize]);
            let top = f64::from(pixels[((y - 1) * w + x) as usize]);
            let bottom = f64::from(pixels[((y + 1) * w + x) as usize]);
            let left = f64::from(pixels[(y * w + x - 1) as usize]);
            let right = f64::from(pixels[(y * w + x + 1) as usize]);
            let lap = top + bottom + left + right - 4.0 * center;
            let cell = ((y * rows / h) * cols + (x * cols / w)) as usize;
            cells[cell] += lap * lap;
        }
    }
    let mut sorted = cells.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let threshold = sorted[sorted.len() * 7 / 8];
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (cols, rows, 0u32, 0u32);
    for (index, value) in cells.iter().enumerate() {
        if *value >= threshold && *value > 0.0 {
            let cx = index as u32 % cols;
            let cy = index as u32 / cols;
            min_x = min_x.min(cx);
            min_y = min_y.min(cy);
            max_x = max_x.max(cx + 1);
            max_y = max_y.max(cy + 1);
        }
    }
    if min_x >= max_x || min_y >= max_y {
        return vec![[0.25, 0.25, 0.5, 0.5]];
    }
    let x = f64::from(min_x) / f64::from(cols);
    let y = 1.0 - f64::from(max_y) / f64::from(rows);
    let bw = f64::from(max_x - min_x) / f64::from(cols);
    let bh = f64::from(max_y - min_y) / f64::from(rows);
    vec![[x, y, bw, bh]]
}

/// Crops one face from RGBA, resizes to 96 px, and writes a PNG under the
/// cache's `faces` folder. `None` when the box is empty or the write fails.
fn crop_face_thumbnail(
    rgba: &[u8],
    width: u32,
    height: u32,
    bounding_box: [f64; 4],
    source: &Path,
    index: usize,
) -> Option<PathBuf> {
    let x0 = (bounding_box[0].clamp(0.0, 1.0) * f64::from(width)).floor() as u32;
    let y_top = ((1.0 - bounding_box[1] - bounding_box[3]).clamp(0.0, 1.0) * f64::from(height)).floor() as u32;
    let x1 = ((bounding_box[0] + bounding_box[2]).clamp(0.0, 1.0) * f64::from(width)).ceil() as u32;
    let y1 = ((1.0 - bounding_box[1]).clamp(0.0, 1.0) * f64::from(height)).ceil() as u32;
    let (x0, y_top) = (x0.min(width), y_top.min(height));
    let (x1, y1) = (x1.min(width), y1.min(height));
    if x1 <= x0 || y1 <= y_top {
        return None;
    }
    let mut crop = image::RgbaImage::new(x1 - x0, y1 - y_top);
    for y in y_top..y1 {
        for x in x0..x1 {
            let offset = ((y * width + x) * 4) as usize;
            let pixel = image::Rgba([rgba[offset], rgba[offset + 1], rgba[offset + 2], rgba[offset + 3]]);
            crop.put_pixel(x - x0, y - y_top, pixel);
        }
    }
    let side = 96u32;
    let thumb = image::imageops::resize(&crop, side, side, image::imageops::FilterType::Triangle);
    let dir = crate::session::cache_dir().join("faces");
    std::fs::create_dir_all(&dir).ok()?;
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(source.to_string_lossy().as_bytes());
    hasher.update(index.to_le_bytes());
    let digest = hasher.finalize();
    let name: String = digest.iter().take(12).map(|byte| format!("{byte:02x}")).collect();
    let path = dir.join(format!("{name}.png"));
    thumb.save(&path).ok()?;
    Some(path)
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
        assert!(analysis.subject_focus.is_some(), "saliency fallback measures subject focus");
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
    fn a_frame_compacts_to_rgb_in_place() {
        let (width, height) = (16u32, 16u32);
        let mut rgba: Vec<u8> = (0..width * height * 4).map(|index| (index % 251) as u8).collect();
        let mut expected = Vec::new();
        for pixel in rgba.chunks_exact(4) {
            expected.extend_from_slice(&pixel[..3]);
        }
        assert_eq!(compact_rgb(&mut rgba, width, height), Some((width * height) as usize));
        assert_eq!(rgba, expected);
        // A buffer that is not the frame's whole pixels is refused, not read past.
        let mut short = vec![0u8; 12];
        assert_eq!(compact_rgb(&mut short, width, height), None);
    }

    #[test]
    fn a_worker_gives_the_same_measurements_back_to_back() {
        let sharp = write_photo("reuse-sharp", 640, 480);
        let flat = std::env::temp_dir().join(format!("negs-cull-reuse-flat-{}.jpg", std::process::id()));
        image::RgbImage::from_pixel(320, 240, image::Rgb([120, 120, 120])).save(&flat).unwrap();
        let mut scratch = Scratch::default();
        let first = analyze_frame_with(&sharp, &mut scratch).expect("frame");
        let _other = analyze_frame_with(&flat, &mut scratch).expect("frame");
        let again = analyze_frame_with(&sharp, &mut scratch).expect("frame");
        assert_eq!(first.phash, again.phash);
        assert_eq!(first.pixel_width, again.pixel_width);
        assert_eq!(first.pixel_height, again.pixel_height);
        let (one, two) = (first.blur.as_ref().unwrap(), again.blur.as_ref().unwrap());
        assert_eq!(one.laplacian_variance, two.laplacian_variance);
        assert_eq!(one.p95_tile_variance, two.p95_tile_variance);
        let (one, two) = (first.exposure.as_ref().unwrap(), again.exposure.as_ref().unwrap());
        assert_eq!(one.mean_luminance, two.mean_luminance);
        assert_eq!(one.pct_overexposed, two.pct_overexposed);
        std::fs::remove_file(&sharp).unwrap();
        std::fs::remove_file(&flat).unwrap();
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
