//! Rerun an erase fill at export size.
//!
//! The preview patch is cut from the engine's 2048 px preview, so an export
//! that upscales it softens a small object. The strokes are stored with the
//! layer instead: render the uncropped source at full size, replay them
//! through the optional engine, and cut a full-size patch for the final
//! export. The export fails with the setup message without the engine; it
//! never falls back to a soft patch in silence.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use crate::engine::{self, ExportHandle, ExportRequest};
use crate::masks::{self, EraseStroke};
use crate::retouch_engine::{RetouchEngine, engine_binary};

/// Removes the scratch files on success, on failure and on cancel.
struct Scratch(Vec<PathBuf>);

impl Drop for Scratch {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Returns params with full-size erase patches, or `None` when no layer has
/// strokes. The engine stays open for the caller's next photograph.
pub fn rerun(
    request: &ExportRequest,
    color_space: &str,
    handle: &ExportHandle,
    engine: &mut Option<RetouchEngine>,
) -> Result<Option<Value>> {
    let layers = masks::erase_stroke_layers(&request.params);
    if layers.is_empty() {
        return Ok(None);
    }
    let binary = engine_binary().ok_or_else(|| {
        anyhow!(
            "Erase needs Retouch installed to rerun the fill at export size. \
             Set it up in the Retouch tab, then export again."
        )
    })?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let base_path = request.scratch.join(format!(".erase-base-{}-{now}.tif", std::process::id()));
    let filled_path = request.scratch.join(format!(".erase-filled-{}-{now}.tif", std::process::id()));
    let _scratch = Scratch(vec![
        base_path.clone(),
        filled_path.clone(),
        sidecar(&base_path),
        sidecar(&filled_path),
    ]);

    let mut base_params = request.params.clone();
    clear_erase_patches(&mut base_params, &layers);
    let base = base_request(request, base_params, base_path.clone(), color_space);
    engine::run_export(&base, handle)?;
    if handle.cancelled() {
        return Err(anyhow::Error::new(engine::Cancelled));
    }

    if engine.is_none() {
        *engine = Some(RetouchEngine::start(&binary)?);
    }
    let Some(engine) = engine.as_mut() else {
        return Err(anyhow::anyhow!("the retouch engine did not start"));
    };
    engine.open(&base_path)?;
    for (_, strokes) in &layers {
        for stroke in strokes {
            if handle.cancelled() {
                return Err(anyhow::Error::new(engine::Cancelled));
            }
            engine.remove(&stroke.points, stroke.radius, json!({}))?;
        }
    }
    if handle.cancelled() {
        return Err(anyhow::Error::new(engine::Cancelled));
    }
    engine.export(&filled_path, json!({}))?;

    let filled = image::open(&filled_path)
        .map_err(|error| anyhow!("The full-size erase image could not be read: {error}"))?
        .to_rgb8();
    let mut params = request.params.clone();
    let Some(array) = params
        .get_mut("post")
        .and_then(|post| post.get_mut("background_masks"))
        .and_then(Value::as_array_mut)
    else {
        return Ok(None);
    };
    for (index, strokes) in &layers {
        let Some(layer) = array.get_mut(*index).and_then(Value::as_object_mut) else { continue };
        let Some(area) = masks::stroke_box(strokes, filled.width(), filled.height()) else {
            return Err(anyhow!("An erase stroke lies outside the photograph."));
        };
        let Some((png, bounds, space)) = masks::patch_from_area(&filled, area, color_space) else {
            return Err(anyhow!("The full-size erase patch could not be made."));
        };
        layer.insert("inpaint_patch_png_base64".into(), Value::String(png));
        layer.insert("inpaint_bounds".into(), json!(bounds));
        layer.insert("inpaint_color_space".into(), Value::String(space));
    }
    Ok(Some(params))
}

/// The base frame is the unframed source: the post stage runs on the
/// uncropped source and the export crops after it. The mask and its strokes
/// are source fractions, so a cropped base would move the fill.
fn base_request(
    request: &ExportRequest,
    params: Value,
    destination: PathBuf,
    color_space: &str,
) -> ExportRequest {
    // Strokes are source fractions: the temporary render must not turn or
    // flip the frame before they are replayed.
    let mut params = params;
    crate::json::set(&mut params, "io.rotate_cw", json!(0));
    crate::json::set(&mut params, crate::state::FLIP, Value::Bool(false));
    ExportRequest {
        executable: request.executable.clone(),
        engine: request.engine,
        data: request.data.clone(),
        scratch: request.scratch.clone(),
        source: request.source.clone(),
        destination,
        film: request.film.clone(),
        paper: request.paper.clone(),
        params,
        scan_film: request.scan_film,
        crop: None,
        border: None,
        size_arguments: Vec::new(),
        save_arguments: vec![
            "--bit-depth".into(),
            "16".into(),
            "--color-space".into(),
            color_space.into(),
        ],
        tiled: request.tiled,
    }
}

fn sidecar(path: &std::path::Path) -> PathBuf {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!("{name}.retouch.json"))
}

