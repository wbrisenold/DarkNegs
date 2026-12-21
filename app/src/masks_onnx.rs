//! In-process ONNX inference through `ort` (ONNX Runtime 1.31).
//!
//! One model file, one image in, one mask out: the same contract the python3
//! helper had, so `masks_ai`'s source transforms stay unchanged. The model's
//! own input shape decides the side; a graph that leaves it open gets the
//! provider's side (320 subject, 518 depth).

use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use image::{GrayImage, RgbImage};
use negs_app::masks::{MaskSource, Provider};

/// Built once: ONNX Runtime is process-wide, so only the session changes per
/// inference. A failed build is remembered, not retried.
static ENVIRONMENT: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();

const CANCELLED: &str = "Mask inference cancelled.";

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err(CANCELLED.into())
    } else {
        Ok(())
    }
}

pub(crate) fn environment() -> Result<&'static ort::environment::Environment, String> {
    ENVIRONMENT
        .get_or_init(|| {
            ort::init()
                .with_name("negs")
                .build()
                .map_err(|error| format!("ONNX Runtime: {error}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Side a model gets when its graph leaves the input size open.
pub fn side_for(source: MaskSource) -> u32 {
    if source.provider() == Some(Provider::Depth) {
        518
    } else {
        320
    }
}

/// How a model wants its input: side, and whether ImageNet mean and
/// deviation apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub side: u32,
    pub imagenet: bool,
}

/// BEN3 takes 1024 px and 0–1 values; the older graphs take ImageNet stats.
pub fn profile_for(model: &Path) -> Profile {
    let name = model
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.contains("ben3") {
        Profile {
            side: 1024,
            imagenet: false,
        }
    } else if name.contains("depth") {
        Profile {
            side: 518,
            imagenet: true,
        }
    } else {
        Profile {
            side: 320,
            imagenet: true,
        }
    }
}

/// Runs `model` over the preview and returns the mask at the preview's size.
pub fn infer(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    source: MaskSource,
    cancel: &AtomicBool,
) -> Result<GrayImage, String> {
    check_cancel(cancel)?;
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Err("The preview pixels are incomplete.".into());
    }
    let environment = environment()?;
    check_cancel(cancel)?;
    let mut session = ort::session::Session::builder(environment)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .commit_from_file(model)
        .map_err(|error| format!("{}: {error}", model.display()))?;
    check_cancel(cancel)?;
    let profile = profile_for(model);
    let fallback = if session.inputs().first().is_some() {
        profile.side
    } else {
        side_for(source)
    };
    let (side_w, side_h) = input_side(&session, fallback);

    let rgb = RgbImage::from_raw(
        width,
        height,
        rgba.chunks_exact(4)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
    )
    .ok_or("The preview pixels are incomplete.")?;
    let input =
        image::imageops::resize(&rgb, side_w, side_h, image::imageops::FilterType::Triangle);
    // ImageNet mean and deviation, or 0–1 for BEN3.
    let (mean, std) = if profile.imagenet {
        ([0.485f32, 0.456, 0.406], [0.229f32, 0.224, 0.225])
    } else {
        ([0.0f32; 3], [1.0f32; 3])
    };
    let plane = side_w as usize * side_h as usize;
    let mut tensor = vec![0f32; 3 * plane];
    for (index, pixel) in input.pixels().enumerate() {
        for channel in 0..3 {
            tensor[channel * plane + index] =
                (f32::from(pixel.0[channel]) / 255.0 - mean[channel]) / std[channel];
        }
    }
    check_cancel(cancel)?;
    let value =
        ort::value::Tensor::from_array(([1usize, 3, side_h as usize, side_w as usize], tensor))
            .map_err(|error| format!("ONNX input: {error}"))?;
    check_cancel(cancel)?;
    let outputs = session
        .run(ort::inputs![value])
        .map_err(|error| format!("ONNX inference failed: {error}"))?;
    check_cancel(cancel)?;
    let Some(output) = outputs.values().next() else {
        return Err("ONNX model returned no output.".into());
    };
    let (shape, data) = output
        .try_extract_tensor::<f32>()
        .map_err(|error| format!("ONNX output: {error}"))?;
    let dims: Vec<usize> = shape.iter().map(|dimension| *dimension as usize).collect();
    let (out_w, out_h) = match dims.len() {
        4 => (dims[3], dims[2]),
        3 => (dims[2], dims[1]),
        2 => (dims[1], dims[0]),
        _ => return Err(format!("ONNX returned an unexpected shape {dims:?}.")),
    };
    let plane = out_w * out_h;
    if out_w == 0 || out_h == 0 || data.len() < plane {
        return Err(format!(
            "ONNX returned {} values for a {out_w}x{out_h} mask.",
            data.len()
        ));
    }
    // The first plane is the mask; a model with several keeps its first.
    let values = &data[..plane];
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for value in values {
        low = low.min(*value);
        high = high.max(*value);
    }
    let span = high - low;
    let mut mask = GrayImage::new(out_w as u32, out_h as u32);
    for (index, value) in values.iter().enumerate() {
        let level = if span > 1e-6 {
            (value - low) / span
        } else {
            0.0
        };
        mask.put_pixel(
            index as u32 % out_w as u32,
            index as u32 / out_w as u32,
            image::Luma([(level * 255.0).round().clamp(0.0, 255.0) as u8]),
        );
    }
    let side = side_w.max(side_h);
    let mut mask =
        image::imageops::resize(&mask, side, side, image::imageops::FilterType::Triangle);
    match source {
        MaskSource::Background => {
            for pixel in mask.pixels_mut() {
                pixel.0[0] = 255 - pixel.0[0];
            }
        }
        MaskSource::DepthNear => threshold(&mut mask, 150),
        MaskSource::DepthMiddle => band(&mut mask, 80, 175),
        MaskSource::DepthFar => threshold_inverted(&mut mask, 105),
        _ => {}
    }
    let target = negs_app::masks::blank_for(width, height);
    Ok(image::imageops::resize(
        &mask,
        target.width(),
        target.height(),
        image::imageops::FilterType::Triangle,
    ))
}

/// Runs InsightFace SCRFD and rasterizes detected face boxes into one People mask.
pub fn infer_buffalo_people(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    cancel: &AtomicBool,
) -> Result<GrayImage, String> {
    check_cancel(cancel)?;
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Err("The preview pixels are incomplete.".into());
    }
    let environment = environment()?;
    let mut session = ort::session::Session::builder(environment)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .commit_from_file(model)
        .map_err(|error| format!("{}: {error}", model.display()))?;
    let rgb = RgbImage::from_raw(
        width,
        height,
        rgba.chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
    )
    .ok_or("The preview pixels are incomplete.")?;
    let side = 640u32;
    let input = image::imageops::resize(&rgb, side, side, image::imageops::FilterType::Triangle);
    let plane = (side * side) as usize;
    let mut tensor = vec![0f32; 3 * plane];
    for (i, pixel) in input.pixels().enumerate() {
        for c in 0..3 {
            tensor[c * plane + i] = f32::from(pixel.0[c]) / 255.0;
        }
    }
    let value = ort::value::Tensor::from_array(([1usize, 3, side as usize, side as usize], tensor))
        .map_err(|error| format!("Buffalo input: {error}"))?;
    let outputs = session
        .run(ort::inputs![value])
        .map_err(|error| format!("Buffalo inference failed: {error}"))?;
    let mut scores: Vec<(usize, Vec<f32>)> = Vec::new();
    let mut boxes: Vec<(usize, Vec<f32>)> = Vec::new();
    for output in outputs.values() {
        let (shape, data) = output
            .try_extract_tensor::<f32>()
            .map_err(|error| format!("Buffalo output: {error}"))?;
        let dims: Vec<usize> = shape.iter().map(|d| *d as usize).collect();
        let Some(&last) = dims.last() else { continue };
        let count = dims.iter().product::<usize>() / last.max(1);
        if last == 1 {
            scores.push((count, data.to_vec()));
        }
        if last == 4 {
            boxes.push((count, data.to_vec()));
        }
    }
    if scores.is_empty() || boxes.is_empty() {
        return Err("Buffalo detector returned no face heads.".into());
    }
    let mut mask = GrayImage::new(width, height);
    let sx = width as f32 / side as f32;
    let sy = height as f32 / side as f32;
    for (count, values) in boxes {
        let Some((_, confidence)) = scores.iter().find(|(n, _)| *n == count) else {
            continue;
        };
        for i in 0..count.min(confidence.len()) {
            let score = confidence[i].clamp(0.0, 1.0);
            if score < 0.45 || i * 4 + 3 >= values.len() {
                continue;
            }
            let raw = [
                values[i * 4],
                values[i * 4 + 1],
                values[i * 4 + 2],
                values[i * 4 + 3],
            ];
            let stride = scrfd_stride(count).unwrap_or(8) as f32;
            let anchors_per_row = (side as f32 / stride).round() as usize;
            let anchor = i % (anchors_per_row * anchors_per_row * 2);
            let cell = anchor / 2;
            let anchor_x = (cell % anchors_per_row) as f32 * stride + stride * 0.5;
            let anchor_y = (cell / anchors_per_row) as f32 * stride + stride * 0.5;
            let (x0, y0, x1, y1) = (
                (anchor_x - raw[0] * stride) * sx,
                (anchor_y - raw[1] * stride) * sy,
                (anchor_x + raw[2] * stride) * sx,
                (anchor_y + raw[3] * stride) * sy,
            );
            let (x0, y0, x1, y1) = (
                x0.max(0.0) as u32,
                y0.max(0.0) as u32,
                x1.min(width as f32) as u32,
                y1.min(height as f32) as u32,
            );
            for y in y0.min(y1)..y1.max(y0) {
                for x in x0.min(x1)..x1.max(x0) {
                    mask.put_pixel(x, y, image::Luma([255]));
                }
            }
        }
    }
    check_cancel(cancel)?;
    if !mask.pixels().any(|p| p.0[0] > 0) {
        return Err("Buffalo found no faces.".into());
    }
    Ok(mask)
}

/// SCRFD 10G has two anchors per cell at strides 8, 16 and 32.
fn scrfd_stride(count: usize) -> Option<usize> {
    match count {
        12_800 => Some(8),
        3_200 => Some(16),
        800 => Some(32),
        _ => None,
    }
}

#[cfg(test)]
mod buffalo_contract_tests {
    use super::scrfd_stride;

    #[test]
    fn scrfd_heads_have_expected_anchor_counts() {
        assert_eq!(scrfd_stride(12_800), Some(8));
        assert_eq!(scrfd_stride(3_200), Some(16));
        assert_eq!(scrfd_stride(800), Some(32));
        assert_eq!(scrfd_stride(100), None);
    }

    #[test]
    fn landmark_and_embedding_contracts_are_explicit() {
        assert!(valid_landmark_shape(&[1, 212]));
        assert!(valid_landmark_shape(&[1, 106, 2]));
        assert!(!valid_landmark_shape(&[1, 5, 2]));
        assert!(valid_embedding_shape(&[1, 512]));
        assert!(!valid_embedding_shape(&[1, 256]));
    }

    fn valid_landmark_shape(shape: &[usize]) -> bool {
        shape == [1, 212] || shape == [1, 106, 2]
    }

    fn valid_embedding_shape(shape: &[usize]) -> bool {
        shape == [1, 512]
    }
}

/// SAM 2.1 encoder content size inside the 1024 square: longest side 1024,
/// other side keeps the aspect ratio.
pub fn sam_content_size(width: u32, height: u32) -> (u32, u32) {
    let long = width.max(height).max(1);
    let scale = 1024.0 / long as f64;
    (
        ((width as f64 * scale).round() as u32).max(1),
        ((height as f64 * scale).round() as u32).max(1),
    )
}

/// Runs the SAM 2.1 encoder and decoder on one prompt set. Returns a mask at
/// the app's mask size.
pub fn infer_prompted(
    encoder: &Path,
    decoder: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    prompt: &negs_app::masks::PromptState,
    cancel: &AtomicBool,
) -> Result<GrayImage, String> {
    const SIDE: usize = 1024;
    check_cancel(cancel)?;
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Err("The preview pixels are incomplete.".into());
    }
    if !prompt.has_prompts() {
        return Err("Click the photograph to set a point, path or box.".into());
    }
    let environment = environment()?;
    check_cancel(cancel)?;
    let (rw, rh) = sam_content_size(width, height);
    let rgb = RgbImage::from_raw(
        width,
        height,
        rgba.chunks_exact(4)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
    )
    .ok_or("The preview pixels are incomplete.")?;
    let input = image::imageops::resize(&rgb, rw, rh, image::imageops::FilterType::Triangle);
    let mean = [0.485f32, 0.456, 0.406];
    let std = [0.229f32, 0.224, 0.225];
    let mut tensor = vec![0f32; 3 * SIDE * SIDE];
    for (y, row) in input.rows().enumerate() {
        for (x, pixel) in row.enumerate() {
            for channel in 0..3 {
                tensor[channel * SIDE * SIDE + y * SIDE + x] =
                    (f32::from(pixel.0[channel]) / 255.0 - mean[channel]) / std[channel];
            }
        }
    }
    check_cancel(cancel)?;
    let image_value = ort::value::Tensor::from_array(([1usize, 3, SIDE, SIDE], tensor))
        .map_err(|error| format!("ONNX input: {error}"))?;
    check_cancel(cancel)?;
    let mut encoder_session = ort::session::Session::builder(environment)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .commit_from_file(encoder)
        .map_err(|error| format!("{}: {error}", encoder.display()))?;
    let outputs = encoder_session
        .run(ort::inputs!["image" => image_value])
        .map_err(|error| format!("SAM encoder failed: {error}"))?;
    check_cancel(cancel)?;
    let extract = |outputs: &ort::session::SessionOutputs,
                   name: &str|
     -> Result<(Vec<usize>, Vec<f32>), String> {
        let output = outputs
            .get(name)
            .ok_or_else(|| format!("SAM output {name} is missing."))?;
        let (shape, data) = output
            .try_extract_tensor::<f32>()
            .map_err(|error| format!("SAM output {name}: {error}"))?;
        Ok((
            shape.iter().map(|value| (*value).max(0) as usize).collect(),
            data.to_vec(),
        ))
    };
    let (_, embed) = extract(&outputs, "image_embed")?;
    let (_, high0) = extract(&outputs, "high_res_0")?;
    let (_, high1) = extract(&outputs, "high_res_1")?;
    drop(outputs);

    let mut coords: Vec<f32> = Vec::new();
    let mut labels: Vec<i64> = Vec::new();
    if let Some((a, b)) = prompt
        .box_start
        .zip(prompt.box_end)
        .or_else(|| prompt.auto_box())
    {
        let (x0, x1) = (a[0].min(b[0]) * rw as f32, a[0].max(b[0]) * rw as f32);
        let (y0, y1) = (a[1].min(b[1]) * rh as f32, a[1].max(b[1]) * rh as f32);
        coords.extend_from_slice(&[x0, y0]);
        labels.push(2);
        coords.extend_from_slice(&[x1, y1]);
        labels.push(3);
    }
    for (index, point) in prompt.points.iter().enumerate() {
        coords.extend_from_slice(&[point[0] * rw as f32, point[1] * rh as f32]);
        labels.push(
            prompt
                .labels
                .get(index)
                .map_or(1, |polarity| polarity.label()),
        );
    }
    // A drawn path sends every sampled point with the path's polarity.
    let path_label = prompt.path_polarity.label();
    for point in &prompt.path {
        coords.extend_from_slice(&[point[0] * rw as f32, point[1] * rh as f32]);
        labels.push(path_label);
    }
    let count = labels.len();
    let embed_value = ort::value::Tensor::from_array(([1usize, 256, 64, 64], embed))
        .map_err(|error| format!("SAM input: {error}"))?;
    let high0_value = ort::value::Tensor::from_array(([1usize, 32, 256, 256], high0))
        .map_err(|error| format!("SAM input: {error}"))?;
    let high1_value = ort::value::Tensor::from_array(([1usize, 64, 128, 128], high1))
        .map_err(|error| format!("SAM input: {error}"))?;
    let coords_value = ort::value::Tensor::from_array(([1usize, count, 2], coords))
        .map_err(|error| format!("SAM input: {error}"))?;
    let labels_value = ort::value::Tensor::from_array(([1usize, count], labels))
        .map_err(|error| format!("SAM input: {error}"))?;
    let mut decoder_session = ort::session::Session::builder(environment)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|error| format!("ONNX Runtime: {error}"))?
        .commit_from_file(decoder)
        .map_err(|error| format!("{}: {error}", decoder.display()))?;
    check_cancel(cancel)?;
    let outputs = decoder_session
        .run(ort::inputs![
            "image_embed" => embed_value,
            "high_res_0" => high0_value,
            "high_res_1" => high1_value,
            "point_coords" => coords_value,
            "point_labels" => labels_value
        ])
        .map_err(|error| format!("SAM decoder failed: {error}"))?;
    check_cancel(cancel)?;
    let (mask_dims, logits) = extract(&outputs, "mask_logits")?;
    let (_, iou) = extract(&outputs, "iou")?;
    if mask_dims.len() != 4 || mask_dims[2] == 0 || mask_dims[3] == 0 {
        return Err(format!(
            "SAM returned an unexpected mask shape {mask_dims:?}."
        ));
    }
    let (candidates, out_h, out_w) = (mask_dims[1], mask_dims[2], mask_dims[3]);
    let plane = out_w * out_h;
    let mut best: Option<(f32, usize)> = None;
    for candidate in 0..candidates.min(iou.len()) {
        let start = candidate * plane;
        if start + plane > logits.len() {
            continue;
        }
        let has_positive = logits[start..start + plane]
            .iter()
            .any(|value| *value > 0.0);
        let score = iou[candidate];
        if has_positive && best.is_none_or(|(top, _)| score > top) {
            best = Some((score, candidate));
        }
    }
    let Some((_, candidate)) = best else {
        return Err("SAM found no object at those prompts.".into());
    };
    let start = candidate * plane;
    let content_w = ((rw as f32 / SIDE as f32) * out_w as f32).ceil().max(1.0) as usize;
    let content_h = ((rh as f32 / SIDE as f32) * out_h as f32).ceil().max(1.0) as usize;
    let mut mask = GrayImage::new(out_w as u32, out_h as u32);
    for y in 0..out_h {
        for x in 0..out_w {
            let value = logits[start + y * out_w + x];
            let level = if value > 0.0 { 255 } else { 0 };
            mask.put_pixel(x as u32, y as u32, image::Luma([level]));
        }
    }
    let content = image::imageops::crop_imm(
        &mask,
        0,
        0,
        content_w.min(out_w) as u32,
        content_h.min(out_h) as u32,
    )
    .to_image();
    let target = negs_app::masks::blank_for(width, height);
    Ok(image::imageops::resize(
        &content,
        target.width(),
        target.height(),
        image::imageops::FilterType::Triangle,
    ))
}

