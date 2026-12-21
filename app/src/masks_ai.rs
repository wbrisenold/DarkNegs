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
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
#[cfg(not(feature = "onnx"))]
use std::process::{Command, Stdio};
use std::sync::Arc;
#[cfg(not(feature = "onnx"))]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(feature = "onnx"))]
use std::time::Duration;

#[cfg(not(feature = "onnx"))]
const MAX_HELPER_STDOUT: u64 = 64 * 1024 * 1024;
#[cfg(not(feature = "onnx"))]
const MAX_HELPER_STDERR: u64 = 16 * 1024;
#[cfg(not(feature = "onnx"))]
const MAX_HELPER_DETAIL_CHARS: usize = 512;

use image::{GrayImage, RgbImage};
use negs_app::masks::{MaskSource, Provider};

use crate::NegsApp;

#[cfg(not(feature = "onnx"))]
pub const INPUT_SIDE: u32 = 320;
#[cfg(not(feature = "onnx"))]
const SCRIPT: &str = include_str!("../tools/masks_infer.py");

/// What to run again after a failed mask inference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskRun {
    Sky,
    Source(MaskSource),
    Sam,
}

#[derive(Default)]
pub struct AiState {
    pub running: bool,
    pub status: Option<String>,
    /// New prompt arrived while SAM ran: run again when it finishes.
    pub pending_sam: bool,
    /// Set while running to stop the helper worker.
    pub cancel: Arc<AtomicBool>,
    /// Failed run that Retry repeats.
    pub retry: Option<MaskRun>,
    /// Missing model: show the AI Models link.
    pub needs_models: bool,
}

const CANCELLED: &str = "Mask inference cancelled.";
#[cfg(not(feature = "onnx"))]
const HELPER_TIMEOUT: Duration = Duration::from_secs(180);

/// Stops a running mask inference worker.
pub fn cancel_running(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    if !app.masks_ai.running {
        return;
    }
    app.masks_ai.cancel.store(true, Ordering::Relaxed);
    app.masks_ai.pending_sam = false;
    app.masks_ai.status = Some("Cancelling mask inference…".into());
    cx.notify();
}

/// Runs the failed mask inference again.
pub fn retry_last(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    if app.masks_ai.running {
        return;
    }
    match app.masks_ai.retry.take() {
        Some(MaskRun::Sky) => begin_sky(app, cx),
        Some(MaskRun::Source(source)) => begin(app, source, cx),
        Some(MaskRun::Sam) => begin_sam(app, cx),
        None => {}
    }
}

/// Opens Settings on the AI Models page.
pub fn open_models(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    app.model.prefs.settings_tab = crate::settings_window::Tab::AiModels.title().into();
    app.model.prefs.save();
    crate::settings_window::open(app, cx);
}

