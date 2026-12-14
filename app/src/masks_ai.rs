//! AI selection and depth masks through ONNX Runtime.
//!
//! Models stay out of the repository: the app looks for
//! `mobile_sam_vit_t.onnx` or `u2net.onnx` (subject) and `depth_anything.onnx`
//! under `NEGS_ONNX_MODELS`, `./models`, the app's `models` folder, or
//! `~/.local/share/negs/models`. Inference runs in-process through `ort` off
//! the UI thread (feature `onnx`, on by default); built without it, `python3`
//! and its `onnxruntime` package do the same job. Either way the result comes
//! back as the same gray mask the brush paints.

#[cfg(not(feature = "onnx"))]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(not(feature = "onnx"))]
use std::process::{Command, Stdio};

use image::{GrayImage, RgbImage};
use negs_app::masks::{MaskSource, Provider};

use crate::NegsApp;

#[cfg(not(feature = "onnx"))]
pub const INPUT_SIDE: u32 = 320;
#[cfg(not(feature = "onnx"))]
const SCRIPT: &str = include_str!("../tools/masks_infer.py");

#[derive(Default)]
pub struct AiState {
    pub running: bool,
    pub status: Option<String>,
}

pub fn status_line(app: &NegsApp) -> String {
    if app.masks_ai.running {
        return "ONNX: running…".into();
    }
    if let Some(status) = &app.masks_ai.status {
        return status.clone();
    }
    match (model_path(Provider::Segmentation), model_path(Provider::Depth)) {
        (Some(_), Some(_)) => "ONNX models ready. Sky is estimated in the app.".into(),
        (Some(_), None) => "Subject ready; add depth_anything.onnx for depth.".into(),
        (None, Some(_)) => "Depth ready; add mobile_sam_vit_t.onnx or u2net.onnx for subject.".into(),
        (None, None) => "Add mobile_sam_vit_t.onnx (subject) or depth_anything.onnx (depth) to ~/.local/share/negs/models. Sky needs no model.".into(),
    }
}