/// The graph's own input size, `fallback` where it leaves a dimension open.
fn input_side(session: &ort::session::Session, fallback: u32) -> (u32, u32) {
    let Some(shape) = session
        .inputs()
        .first()
        .and_then(|input| input.dtype().tensor_shape())
    else {
        return (fallback, fallback);
    };
    let dims: &[i64] = shape;
    let pick = |value: i64| {
        u32::try_from(value)
            .ok()
            .filter(|side| *side > 0)
            .unwrap_or(fallback)
    };
    match dims.len() {
        4 => (pick(dims[3]), pick(dims[2])),
        3 => (pick(dims[2]), pick(dims[1])),
        _ => (fallback, fallback),
    }
}

fn threshold(mask: &mut GrayImage, at: u8) {
    for pixel in mask.pixels_mut() {
        pixel.0[0] = if pixel.0[0] >= at { 255 } else { 0 };
    }
}

fn threshold_inverted(mask: &mut GrayImage, at: u8) {
    for pixel in mask.pixels_mut() {
        pixel.0[0] = if pixel.0[0] <= at { 255 } else { 0 };
    }
}

fn band(mask: &mut GrayImage, low: u8, high: u8) {
    for pixel in mask.pixels_mut() {
        pixel.0[0] = if (low..=high).contains(&pixel.0[0]) {
            255
        } else {
            0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use negs_app::masks::PromptState;

    #[test]
    fn cancelled_inference_stops_before_opening_model() {
        let cancel = AtomicBool::new(true);
        let error = infer(
            Path::new("/missing/model.onnx"),
            &[],
            0,
            0,
            MaskSource::Subject,
            &cancel,
        )
        .unwrap_err();
        assert_eq!(error, CANCELLED);
    }

    #[test]
    fn cancelled_sam_stops_before_opening_models() {
        let cancel = AtomicBool::new(true);
        let error = infer_prompted(
            Path::new("/missing/encoder.onnx"),
            Path::new("/missing/decoder.onnx"),
            &[],
            0,
            0,
            &PromptState::default(),
            &cancel,
        )
        .unwrap_err();
        assert_eq!(error, CANCELLED);
    }
}
