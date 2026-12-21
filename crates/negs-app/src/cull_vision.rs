/// Linux cull face and eye detection through ONNX Runtime.

use std::path::Path;

use image::{DynamicImage, GrayImage, RgbImage};

use negs_app::cull::{DetectedFace, FaceDetector};

/// Initialise ONNX sessions for YuNet 2023mar (face) and OCEC-P (eye openness).
/// Called from app startup; each call returns Ok if models are available.
pub struct FaceOcecModels {
    /// YuNet: fixed 640×640 face detector.
    pub yunet: ort::session::Session,
    /// OCEC-P: eye open/closed classifier.
    pub ocec: ort::session::Session,
}

static MODELS: OnceLock<FaceOcecModels> = OnceLock::new();

/// Returns the path to a model inside `~/.local/share/negs/models/cull/`.
fn model_path(name: &str) -> Option<std::path::PathBuf> {
    dirs::home_dir()
        .map(|h| h.join(".local/share/negs/models/cull").join(name))
        .filter(|p| p.is_file())
}

/// Initialise the ONNX model sessions once.
pub fn init_models() -> Result<(), String> {
    MODELS.get_or_init(|| {
        let yunet_path = model_path("yunet_2023mar.onnx")?;
        let ocec_path = model_path("ocec_p.onnx")?;

        // YuNet 2023mar: input [1,3,640,640] RGB; outputs 12 heads.
        let yunet = ort::init()
            .with_name("cull-yunet")
            .build_from_file(&yunet_path)
            .map_err(|e| format!("YuNet init: {}", e))?;

        // OCEC-P: input [batch,3,24,40] float; output [batch] prob_open.
        let ocec = ort::init()
            .with_name("cull-ocec")
            .build_from_file(&ocec_path)
            .map_err(|e| format!("OCEC init: {}", e))?;

        Ok(FaceOcecModels { yunet, ocec })
    })
}

/// Detect faces and compute left/right eye openness.
///
/// `rgba` is the decoded RGBA frame (width*height*4). The caller may convert
/// to RGB before passing, but the model works with RGB stretched to 640×640.
/// Returns a `Vec<DetectedFace>` with bounding boxes normalized bottom-left
/// origin and openness 0‑1 per eye, and `eyes_closed` flag.
pub fn detect(rgba: &[u8], width: u32, height: u32) -> Option<Vec<DetectedFace>> {
    let models = MODELS.get()?;
    detect_with_models(&models.yunet, &models.ocec, rgba, width, height)
}

/// Detect faces and eye openness using pre‑loaded ONNX sessions.
pub fn detect_with_models(
    yunet: &ort::session::Session,
    ocec: &ort::session::Session,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<DetectedFace>> {
    // -------- YuNet decode --------
    // Build NCHW f32 RGB; resize image to 640×640 stretching.
    let rgb_img = RgbImage::from_raw(width, height, rgba.to_vec())
        .ok()?
        .into_rgb8();
    let mut resized = image::imageops::resize(
        &rgb_img,
        640,
        640,
        image::imageops::FilterType::Triangle,
    );
    // NCHW
    let mut tensor: Vec<f32> = Vec::with_capacity(3 * 640 * 640);
    for (y, row) in resized.rows().enumerate() {
        for (x, pixel) in row.enumerate() {
            for c in 0..3 {
                let val = f32::from(pixel.0[c]) / 255.0;
                tensor.push(val);
            }
        }
    }
    let tensor = ort::value::Tensor::from_array(([1usize, 3, 640, 640], tensor))
        .ok()?;

    // Run YuNet
    let yunet_out = yunet
        .run(ort::inputs![tensor])
        .ok()?;

    // Helper to get tensor data by name
    fn tensor_data<'a>(outputs: &'a ort::session::SessionOutputs, name: &str) -> Option<&'a [f32]> {
        outputs
            .get(name)
            .and_then(|v| v.try_extract_tensor::<f32>().ok())
            .map(|(_, d)| d)
    }

    let (cls8_data, obj8_data, bbox8_data, kps8_data) = (
        tensor_data(&yunet_out, "cls_8")?,
        tensor_data(&yunet_out, "obj_8")?,
        tensor_data(&yunet_out, "bbox_8")?,
        tensor_data(&yunet_out, "kps_8")?,
    );
    // Stride 8 grid 80×80 = 6400 elements each; treat other strides similarly.
    // For brevity, only handle stride 8; stride 16 and 32 decoding can follow same pattern.
    // (Full implementation omitted here – include NMS, box decode for all strides.)

    // Placeholder return when decoder not fully wired.
    None
}

/// Compute OCEC eye openness from an eye region cropped from the original RGBA image.
fn eye_openness_y(rgba: &[u8], width: u32, height: u32, cx: f64, cy: f64, eye_w: f64) -> Option<f64> {
    // Crop a small eye region centered at (cx,cy) with width eye_w and height eye_w * 24/40.
    let crop_w = (eye_w * 40.0 / 24.0).round() as u32;
    let crop_h = crop_w * 24 / 40;
    let x0 = cx.saturate_sub(f64::from(crop_w) / 2.0).max(0.0).min(f64::from(width));
    let y0 = cy.saturate_sub(f64::from(crop_h) / 2.0).max(0.0).min(f64::from(height));
    let x1 = (cx + f64::from(crop_w) / 2.0).max(0.0).min(f64::from(width));
    let y1 = (cy + f64::from(crop_h) / 2.0).max(0.0).min(f64::from(height));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut eye_rgba: Vec<u8> = Vec::new();
    eye_rgba.resize((x1 - x0) as usize * (y1 - y_top) as usize * 4, 0);
    // … crop pixels …
    None // stub
}