/// Sky: estimated from the preview's colour and position, with no model.
pub fn begin_sky(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    if app.masks_ai.running {
        return;
    }
    let Some(picture) = app.model.image.clone() else {
        return;
    };
    let Some(rgb) = picture.rgb() else {
        let _ = app.ask(
            crate::alert::Alert::error("The preview pixels are not available for the sky mask."),
            cx,
        );
        return;
    };
    app.masks_ai.running = true;
    app.masks_ai.status = Some("Finding the sky…".into());
    cx.notify();

    let picture_id = picture.id;
    let task = cx.background_executor().spawn(async move {
        negs_app::sky::detect(&rgb)
    });
    cx.spawn(async move |this, cx| {
        let mask = task.await;
        let _ = this.update(cx, |app, cx| {
            app.masks_ai.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                app.masks_ai.status = Some("The photograph changed before the sky was ready.".into());
                cx.notify();
                return;
            }
            if !mask.pixels().any(|pixel| pixel.0[0] > 0) {
                app.masks_ai.status = Some("No sky found in this photograph.".into());
                cx.notify();
                return;
            }
            let warm = mask.pixels().filter(|pixel| pixel.0[0] > 200).count() * 100 / (mask.width() * mask.height()).max(1) as usize;
            if app.model.add_mask(MaskSource::Sky, &mask).is_some() {
                app.masks_ai.status = Some(format!("Sky added · {warm}% of the frame."));
                app.after_model_update(cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Runs the provider a selection source needs and adds its mask when done.
pub fn begin(app: &mut NegsApp, source: MaskSource, cx: &mut gpui::Context<NegsApp>) {
    if app.masks_ai.running {
        return;
    }
    let Some(provider) = source.provider() else {
        return;
    };
    let Some(model) = model_path(provider) else {
        let name = model_name(provider);
        app.masks_ai.status = Some(format!("{name} not found in the models folder."));
        let detail = format!(
            "Put {name} in ~/.local/share/negs/models, or set NEGS_ONNX_MODELS to its folder."
        );
        let _ = app.ask(
            crate::alert::Alert::note("ONNX model not found", Some(&detail)),
            cx,
        );
        return;
    };
    let Some(picture) = app.model.image.clone() else {
        return;
    };
    let Some(rgba) = picture.with_pixels(|pixels| pixels.to_vec()) else {
        let _ = app.ask(
            crate::alert::Alert::error("The preview pixels are not available for AI selection."),
            cx,
        );
        return;
    };
    app.masks_ai.running = true;
    app.masks_ai.status = Some(format!("ONNX: {}…", source.title()));
    cx.notify();

    let (width, height) = (picture.width, picture.height);
    let picture_id = picture.id;
    let task = cx.background_executor().spawn(async move {
        infer(&model, &rgba, width, height, source)
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.masks_ai.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                app.masks_ai.status = Some("The photograph changed before the mask was ready.".into());
                cx.notify();
                return;
            }
            match result {
                Ok(mask) => {
                    app.masks_ai.status = Some(format!("{} added.", source.title()));
                    let _ = app.model.add_mask(source, &mask);
                    app.after_model_update(cx);
                }
                Err(error) => {
                    app.masks_ai.status = Some(error.clone());
                    let _ = app.ask(crate::alert::Alert::error(&error), cx);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// File names a provider accepts, best first: MobileSAM ViT-T, then u2net.
fn model_names(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Segmentation => &["mobile_sam_vit_t.onnx", "u2net.onnx"],
        Provider::Depth => &["depth_anything.onnx"],
    }
}

fn model_name(provider: Provider) -> &'static str {
    model_names(provider)[0]
}

fn model_path(provider: Provider) -> Option<PathBuf> {
    let folders = model_folders();
    for name in model_names(provider) {
        if let Some(path) = folders.iter().map(|dir| dir.join(name)).find(|path| path.is_file()) {
            return Some(path);
        }
    }
    None
}

fn model_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Ok(dir) = std::env::var("NEGS_ONNX_MODELS") {
        folders.push(PathBuf::from(dir));
    }
    folders.push(PathBuf::from("models"));
    folders.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("models"));
    if let Ok(home) = std::env::var("HOME") {
        folders.push(Path::new(&home).join(".local/share/negs/models"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        folders.push(dir.join("models"));
    }
    folders
}

#[cfg(feature = "onnx")]
fn infer(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    source: MaskSource,
) -> Result<GrayImage, String> {
    crate::masks_onnx::infer(model, rgba, width, height, source)
}

/// Built without `onnx`: `python3` and its `onnxruntime` package do the pass.
#[cfg(not(feature = "onnx"))]
fn infer(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    source: MaskSource,
) -> Result<GrayImage, String> {
    infer_in_python(model, rgba, width, height, source)
}

#[cfg(not(feature = "onnx"))]
fn infer_in_python(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    source: MaskSource,
) -> Result<GrayImage, String> {
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Err("The preview pixels are incomplete.".into());
    }
    let Some(rgb) = RgbImage::from_raw(
        width,
        height,
        rgba.chunks_exact(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect(),
    ) else {
        return Err("The preview pixels are incomplete.".into());
    };
    let side = if source.provider() == Some(Provider::Depth) { 518 } else { INPUT_SIDE };
    let input = image::imageops::resize(
        &rgb,
        side,
        side,
        image::imageops::FilterType::Triangle,
    );
    // Private name: another process cannot swap the file this runs.
    let mut script = crate::temp_file::TempFile::create("masks-infer", "py")
        .map_err(|error| format!("The mask helper could not be written: {error}"))?;
    script
        .write(SCRIPT.as_bytes())
        .map_err(|error| format!("The mask helper could not be written: {error}"))?;
    let kind = match source.provider() {
        Some(Provider::Depth) => "depth",
        _ => "segmentation",
    };
    let mut child = Command::new("python3")
        .arg(script.path())
        .arg("--model")
        .arg(model)
        .arg("--kind")
        .arg(kind)
        .arg("--side")
        .arg(side.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("python3 could not start: {error}"))?;
    child
        .stdin
        .as_mut()
        .ok_or("python3 stdin was not available")?
        .write_all(input.as_raw())
        .map_err(|error| error.to_string())?;
    let output = child.wait_with_output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ONNX inference failed: {}", stderr.lines().last().unwrap_or("no detail")));
    }
    let expected = side as usize * side as usize;
    if output.stdout.len() < expected {
        return Err(format!(
            "ONNX model returned {} bytes, expected {expected}.",
            output.stdout.len()
        ));
    }
    let mut mask = GrayImage::from_raw(side, side, output.stdout[..expected].to_vec())
        .ok_or("ONNX returned an unreadable mask")?;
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

#[cfg(not(feature = "onnx"))]
fn threshold(mask: &mut GrayImage, at: u8) {
    for pixel in mask.pixels_mut() {
        pixel.0[0] = if pixel.0[0] >= at { 255 } else { 0 };
    }
}

#[cfg(not(feature = "onnx"))]
fn threshold_inverted(mask: &mut GrayImage, at: u8) {
    for pixel in mask.pixels_mut() {
        pixel.0[0] = if pixel.0[0] <= at { 255 } else { 0 };
    }
}

#[cfg(not(feature = "onnx"))]
fn band(mask: &mut GrayImage, low: u8, high: u8) {
    for pixel in mask.pixels_mut() {
        pixel.0[0] = if (low..=high).contains(&pixel.0[0]) { 255 } else { 0 };
    }
}