/// Drop the preview patch and this layer's own grade from the base pass: the
/// fill reads ungraded pixels, then the final render applies the grade once.
fn clear_erase_patches(params: &mut Value, layers: &[(usize, Vec<EraseStroke>)]) {
    let Some(array) = params
        .get_mut("post")
        .and_then(|post| post.get_mut("background_masks"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for (index, _) in layers {
        let Some(layer) = array.get_mut(*index).and_then(Value::as_object_mut) else { continue };
        layer.insert("inpaint_patch_png_base64".into(), Value::String(String::new()));
        layer.insert("inpaint_bounds".into(), json!([0.0, 0.0, 0.0, 0.0]));
        layer.insert("inpaint_color_space".into(), Value::String(String::new()));
        layer.insert("exposure_ev".into(), json!(0.0));
        layer.insert("temperature".into(), json!(0.0));
        layer.insert("tint".into(), json!(0.0));
        layer.insert("saturation".into(), json!(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Value {
        json!({
            "post": { "background_masks": [
                { "id": "one", "erase_strokes": [{ "points": [[0.5, 0.5]], "radius": 0.02 }], "exposure_ev": 1.0 },
                { "id": "two", "exposure_ev": 0.0 },
            ] }
        })
    }

    #[test]
    fn only_layers_with_strokes_rerun() {
        let layers = masks::erase_stroke_layers(&params());
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].0, 0);
        assert_eq!(layers[0].1[0].radius, 0.02);
    }

    #[test]
    fn the_base_keeps_the_uncropped_source_frame() {
        let request = ExportRequest {
            executable: PathBuf::from("exporter"),
            engine: crate::engine::ExportEngine::Fast,
            data: PathBuf::from("data"),
            scratch: PathBuf::from("scratch"),
            source: PathBuf::from("photo.dng"),
            destination: PathBuf::from("out.tif"),
            film: "portra".into(),
            paper: "none".into(),
            params: json!({}),
            scan_film: false,
            crop: Some(crate::crop::CropSettings::default()),
            border: None,
            size_arguments: vec!["--long-edge".into(), "2000".into()],
            save_arguments: vec![],
            tiled: false,
        };
        let base = base_request(&request, json!({"io": {"rotate_cw": 1, "flip": true}}), PathBuf::from("base.tif"), "Display P3");
        assert_eq!(base.params["io"]["rotate_cw"], 0.0);
        assert_eq!(base.params["io"]["flip"], false);
        assert!(base.crop.is_none(), "post runs on the uncropped source");
        assert!(base.border.is_none());
        assert!(base.size_arguments.is_empty());
        assert!(base.save_arguments.iter().any(|arg| arg.as_str() == "16"));
        assert!(base.save_arguments.iter().any(|arg| arg.as_str() == "Display P3"));
    }

    #[test]
    fn the_base_drops_the_patch_and_the_grade() {
        let mut params = params();
        let layers = masks::erase_stroke_layers(&params);
        clear_erase_patches(&mut params, &layers);
        let layer = &params["post"]["background_masks"][0];
        assert_eq!(layer["inpaint_patch_png_base64"], "");
        assert_eq!(layer["inpaint_bounds"], json!([0.0, 0.0, 0.0, 0.0]));
        assert_eq!(layer["exposure_ev"], 0.0);
        assert_eq!(params["post"]["background_masks"][1]["id"], "two");
    }
}
