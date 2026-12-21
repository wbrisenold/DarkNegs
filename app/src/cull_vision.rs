//! Linux cull face and eye detection through ONNX Runtime.
//!
//! YuNet 2023mar finds face boxes and five landmarks; OCEC-P scores each eye
//! open or closed. Models live under `~/.local/share/negs/models/cull/`.

use std::cell::RefCell;

use image::{RgbImage, imageops::FilterType};
use negs_app::cull::DetectedFace;

struct Models {
    yunet: ort::session::Session,
    ocec: ort::session::Session,
}

thread_local! {
    static MODELS: RefCell<Option<Models>> = const { RefCell::new(None) };
}

fn model_path(name: &str) -> Option<std::path::PathBuf> {
    dirs::home_dir()
        .map(|home| home.join(".local/share/negs/models/cull").join(name))
        .filter(|path| path.is_file())
}

fn build_models() -> Result<Models, String> {
    let environment = crate::masks_onnx::environment()?;
    let yunet_path = model_path("yunet_2023mar.onnx").ok_or("YuNet 2023mar model missing")?;
    let ocec_path = model_path("ocec_p.onnx").ok_or("OCEC-P model missing")?;
    let yunet = ort::session::Session::builder(environment)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .commit_from_file(&yunet_path)
        .map_err(|error| format!("{}: {error}", yunet_path.display()))?;
    let ocec = ort::session::Session::builder(environment)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .commit_from_file(&ocec_path)
        .map_err(|error| format!("{}: {error}", ocec_path.display()))?;
    Ok(Models { yunet, ocec })
}

/// Platform face detector registered with `negs_app::cull`.
pub fn detect(rgba: &[u8], width: u32, height: u32) -> Option<Vec<DetectedFace>> {
    MODELS.with(|slot| {
        if slot.borrow().is_none() {
            *slot.borrow_mut() = build_models().ok();
        }
        let mut borrow = slot.borrow_mut();
        let models = borrow.as_mut()?;
        detect_with_models(&mut models.yunet, &mut models.ocec, rgba, width, height)
    })
}

fn detect_with_models(
    yunet: &mut ort::session::Session,
    ocec: &mut ort::session::Session,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<DetectedFace>> {
    if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return None;
    }
    let rgb = RgbImage::from_raw(width, height, rgba_to_rgb(rgba, width, height))?;
    let resized = image::imageops::resize(&rgb, 640, 640, FilterType::Triangle);
    let mut input = vec![0f32; 3 * 640 * 640];
    for (y, row) in resized.rows().enumerate() {
        for (x, pixel) in row.enumerate() {
            for channel in 0..3 {
                input[channel * 640 * 640 + y * 640 + x] = f32::from(pixel.0[channel]) / 255.0;
            }
        }
    }
    let tensor = ort::value::Tensor::from_array(([1usize, 3, 640, 640], input)).ok()?;
    let outputs = yunet.run(ort::inputs!["input" => tensor]).ok()?;

    let data = |name: &str| -> Option<Vec<f32>> {
        let output = outputs.get(name)?;
        let (_, values) = output.try_extract_tensor::<f32>().ok()?;
        Some(values.to_vec())
    };

    let mut candidates: Vec<(f32, [f64; 4], [f64; 10])> = Vec::new();
    for stride in [8u32, 16, 32] {
        let cols = 640 / stride;
        let count = (cols * cols) as usize;
        let cls = data(&format!("cls_{stride}"))?;
        let obj = data(&format!("obj_{stride}"))?;
        let bbox = data(&format!("bbox_{stride}"))?;
        let kps = data(&format!("kps_{stride}"))?;
        if cls.len() < count || obj.len() < count || bbox.len() < count * 4 || kps.len() < count * 10 {
            continue;
        }
        for index in 0..count {
            let cls_score = cls[index].clamp(0.0, 1.0);
            let obj_score = obj[index].clamp(0.0, 1.0);
            let score = (cls_score * obj_score).sqrt();
            if score < 0.6 {
                continue;
            }
            let row = (index as u32) / cols;
            let col = (index as u32) % cols;
            let stride_f = f64::from(stride);
            let cx = (f64::from(col) + f64::from(bbox[index * 4])) * stride_f;
            let cy = (f64::from(row) + f64::from(bbox[index * 4 + 1])) * stride_f;
            let w = f64::from(bbox[index * 4 + 2]).exp() * stride_f;
            let h = f64::from(bbox[index * 4 + 3]).exp() * stride_f;
            let x0 = cx - w / 2.0;
            let y0 = cy - h / 2.0;
            let box_norm = [
                x0 / 640.0,
                1.0 - (y0 + h) / 640.0,
                w / 640.0,
                h / 640.0,
            ];
            let mut landmarks = [0f64; 10];
            for k in 0..5 {
                landmarks[k * 2] = (f64::from(kps[index * 10 + k * 2]) + f64::from(col)) * stride_f;
                landmarks[k * 2 + 1] = (f64::from(kps[index * 10 + k * 2 + 1]) + f64::from(row)) * stride_f;
            }
            candidates.push((score, box_norm, landmarks));
        }
    }
    if candidates.is_empty() {
        return Some(Vec::new());
    }
    candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut kept: Vec<(f32, [f64; 4], [f64; 10])> = Vec::new();
    for candidate in candidates {
        if kept.iter().all(|other| iou(&candidate.1, &other.1) < 0.3) {
            kept.push(candidate);
            if kept.len() >= 20 {
                break;
            }
        }
    }

    let sx = f64::from(width) / 640.0;
    let sy = f64::from(height) / 640.0;
    let mut faces = Vec::with_capacity(kept.len());
    for (_, box_norm, landmarks) in kept {
        let face_w_px = box_norm[2] * f64::from(width);
        let left = eye_openness(ocec, &rgb, landmarks[0] * sx, landmarks[1] * sy, face_w_px).unwrap_or(1.0);
        let right = eye_openness(ocec, &rgb, landmarks[2] * sx, landmarks[3] * sy, face_w_px).unwrap_or(1.0);
        faces.push(DetectedFace {
            bounding_box: box_norm,
            left_eye_open: left,
            right_eye_open: right,
            eyes_closed: left < 0.5 || right < 0.5,
        });
    }
    Some(faces)
}