pub fn status_line(app: &NegsApp) -> String {
    if app.masks_ai.running {
        return app
            .masks_ai
            .status
            .clone()
            .unwrap_or_else(|| "ONNX: running…".into());
    }
    if let Some(status) = &app.masks_ai.status {
        return status.clone();
    }
    let sam = sam_paths().is_some();
    match (model_path(Provider::Segmentation), model_path(Provider::Depth)) {
        (Some(_), Some(_)) if sam => "BEN3, SAM 2.1 and depth ready. Sky is estimated in the app.".into(),
        (Some(_), Some(_)) => "BEN3 and depth ready. Sky is estimated in the app.".into(),
        (Some(_), None) if sam => "BEN3 and SAM 2.1 ready; add depth_anything.onnx for depth.".into(),
        (Some(_), None) => "BEN3 ready; add depth_anything.onnx for depth.".into(),
        (None, Some(_)) if sam => "SAM 2.1 and depth ready; add ben3/ben3.onnx for subject and background.".into(),
        (None, Some(_)) => "Depth ready; add ben3/ben3.onnx for subject and background.".into(),
        (None, None) if sam => "SAM 2.1 ready; add ben3/ben3.onnx for subject and background or depth_anything.onnx for depth.".into(),
        (None, None) => "Add ben3/ben3.onnx (subject and background), sam2.1-hiera-tiny (select object) or depth_anything.onnx (depth) to ~/.local/share/negs/models. Sky needs no model.".into(),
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
    app.masks_ai.cancel = Arc::new(AtomicBool::new(false));
    let cancel = app.masks_ai.cancel.clone();
    app.masks_ai.running = true;
    app.masks_ai.retry = None;
    app.masks_ai.needs_models = false;
    app.masks_ai.status = Some("Finding the sky…".into());
    cx.notify();

    let picture_id = picture.id;
    let task = cx
        .background_executor()
        .spawn(async move { negs_app::sky::detect_with_cancel(&rgb, &cancel) });
    cx.spawn(async move |this, cx| {
        let mask = task.await;
        let _ = this.update(cx, |app, cx| {
            app.masks_ai.running = false;
            if app.masks_ai.cancel.load(Ordering::Relaxed) {
                app.masks_ai.status = Some(CANCELLED.into());
                cx.notify();
                return;
            }
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                app.masks_ai.status =
                    Some("The photograph changed before the sky was ready.".into());
                cx.notify();
                return;
            }
            if !mask.pixels().any(|pixel| pixel.0[0] > 0) {
                app.masks_ai.status = Some("No sky found in this photograph.".into());
                cx.notify();
                return;
            }
            let warm = mask.pixels().filter(|pixel| pixel.0[0] > 200).count() * 100
                / (mask.width() * mask.height()).max(1) as usize;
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
    if source == MaskSource::People {
        return begin_people(app, cx);
    }
    let Some(provider) = source.provider() else {
        return;
    };
    let Some(model) = model_path(provider) else {
        let name = model_name(provider);
        app.masks_ai.status = Some(format!("{name} not found in the models folder."));
        app.masks_ai.retry = None;
        app.masks_ai.needs_models = true;
        let detail = format!(
            "Put {name} in ~/.local/share/negs/models, or set NEGS_ONNX_MODELS to its folder. Settings › AI Models can download it."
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
    app.masks_ai.cancel = Arc::new(AtomicBool::new(false));
    let cancel = app.masks_ai.cancel.clone();
    app.masks_ai.running = true;
    app.masks_ai.retry = None;
    app.masks_ai.needs_models = false;
    app.masks_ai.status = Some(format!("ONNX: {}…", source.title()));
    cx.notify();

    let (width, height) = (picture.width, picture.height);
    let picture_id = picture.id;
    let task = cx
        .background_executor()
        .spawn(async move { infer(&model, &rgba, width, height, source, cancel) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.masks_ai.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                app.masks_ai.status =
                    Some("The photograph changed before the mask was ready.".into());
                cx.notify();
                return;
            }
            match result {
                Ok(mask) => {
                    app.masks_ai.status = Some(format!("{} added.", source.title()));
                    app.masks_ai.retry = None;
                    let _ = app.model.add_mask(source, &mask);
                    app.after_model_update(cx);
                }
                Err(error) if error == CANCELLED => {
                    app.masks_ai.status = Some(CANCELLED.into());
                    app.masks_ai.retry = None;
                }
                Err(error) => {
                    app.masks_ai.status = Some(error.clone());
                    app.masks_ai.retry = Some(MaskRun::Source(source));
                    let _ = app.ask(crate::alert::Alert::error(&error), cx);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Builds People mask from Buffalo SCRFD face boxes.
fn begin_people(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    let Some(model) = buffalo_detector_path() else {
        app.masks_ai.status = Some("InsightFace Buffalo-L detector not installed.".into());
        app.masks_ai.needs_models = true;
        let _ = app.ask(
            crate::alert::Alert::note(
                "Buffalo model not found",
                Some("Download InsightFace Buffalo-L from Settings › AI Models."),
            ),
            cx,
        );
        return;
    };
    let Some(picture) = app.model.image.clone() else {
        return;
    };
    let Some(rgba) = picture.with_pixels(|pixels| pixels.to_vec()) else {
        return;
    };
    app.masks_ai.cancel = Arc::new(AtomicBool::new(false));
    let cancel = app.masks_ai.cancel.clone();
    app.masks_ai.running = true;
    app.masks_ai.status = Some("Buffalo: finding people…".into());
    let picture_id = picture.id;
    let (width, height) = (picture.width, picture.height);
    let task = cx
        .background_executor()
        .spawn(async move { infer_people(&model, &rgba, width, height, cancel) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.masks_ai.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                return;
            }
            match result {
                Ok(mask) => {
                    let _ = app.model.add_mask(MaskSource::People, &mask);
                    app.masks_ai.status = Some("People mask added with Buffalo.".into());
                    app.after_model_update(cx);
                }
                Err(error) => {
                    app.masks_ai.status = Some(error);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Save prompt and candidate before a tool edit, for the tool's Undo.
pub fn snapshot_prompt(app: &mut NegsApp) {
    app.mask_tool_undo
        .push((app.mask_prompt.clone(), app.mask_candidate.clone()));
    if app.mask_tool_undo.len() > 64 {
        app.mask_tool_undo.remove(0);
    }
    app.mask_tool_redo.clear();
}

/// Undo one prompt or candidate step.
pub fn undo_prompt(app: &mut NegsApp) {
    let Some((prompt, candidate)) = app.mask_tool_undo.pop() else {
        return;
    };
    let current = (app.mask_prompt.clone(), app.mask_candidate.clone());
    app.mask_tool_redo.push(current);
    app.mask_prompt = prompt;
    app.mask_candidate = candidate;
    app.mask_candidate_revision = app.mask_candidate_revision.wrapping_add(1);
    app.masks_ai.status = Some("Prompt undone.".into());
}

/// Redo one undone prompt or candidate step.
pub fn redo_prompt(app: &mut NegsApp) {
    let Some((prompt, candidate)) = app.mask_tool_redo.pop() else {
        return;
    };
    let current = (app.mask_prompt.clone(), app.mask_candidate.clone());
    app.mask_tool_undo.push(current);
    app.mask_prompt = prompt;
    app.mask_candidate = candidate;
    app.mask_candidate_revision = app.mask_candidate_revision.wrapping_add(1);
    app.masks_ai.status = Some("Prompt redone.".into());
}

/// Confirm: adds the candidate mask as one undo step.
pub fn confirm_candidate(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    let Some(mask) = app.mask_candidate.clone() else {
        return;
    };
    if app.mask_candidate_source.is_some() && app.mask_candidate_source != app.model.source {
        app.masks_ai.status = Some("The photograph changed; run Select object again.".into());
        cx.notify();
        return;
    }
    if app.model.add_mask(MaskSource::Other, &mask).is_some() {
        app.mask_prompt.clear();
        app.mask_candidate = None;
        app.mask_candidate_source = None;
        app.mask_tool_undo.clear();
        app.mask_tool_redo.clear();
        app.mask_candidate_revision = app.mask_candidate_revision.wrapping_add(1);
        app.masks_ai.status = Some("Object added.".into());
        app.after_model_update(cx);
    }
    cx.notify();
}

/// Runs SAM 2.1 with the Masks tab's point, path or box prompts and shows the
/// object as a candidate mask; Confirm adds it as a mask layer.
pub fn begin_sam(app: &mut NegsApp, cx: &mut gpui::Context<NegsApp>) {
    if app.masks_ai.running {
        app.masks_ai.pending_sam = true;
        return;
    }
    if !app.mask_prompt.has_prompts() {
        app.masks_ai.status = Some("Click the photograph to add a point, path or box.".into());
        cx.notify();
        return;
    }
    app.masks_ai.pending_sam = false;
    let Some((encoder, decoder)) = sam_paths() else {
        app.masks_ai.status = Some("SAM 2.1 not found in the models folder.".into());
        app.masks_ai.retry = None;
        app.masks_ai.needs_models = true;
        let detail = "Put encoder.onnx and decoder.onnx in ~/.local/share/negs/models/sam2.1-hiera-tiny, or set NEGS_ONNX_MODELS to its folder. Settings › AI Models can download them.";
        let _ = app.ask(
            crate::alert::Alert::note("SAM 2.1 model not found", Some(detail)),
            cx,
        );
        return;
    };
    let Some(picture) = app.model.image.clone() else {
        return;
    };
    let Some(rgba) = picture.with_pixels(|pixels| pixels.to_vec()) else {
        let _ = app.ask(
            crate::alert::Alert::error(
                "The preview pixels are not available for object selection.",
            ),
            cx,
        );
        return;
    };
    let prompt = app.mask_prompt.clone();
    app.masks_ai.cancel = Arc::new(AtomicBool::new(false));
    let cancel = app.masks_ai.cancel.clone();
    app.masks_ai.running = true;
    app.masks_ai.retry = None;
    app.masks_ai.needs_models = false;
    app.masks_ai.status = Some("SAM 2.1: finding the object…".into());
    cx.notify();

    let (width, height) = (picture.width, picture.height);
    let picture_id = picture.id;
    let task_prompt = prompt.clone();
    let task = cx.background_executor().spawn(async move {
        infer_sam(
            &encoder,
            &decoder,
            &rgba,
            width,
            height,
            &task_prompt,
            cancel,
        )
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.masks_ai.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                app.masks_ai.status =
                    Some("The photograph changed before the object was ready.".into());
                cx.notify();
                return;
            }
            let stale = app.mask_prompt != prompt;
            match result {
                Ok(mask) if !stale => {
                    app.mask_candidate = Some(mask);
                    app.mask_candidate_source = app.model.source.clone();
                    app.mask_candidate_revision = app.mask_candidate_revision.wrapping_add(1);
                    app.masks_ai.status = Some("Object ready. Press Confirm to add it.".into());
                    app.masks_ai.retry = None;
                }
                Ok(_) => {}
                Err(error) if !stale && error == CANCELLED => {
                    app.masks_ai.status = Some(CANCELLED.into());
                    app.masks_ai.retry = None;
                }
                Err(error) if !stale => {
                    app.masks_ai.status = Some(error.clone());
                    app.masks_ai.retry = Some(MaskRun::Sam);
                    let _ = app.ask(crate::alert::Alert::error(&error), cx);
                }
                Err(_) => {}
            }
            if app.masks_ai.pending_sam && app.mask_prompt.has_prompts() {
                app.masks_ai.running = false;
                begin_sam(app, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

fn sam_paths() -> Option<(PathBuf, PathBuf)> {
    for folder in model_folders() {
        let encoder = folder.join("sam2.1-hiera-tiny/encoder.onnx");
        let decoder = folder.join("sam2.1-hiera-tiny/decoder.onnx");
        if encoder.is_file() && decoder.is_file() {
            return Some((encoder, decoder));
        }
    }
    None
}

#[cfg(feature = "onnx")]
fn infer_sam(
    encoder: &Path,
    decoder: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    prompt: &negs_app::masks::PromptState,
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    crate::masks_onnx::infer_prompted(encoder, decoder, rgba, width, height, prompt, &cancel)
}

#[cfg(not(feature = "onnx"))]
fn infer_sam(
    encoder: &Path,
    decoder: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    prompt: &negs_app::masks::PromptState,
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    infer_sam_in_python(encoder, decoder, rgba, width, height, prompt, cancel)
}

#[cfg(not(feature = "onnx"))]
fn infer_sam_in_python(
    encoder: &Path,
    decoder: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    prompt: &negs_app::masks::PromptState,
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Err("The preview pixels are incomplete.".into());
    }
    let rgb = RgbImage::from_raw(
        width,
        height,
        rgba.chunks_exact(4)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
    )
    .ok_or("The preview pixels are incomplete.")?;
    let long = width.max(height);
    let scale = 1024.0 / long as f64;
    let rw = ((width as f64 * scale).round() as u32).max(1);
    let rh = ((height as f64 * scale).round() as u32).max(1);
    let input = image::imageops::resize(&rgb, rw, rh, image::imageops::FilterType::Triangle);
    let mut points: Vec<serde_json::Value> = prompt
        .points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            serde_json::json!([
                point[0] * rw as f32,
                point[1] * rh as f32,
                prompt
                    .labels
                    .get(index)
                    .map_or(1, |polarity| polarity.label())
            ])
        })
        .collect();
    let path_label = prompt.path_polarity.label();
    for point in &prompt.path {
        points.push(serde_json::json!([
            point[0] * rw as f32,
            point[1] * rh as f32,
            path_label
        ]));
    }
    let payload = serde_json::json!({
        "points": points,
        "box": prompt.box_start.zip(prompt.box_end).or_else(|| prompt.auto_box()).map(|(a, b)| [
            [a[0] * rw as f32, a[1] * rh as f32],
            [b[0] * rw as f32, b[1] * rh as f32]
        ]),
    });
    let target = negs_app::masks::blank_for(width, height);
    let mut script = crate::temp_file::TempFile::create("masks-infer", "py")
        .map_err(|error| format!("The mask helper could not be written: {error}"))?;
    script
        .write(SCRIPT.as_bytes())
        .map_err(|error| format!("The mask helper could not be written: {error}"))?;
    let script_path = script.path().to_path_buf();
    let encoder = encoder.to_path_buf();
    let decoder = decoder.to_path_buf();
    let (out_w, out_h) = (target.width().to_string(), target.height().to_string());
    let prompts = payload.to_string();
    let command = move || {
        let mut cmd = Command::new("python3");
        cmd.arg(&script_path)
            .arg("--kind")
            .arg("sam")
            .arg("--encoder")
            .arg(&encoder)
            .arg("--decoder")
            .arg(&decoder)
            .arg("--width")
            .arg(rw.to_string())
            .arg("--height")
            .arg(rh.to_string())
            .arg("--out-width")
            .arg(&out_w)
            .arg("--out-height")
            .arg(&out_h)
            .arg("--prompts")
            .arg(&prompts);
        cmd
    };
    let output = run_helper_with_retry(command, input.as_raw(), HELPER_TIMEOUT, &cancel)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "SAM inference failed: {}",
            stderr.lines().last().unwrap_or("no detail")
        ));
    }
    let expected = target.width() as usize * target.height() as usize;
    if output.stdout.len() < expected {
        return Err(format!(
            "SAM returned {} bytes, expected {expected}.",
            output.stdout.len()
        ));
    }
    GrayImage::from_raw(
        target.width(),
        target.height(),
        output.stdout[..expected].to_vec(),
    )
    .ok_or_else(|| "SAM returned an unreadable mask".into())
}

/// File names a provider accepts, best first: BEN3 matte, then MobileSAM
/// ViT-T, then u2net.
fn model_names(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Segmentation => &["ben3/ben3.onnx", "mobile_sam_vit_t.onnx", "u2net.onnx"],
        Provider::Depth => &["depth_anything.onnx"],
    }
}

fn model_name(provider: Provider) -> &'static str {
    model_names(provider)[0]
}

fn model_path(provider: Provider) -> Option<PathBuf> {
    let folders = model_folders();
    for name in model_names(provider) {
        if let Some(path) = folders
            .iter()
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
        {
            return Some(path);
        }
    }
    None
}

fn buffalo_detector_path() -> Option<PathBuf> {
    model_folders()
        .into_iter()
        .map(|dir| dir.join("cull/insightface/det_10g.onnx"))
        .find(|path| path.is_file())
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
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    crate::masks_onnx::infer(model, rgba, width, height, source, &cancel)
}

#[cfg(feature = "onnx")]
fn infer_people(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    crate::masks_onnx::infer_buffalo_people(model, rgba, width, height, &cancel)
}

#[cfg(not(feature = "onnx"))]
fn infer_people(
    _model: &Path,
    _rgba: &[u8],
    _width: u32,
    _height: u32,
    _cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    Err("Buffalo People masks require the ONNX build of Negs.".into())
}

/// Built without `onnx`: `python3` and its `onnxruntime` package do the pass.
#[cfg(not(feature = "onnx"))]
fn infer(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    source: MaskSource,
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    infer_in_python(model, rgba, width, height, source, cancel)
}

#[cfg(not(feature = "onnx"))]
fn infer_in_python(
    model: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
    source: MaskSource,
    cancel: Arc<AtomicBool>,
) -> Result<GrayImage, String> {
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Err("The preview pixels are incomplete.".into());
    }
    let Some(rgb) = RgbImage::from_raw(
        width,
        height,
        rgba.chunks_exact(4)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
    ) else {
        return Err("The preview pixels are incomplete.".into());
    };
    let side = if source.provider() == Some(Provider::Depth) {
        518
    } else {
        INPUT_SIDE
    };
    let input = image::imageops::resize(&rgb, side, side, image::imageops::FilterType::Triangle);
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
    let script_path = script.path().to_path_buf();
    let model = model.to_path_buf();
    let side_arg = side.to_string();
    let command = move || {
        let mut cmd = Command::new("python3");
        cmd.arg(&script_path)
            .arg("--model")
            .arg(&model)
            .arg("--kind")
            .arg(kind)
            .arg("--side")
            .arg(&side_arg);
        cmd
    };
    let output = run_helper_with_retry(command, input.as_raw(), HELPER_TIMEOUT, &cancel)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "ONNX inference failed: {}",
            stderr.lines().last().unwrap_or("no detail")
        ));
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
#[derive(Debug)]
struct HelperOutput {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

#[cfg(not(feature = "onnx"))]
struct HelperFailure {
    message: String,
    retryable: bool,
}

/// Runs the helper once: writes input on a thread, polls exit, kills on cancel or timeout.
#[cfg(not(feature = "onnx"))]
fn run_helper_once(
    mut command: Command,
    input: &[u8],
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<HelperOutput, HelperFailure> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| HelperFailure {
            message: format!("python3 could not start: {error}"),
            retryable: false,
        })?;
    let mut stdin = child.stdin.take();
    let mut stdout = child.stdout.take().ok_or_else(|| HelperFailure {
        message: "python3 stdout was not available.".into(),
        retryable: false,
    })?;
    let mut stderr = child.stderr.take().ok_or_else(|| HelperFailure {
        message: "python3 stderr was not available.".into(),
        retryable: false,
    })?;
    let payload = input.to_vec();
    let write_error = Arc::new(Mutex::new(None::<std::io::Error>));
    let writer_slot = write_error.clone();
    let writer = std::thread::spawn(move || {
        if let Some(stdin) = stdin.as_mut()
            && let Err(error) = stdin.write_all(&payload)
            && let Ok(mut slot) = writer_slot.lock()
        {
            *slot = Some(error);
        }
    });
    let stdout_thread = std::thread::spawn(move || {
        read_capped(&mut stdout, MAX_HELPER_STDOUT)
    });
    let stderr_thread = std::thread::spawn(move || {
        read_capped(&mut stderr, MAX_HELPER_STDERR)
    });
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(HelperFailure {
                        message: CANCELLED.into(),
                        retryable: false,
                    });
                }
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(HelperFailure {
                        message: format!(
                            "Mask inference timed out after {} seconds.",
                            timeout.as_secs()
                        ),
                        retryable: false,
                    });
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(error) => {
                let _ = child.kill();
                return Err(HelperFailure {
                    message: format!("Mask inference worker failed: {error}"),
                    retryable: true,
                });
            }
        }
    };
    let _ = writer.join();
    let stdout = match stdout_thread.join().unwrap_or_else(|_| {
        Err(std::io::Error::other("stdout reader panicked"))
    }) {
        Ok(stdout) => stdout,
        Err(error) => return Err(HelperFailure {
            message: format!("Mask inference stdout exceeded limit or could not be read: {error}"),
            retryable: false,
        }),
    };
    let stderr = match stderr_thread.join().unwrap_or_else(|_| {
        Err(std::io::Error::other("stderr reader panicked"))
    }) {
        Ok(stderr) => stderr,
        Err(error) => return Err(HelperFailure {
            message: format!("Mask inference stderr exceeded limit or could not be read: {error}"),
            retryable: false,
        }),
    };
    let write_error = write_error.lock().ok().and_then(|mut slot| slot.take());
    let text = String::from_utf8_lossy(&stderr);
    let detail = text
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(sanitize_helper_detail)
        .unwrap_or_default();
    if !status.success() {
        let mut message = String::from("Mask inference worker exited");
        if let Some(code) = status.code() {
            message.push_str(&format!(" with code {code}"));
        }
        if detail.is_empty() {
            message.push_str(" before writing a reason");
        } else {
            message.push_str(&format!(": {detail}"));
        }
        let broken_pipe = write_error
            .as_ref()
            .is_some_and(|error| error.kind() == std::io::ErrorKind::BrokenPipe);
        if broken_pipe {
            message.push_str(" (broken pipe: worker stopped before reading the image)");
        }
        if detail.is_empty() && !broken_pipe {
            message.push_str(". Check that python3 has onnxruntime installed.");
        } else if detail.contains("ModuleNotFoundError") {
            message.push_str(". Install python3 onnxruntime (python3 -m pip install onnxruntime) or build with the onnx feature.");
        }
        return Err(HelperFailure {
            message,
            retryable: broken_pipe,
        });
    }
    Ok(HelperOutput {
        status,
        stdout,
        stderr,
    })
}

#[cfg(not(feature = "onnx"))]
fn read_capped(reader: &mut impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    reader.take(limit + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return Err(std::io::Error::other("output limit exceeded"));
    }
    Ok(buf)
}

#[cfg(not(feature = "onnx"))]
fn sanitize_helper_detail(detail: &str) -> String {
    detail
        .trim()
        .chars()
        .take(MAX_HELPER_DETAIL_CHARS)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

/// Runs the helper, retrying once after a broken pipe or lost worker.
#[cfg(not(feature = "onnx"))]
fn run_helper_with_retry(
    command: impl Fn() -> Command,
    input: &[u8],
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<HelperOutput, String> {
    let mut attempt = 0;
    loop {
        match run_helper_once(command(), input, timeout, cancel) {
            Ok(output) => return Ok(output),
            Err(failure) if failure.retryable && attempt == 0 => attempt += 1,
            Err(failure) => return Err(failure.message),
        }
    }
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
        pixel.0[0] = if (low..=high).contains(&pixel.0[0]) {
            255
        } else {
            0
        };
    }
}

#[cfg(all(test, not(feature = "onnx")))]
mod tests {
    use super::*;

    #[test]
    fn helper_detail_is_bounded_and_has_no_control_characters() {
        let detail = sanitize_helper_detail("bad\u{1b}[31m\nmessage");
        assert_eq!(detail, "bad [31m message");

        let long = "x".repeat(MAX_HELPER_DETAIL_CHARS + 1);
        assert_eq!(sanitize_helper_detail(&long).chars().count(), MAX_HELPER_DETAIL_CHARS);
    }

    #[test]
    fn helper_output_reader_rejects_over_limit_output() {
        let mut input = &b"12345"[..];
        let error = read_capped(&mut input, 4).unwrap_err();
        assert_eq!(error.to_string(), "output limit exceeded");
    }

    #[test]
    fn a_worker_that_exits_early_reports_its_stderr() {
        let command = || {
            let mut cmd = Command::new("sh");
            cmd.arg("-c").arg("printf 'boom\\n' >&2; exit 3");
            cmd
        };
        let cancel = AtomicBool::new(false);
        let error =
            run_helper_with_retry(command, b"pixels", Duration::from_secs(5), &cancel).unwrap_err();
        assert!(error.contains("boom"), "{error}");
        assert!(error.contains("code 3"), "{error}");
    }

    #[test]
    fn a_cancelled_worker_stops_and_says_so() {
        let command = || {
            let mut cmd = Command::new("sh");
            cmd.arg("-c").arg("exec sleep 5");
            cmd
        };
        let cancel = AtomicBool::new(true);
        let error =
            run_helper_with_retry(command, b"", Duration::from_secs(5), &cancel).unwrap_err();
        assert_eq!(error, CANCELLED);
    }

    #[test]
    fn a_timed_out_worker_is_killed_and_reports_timeout() {
        let command = || {
            let mut cmd = Command::new("sh");
            cmd.arg("-c").arg("exec sleep 5");
            cmd
        };
        let cancel = AtomicBool::new(false);
        let started = std::time::Instant::now();
        let error =
            run_helper_with_retry(command, b"", Duration::from_secs(1), &cancel).unwrap_err();
        assert!(error.contains("timed out after 1 seconds"), "{error}");
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "timeout did not stop worker"
        );
    }

    #[test]
    fn a_broken_pipe_worker_is_retried_once_and_then_runs() {
        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = attempts.clone();
        let command = move || {
            let attempt = counter.fetch_add(1, Ordering::SeqCst);
            let mut cmd = Command::new("sh");
            if attempt == 0 {
                // Close stdin before reading so the writer sees a broken pipe.
                cmd.arg("-c").arg("exec 0<&-; exit 1");
            } else {
                cmd.arg("-c").arg("cat >/dev/null; exit 0");
            }
            cmd
        };
        let cancel = AtomicBool::new(false);
        let input = vec![0u8; 4 * 1024 * 1024];
        let output =
            run_helper_with_retry(command, &input, Duration::from_secs(5), &cancel).unwrap();
        assert!(output.status.success());
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
    }
}
