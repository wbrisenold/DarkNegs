//! What a batch must know before it starts: a saved look that cannot run,
//! or a background mask whose PNG cannot be read. Reading only: no file is
//! written and no export starts until the user chooses in the alert.

use std::path::PathBuf;

use base64::Engine as _;
use negs_app::batch::{Item, Status};
use serde_json::Value;

/// One photograph that cannot export as saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub photo: PathBuf,
    pub variant: Option<String>,
    pub title: String,
    pub reason: String,
}

/// Every problem in `items`, one entry per photograph and reason.
pub fn problems(items: &[Item]) -> Vec<Problem> {
    let missing_look = crate::referent_lut::missing_note();
    let mut out = Vec::new();
    for item in items {
        // A failed item kept the open photograph's state: never read it.
        if item.status == Status::Failed {
            let reason = item.reason.clone().unwrap_or_else(|| "This photograph cannot be exported as saved.".into());
            out.push(problem(item, reason));
            continue;
        }
        if let Some(reason) = look_problem(&item.state.params, missing_look.as_deref()) {
            out.push(problem(item, reason));
        }
        for reason in mask_problems(&item.state.params) {
            out.push(problem(item, reason));
        }
    }
    out
}

fn problem(item: &Item, reason: String) -> Problem {
    Problem { photo: item.photo.clone(), variant: item.variant.clone(), title: item.title.clone(), reason }
}

/// The chosen look names the Referent LUT, and this machine does not have it.
/// Other looks, and the default tone, need no LUT.
fn look_problem(params: &Value, missing: Option<&str>) -> Option<String> {
    let note = missing?;
    let look = params.get("io").and_then(|io| io.get("render_look")).map(negs_app::json::string).unwrap_or("");
    (look == "referent_agx").then(|| note.to_string())
}

/// The engine's own check (`PostParams::unreadable_mask_reason`): a layer that
/// repaints the frame, paints something, and whose mask or repair PNG cannot
/// be read.
fn mask_problems(params: &Value) -> Vec<String> {
    let Some(post) = params.get("post") else { return Vec::new() };
    let layers = post.get("background_masks").and_then(Value::as_array);
    let mut out = Vec::new();
    // Pre-layer sidecars use one mask; the engine reads it only when the
    // layer list is empty or absent.
    if layers.map_or(true, Vec::is_empty) {
        let mask = text(post, "background_mask_png_base64");
        let active = ["background_exposure_ev", "background_temperature", "background_tint", "background_saturation"]
            .iter()
            .any(|key| post.get(*key).and_then(Value::as_f64).unwrap_or(0.0) != 0.0);
        if active && !mask.is_empty() && !reads_png(mask, false) {
            out.push("Mask layer 1 could not be read.".into());
        }
    }
    for (index, layer) in layers.into_iter().flatten().enumerate() {
        let mask = text(layer, "mask_png_base64");
        let patch = text(layer, "inpaint_patch_png_base64");
        if mask.is_empty() || !repaints(layer) {
            continue;
        }
        if reads_png(mask, false) && (patch.is_empty() || reads_png(patch, true)) {
            continue;
        }
        let id = text(layer, "id").trim();
        let name = if id.is_empty() { (index + 1).to_string() } else { id.to_string() };
        out.push(format!("Mask layer {name} could not be read."));
    }
    out
}

fn repaints(layer: &Value) -> bool {
    ["exposure_ev", "temperature", "tint", "saturation"]
        .iter()
        .any(|key| layer.get(*key).and_then(Value::as_f64).unwrap_or(0.0) != 0.0)
        || !text(layer, "inpaint_patch_png_base64").is_empty()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn reads_png(encoded: &str, colour: bool) -> bool {
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
        return false;
    };
    let Ok(image) = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png) else {
        return false;
    };
    if colour {
        let patch = image.to_rgb8();
        patch.width() > 0 && patch.height() > 0
    } else {
        let mask = image.to_luma8();
        mask.width() > 0 && mask.height() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_referent_look_is_a_problem_only_when_its_lut_is_missing() {
        let referent = json!({ "io": { "render_look": "referent_agx" } });
        let note = "Referent LUT missing: Referent_LogC3_to_Rec709.cube. Set NEGS_REFERENT_LUT.";
        assert!(look_problem(&referent, None).is_none());
        assert_eq!(look_problem(&referent, Some(note)).as_deref(), Some(note));
        assert!(look_problem(&json!({ "io": { "render_look": "blender_agx_base" } }), Some(note)).is_none());
        assert!(look_problem(&json!({ "io": { "render_look": "none" } }), Some(note)).is_none());
    }

    #[test]
    fn an_unreadable_mask_layer_names_itself() {
        let params = json!({ "post": { "background_masks": [
            { "id": "sky", "mask_png_base64": "not a png", "exposure_ev": 1.0 }
        ] } });
        assert_eq!(mask_problems(&params), vec!["Mask layer sky could not be read."]);
    }

    #[test]
    fn a_quiet_or_readable_mask_is_not_a_problem() {
        let quiet = json!({ "post": { "background_masks": [
            { "id": "sky", "mask_png_base64": "not a png", "exposure_ev": 0.0 },
            { "id": "empty", "mask_png_base64": "", "exposure_ev": 1.0 }
        ] } });
        assert!(mask_problems(&quiet).is_empty());
        let readable = json!({ "post": { "background_masks": [
            { "id": "sky", "mask_png_base64": mask(), "exposure_ev": 1.0 }
        ] } });
        assert!(mask_problems(&readable).is_empty());
        let repair = json!({ "post": { "background_masks": [
            { "id": "sky", "mask_png_base64": mask(), "inpaint_patch_png_base64": "not a png" }
        ] } });
        assert_eq!(mask_problems(&repair), vec!["Mask layer sky could not be read."]);
    }

    #[test]
    fn an_active_legacy_mask_is_checked_when_there_are_no_layers() {
        let broken = json!({ "post": {
            "background_mask_png_base64": "not a png",
            "background_exposure_ev": 1.0
        } });
        assert_eq!(mask_problems(&broken), vec!["Mask layer 1 could not be read."]);
        let quiet = json!({ "post": {
            "background_mask_png_base64": "not a png",
            "background_exposure_ev": 0.0
        } });
        assert!(mask_problems(&quiet).is_empty());
        let layered = json!({ "post": {
            "background_mask_png_base64": "not a png",
            "background_exposure_ev": 1.0,
            "background_masks": [{ "id": "sky", "mask_png_base64": mask(), "exposure_ev": 1.0 }]
        } });
        assert!(mask_problems(&layered).is_empty());
    }

    fn mask() -> String {
        let png = image::GrayImage::from_raw(2, 1, vec![0, 255]).unwrap();
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageLuma8(png).write_to(&mut encoded, image::ImageFormat::Png).unwrap();
        base64::engine::general_purpose::STANDARD.encode(encoded.into_inner())
    }
}