fn rgba_to_rgb(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let pixels = width as usize * height as usize;
    let mut rgb = Vec::with_capacity(pixels * 3);
    for pixel in rgba.chunks_exact(4).take(pixels) {
        rgb.extend_from_slice(&pixel[..3]);
    }
    rgb
}

fn iou(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let (ax0, ay0, aw, ah) = (a[0], a[1], a[2], a[3]);
    let (bx0, by0, bw, bh) = (b[0], b[1], b[2], b[3]);
    let x0 = ax0.max(bx0);
    let y0 = ay0.max(by0);
    let x1 = (ax0 + aw).min(bx0 + bw);
    let y1 = (ay0 + ah).min(by0 + bh);
    let inter = (x1 - x0).max(0.0) * (y1 - y0).max(0.0);
    let union = aw * ah + bw * bh - inter;
    if union <= 0.0 { 0.0 } else { inter / union }
}

fn eye_openness(
    ocec: &mut ort::session::Session,
    rgb: &RgbImage,
    cx: f64,
    cy: f64,
    face_w: f64,
) -> Option<f64> {
    let (width, height) = (f64::from(rgb.width()), f64::from(rgb.height()));
    let crop_w = (face_w * 0.30).clamp(16.0, width);
    let crop_h = (crop_w * 24.0 / 40.0).clamp(12.0, height);
    let x0 = (cx - crop_w / 2.0).clamp(0.0, width);
    let y0 = (cy - crop_h / 2.0).clamp(0.0, height);
    let x1 = (cx + crop_w / 2.0).clamp(0.0, width);
    let y1 = (cy + crop_h / 2.0).clamp(0.0, height);
    let (x0, y0, x1, y1) = (x0.floor() as u32, y0.floor() as u32, x1.ceil() as u32, y1.ceil() as u32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut crop = RgbImage::new(x1 - x0, y1 - y0);
    for y in y0..y1 {
        for x in x0..x1 {
            crop.put_pixel(x - x0, y - y0, rgb.get_pixel(x, y).clone());
        }
    }
    let resized = image::imageops::resize(&crop, 40, 24, FilterType::Triangle);
    let mut input = vec![0f32; 3 * 24 * 40];
    for (y, row) in resized.rows().enumerate() {
        for (x, pixel) in row.enumerate() {
            for channel in 0..3 {
                input[channel * 24 * 40 + y * 40 + x] = f32::from(pixel.0[channel]) / 255.0;
            }
        }
    }
    let tensor = ort::value::Tensor::from_array(([1usize, 3, 24, 40], input)).ok()?;
    let outputs = ocec.run(ort::inputs!["images" => tensor]).ok()?;
    let output = outputs.get("prob_open")?;
    let (_, values) = output.try_extract_tensor::<f32>().ok()?;
    values.first().map(|value| f64::from((*value).clamp(0.0, 1.0)))
}
