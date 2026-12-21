//! Contracts for promptable SAM 2.1 and BEN3 mask inference, plus the pinned
//! model manifest and download helper used by Settings › AI Models.
//!
//! Runtime adapters consume these contracts; tests stay independent of model
//! files and verify graph names, shapes, prompt ordering, and matte choice.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape(pub &'static [i64]);

pub const SAM_ENCODER_INPUT: &str = "image";
pub const SAM_ENCODER_OUTPUTS: [&str; 3] = ["image_embed", "high_res_0", "high_res_1"];
pub const SAM_DECODER_INPUTS: [&str; 5] = [
    "image_embed",
    "high_res_0",
    "high_res_1",
    "point_coords",
    "point_labels",
];
pub const SAM_DECODER_OUTPUTS: [&str; 2] = ["mask_logits", "iou"];
pub const SAM_IMAGE_SHAPE: Shape = Shape(&[1, 3, 1024, 1024]);
pub const SAM_EMBED_SHAPES: [Shape; 3] = [
    Shape(&[1, 256, 64, 64]),
    Shape(&[1, 32, 256, 256]),
    Shape(&[1, 64, 128, 128]),
];
pub const SAM_LOGITS_SHAPE: Shape = Shape(&[1, 4, 256, 256]);
pub const SAM_IOU_SHAPE: Shape = Shape(&[1, 4]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    Positive,
    Negative,
    BoxStart,
    BoxEnd,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prompt {
    pub x: f32,
    pub y: f32,
    pub kind: PromptKind,
}

pub fn ordered_prompts(box_prompt: Option<([f32; 2], [f32; 2])>, clicks: &[Prompt]) -> Vec<Prompt> {
    let mut out = Vec::with_capacity(clicks.len() + usize::from(box_prompt.is_some()) * 2);
    if let Some((start, end)) = box_prompt {
        out.push(Prompt {
            x: start[0],
            y: start[1],
            kind: PromptKind::BoxStart,
        });
        out.push(Prompt {
            x: end[0],
            y: end[1],
            kind: PromptKind::BoxEnd,
        });
    }
    out.extend_from_slice(clicks);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatteCandidate<'a> {
    pub alpha: &'a [f32],
    pub score: f32,
}

pub fn choose_matte<'a>(candidates: &'a [MatteCandidate<'a>]) -> Option<&'a [f32]> {
    candidates
        .iter()
        .filter(|candidate| candidate.alpha.iter().any(|a| *a > 0.0))
        .max_by(|a, b| a.score.total_cmp(&b.score))
        .map(|candidate| candidate.alpha)
}

/// One pinned model file from `assets/mask-models.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelSpec {
    pub key: String,
    pub title: String,
    pub file: String,
    pub url: String,
    pub sha256: String,
    pub license: String,
    pub source: String,
    pub bytes: u64,
}

const MANIFEST: &str = include_str!("../assets/mask-models.toml");

/// Parses the embedded model manifest. Only flat `[key]` sections of strings and
/// one integer (`bytes`) are expected.
pub fn specs_from(manifest: &str) -> Vec<ModelSpec> {
    fn unquote(text: &str) -> String {
        let text = text.trim();
        text.strip_prefix('"')
            .and_then(|t| t.strip_suffix('"'))
            .unwrap_or(text)
            .to_string()
    }
    let mut specs: Vec<ModelSpec> = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(key) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            specs.push(ModelSpec {
                key: key.trim().to_string(),
                title: String::new(),
                file: String::new(),
                url: String::new(),
                sha256: String::new(),
                license: String::new(),
                source: String::new(),
                bytes: 0,
            });
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let Some(spec) = specs.last_mut() else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        match name {
            "title" => spec.title = unquote(value),
            "file" => spec.file = unquote(value),
            "url" => spec.url = unquote(value),
            "sha256" => spec.sha256 = unquote(value),
            "license" => spec.license = unquote(value),
            "source" => spec.source = unquote(value),
            "bytes" => spec.bytes = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    for spec in &mut specs {
        if spec.title.is_empty() {
            spec.title = spec.key.clone();
        }
    }
    specs
}

pub fn specs() -> Vec<ModelSpec> {
    specs_from(MANIFEST)
}

/// Folders searched for installed model files, same order as the mask runtime.
pub fn model_folders() -> Vec<PathBuf> {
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

/// Folder a download goes to: `NEGS_ONNX_MODELS`, else the user data folder.
pub fn install_root() -> PathBuf {
    if let Ok(dir) = std::env::var("NEGS_ONNX_MODELS") {
        return PathBuf::from(dir);
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return Path::new(&xdg).join("negs/models");
    }
    if let Ok(home) = std::env::var("HOME") {
        return Path::new(&home).join(".local/share/negs/models");
    }
    PathBuf::from("models")
}

pub fn installed_path(spec: &ModelSpec) -> Option<PathBuf> {
    model_folders()
        .into_iter()
        .map(|folder| folder.join(&spec.file))
        .find(|path| path.is_file())
}

pub fn is_installed(spec: &ModelSpec) -> bool {
    installed_path(spec).is_some()
}

/// Downloads one pinned model with `curl`, checks its SHA-256, then moves it
/// into place. Never leaves a partial file at the final path.
pub fn download(spec: &ModelSpec) -> Result<PathBuf, String> {
    if spec.url.is_empty() || spec.sha256.is_empty() || spec.file.is_empty() {
        return Err("The model manifest entry is incomplete.".into());
    }
    let root = install_root();
    let target = root.join(&spec.file);
    if target.is_file() {
        return Ok(target);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    }
    let temp = target.with_extension("onnx.part");
    let _ = std::fs::remove_file(&temp);
    let output = Command::new("curl")
        .args([
            "--fail",
            "--location",
            "--retry",
            "2",
            "--silent",
            "--show-error",
            "--output",
        ])
        .arg(&temp)
        .arg(&spec.url)
        .output()
        .map_err(|error| format!("Could not start curl: {error}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&temp);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Download failed: {}", stderr.trim()));
    }
    let hash = Command::new("sha256sum")
        .arg(&temp)
        .output()
        .map_err(|error| format!("Could not start sha256sum: {error}"))?;
    if !hash.status.success() {
        let _ = std::fs::remove_file(&temp);
        return Err("Could not verify the download.".into());
    }
    let actual = String::from_utf8_lossy(&hash.stdout)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if actual != spec.sha256.to_ascii_lowercase() {
        let _ = std::fs::remove_file(&temp);
        return Err("The download did not match its pinned SHA-256 and was removed.".into());
    }
    std::fs::rename(&temp, &target).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        format!("Could not move the model into place: {error}")
    })?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sam_contract_names_and_shapes_are_stable() {
        assert_eq!(SAM_ENCODER_INPUT, "image");
        assert_eq!(
            SAM_ENCODER_OUTPUTS,
            ["image_embed", "high_res_0", "high_res_1"]
        );
        assert_eq!(
            SAM_DECODER_INPUTS,
            [
                "image_embed",
                "high_res_0",
                "high_res_1",
                "point_coords",
                "point_labels"
            ]
        );
        assert_eq!(SAM_DECODER_OUTPUTS, ["mask_logits", "iou"]);
        assert_eq!(SAM_IMAGE_SHAPE.0, [1, 3, 1024, 1024]);
        assert_eq!(SAM_LOGITS_SHAPE.0, [1, 4, 256, 256]);
    }

    #[test]
    fn box_prompts_precede_clicks() {
        let prompts = ordered_prompts(
            Some(([1.0, 2.0], [3.0, 4.0])),
            &[Prompt {
                x: 5.0,
                y: 6.0,
                kind: PromptKind::Positive,
            }],
        );
        assert_eq!(prompts[0].kind, PromptKind::BoxStart);
        assert_eq!(prompts[1].kind, PromptKind::BoxEnd);
        assert_eq!(prompts[2].kind, PromptKind::Positive);
    }

    #[test]
    fn matte_selection_uses_highest_valid_score() {
        let empty = [0.0, 0.0];
        let low = [0.2, 0.0];
        let high = [0.8, 0.0];
        assert_eq!(
            choose_matte(&[
                MatteCandidate {
                    alpha: &empty,
                    score: 10.0
                },
                MatteCandidate {
                    alpha: &low,
                    score: 1.0
                },
                MatteCandidate {
                    alpha: &high,
                    score: 2.0
                }
            ]),
            Some(&high[..])
        );
    }

    #[test]
    fn manifest_has_pinned_entries() {
        let specs = specs();
        assert_eq!(specs.len(), 7);
        for spec in &specs {
            assert!(!spec.title.is_empty());
            assert_eq!(spec.sha256.len(), 64);
            assert!(spec.url.starts_with("https://"));
            assert!(spec.bytes > 0);
        }
        assert!(
            specs
                .iter()
                .any(|spec| spec.file == "sam2.1-hiera-tiny/encoder.onnx")
        );
        assert!(specs.iter().any(|spec| spec.file == "ben3/ben3.onnx"));
        assert!(specs.iter().any(|spec| spec.file == "cull/yunet.onnx"));
        assert!(specs.iter().any(|spec| spec.file == "cull/yunet_2023mar.onnx"));
        assert!(specs.iter().any(|spec| spec.file == "cull/ocec_p.onnx"));
        assert!(specs.iter().any(|spec| spec.file == "cull/buffalo_l.zip"));
    }
}
