//! In-process ONNX inference through `ort` (ONNX Runtime 1.31).
//!
//! One model file, one image in, one mask out: the same contract the python3
//! helper had, so `masks_ai`'s source transforms stay unchanged. The model's
//! own input shape decides the side; a graph that leaves it open gets the
//! provider's side (320 subject, 518 depth).

use std::path::Path;
use std::sync::OnceLock;

use image::{GrayImage, RgbImage};
use negs_app::masks::{MaskSource, Provider};

/// Built once: ONNX Runtime is process-wide, so only the session changes per
/// inference. A failed build is remembered, not retried.
static ENVIRONMENT: OnceLock<Result<ort::Environment, String>> = OnceLock::new();

fn environment() -> Result<&'static ort::Environment, String> {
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
    if source.provider() == Some(Provider::Depth) { 518 } else { 320 }
}

/// Runs `model` over the preview and returns the mask at the preview's size.
pub fn infer(model: &Path, rgba: &[u8], width: u32, height: u32, source: MaskSource) -> Result<GrayImage, String> {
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
    let fallback = side_for(source);
    let (side_w, side_h) = input_side(&session, fallback);

    let rgb = RgbImage::from_raw(width, height, rgba.chunks_exact(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect())
        .ok_or("The preview pixels are incomplete.")?;
    let input = image::imageops::resize(&rgb, side_w, side_h, image::imageops::FilterType::Triangle);
    // ImageNet mean and deviation, as the python3 helper applied them.
    let mean = [0.485f32, 0.456, 0.406];
    let std = [0.229f32, 0.224, 0.225];
    let plane = side_w as usize * side_h as usize;
    let mut tensor = vec![0f32; 3 * plane];
    for (index, pixel) in input.pixels().enumerate() {
        for channel in 0..3 {
            tensor[channel * plane + index] = (f32::from(pixel.0[channel]) / 255.0 - mean[channel]) / std[channel];
        }
    }
    let value = ort::value::Tensor::from_array(([1usize, 3, side_h as usize, side_w as usize], tensor))
        .map_err(|error| format!("ONNX input: {error}"))?;
    let outputs = session.run(ort::inputs![value]).map_err(|error| format!("ONNX inference failed: {error}"))?;
    let Some(output) = outputs.values().next() else {
        return Err("ONNX model returned no output.".into());
    };
    let (shape, data) = output.try_extract_tensor::<f32>().map_err(|error| format!("ONNX output: {error}"))?;
    let dims: Vec<usize> = shape.iter().map(|dimension| *dimension as usize).collect();
    let (out_w, out_h) = match dims.len() {
        4 => (dims[3], dims[2]),
        3 => (dims[2], dims[1]),
        2 => (dims[1], dims[0]),
        _ => return Err(format!("ONNX returned an unexpected shape {dims:?}.")),
    };
    let plane = out_w * out_h;
    if out_w == 0 || out_h == 0 || data.len() < plane {
        return Err(format!("ONNX returned {} values for a {out_w}x{out_h} mask.", data.len()));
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
        let level = if span > 1e-6 { (value - low) / span } else { 0.0 };
        mask.put_pixel(index as u32 % out_w as u32, index as u32 / out_w as u32, image::Luma([(level * 255.0).round().clamp(0.0, 255.0) as u8]));
    }
    let side = side_w.max(side_h);
    let mut mask = image::imageops::resize(&mask, side, side, image::imageops::FilterType::Triangle);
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
    Ok(image::imageops::resize(&mask, target.width(), target.height(), image::imageops::FilterType::Triangle))
}

/// The graph's own input size, `fallback` where it leaves a dimension open.
fn input_side(session: &ort::session::Session, fallback: u32) -> (u32, u32) {
    let Some(shape) = session.inputs().first().and_then(|input| input.dtype().tensor_shape()) else {
        return (fallback, fallback);
    };
    let dims: &[i64] = shape;
    let pick = |value: i64| u32::try_from(value).ok().filter(|side| *side > 0).unwrap_or(fallback);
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
        pixel.0[0] = if (low..=high).contains(&pixel.0[0]) { 255 } else { 0 };
    }
}
