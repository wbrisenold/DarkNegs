//! Native Retouch sidecar. Speaks `RapidRetouch` JSON-lines protocol.
//! JPEG/TIFF `open` and default `render` work; retouch tools still missing.
//! Negs stays on Python until previews match.

#![expect(
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "the sidecar CLI writes its protocol, usage and errors to stdio"
)]
#![expect(
    clippy::needless_pass_by_value,
    reason = "JSON values cross the protocol boundary by value"
)]

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use negs_retouch_native::METHODS;
use serde_json::{Value, json};

mod preview;

#[derive(Default)]
struct Engine {
    image: Option<preview::Loaded>,
    preview: Option<String>,
}

fn main() {
    let command = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    match command.as_str() {
        "serve" => serve(),
        "prepare" => {
            eprintln!("native retouch model download is not implemented yet");
            std::process::exit(1);
        }
        "-h" | "--help" | "help" => {
            println!("usage: negs-retouch-native serve|prepare");
        }
        other => {
            eprintln!("unknown command {other:?}");
            std::process::exit(2);
        }
    }
}

fn serve() {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let mut engine = Engine::default();
    emit(&mut output, json!({"event": "ready"}));
    let mut line = String::new();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if line.trim().is_empty() {
            continue;
        }
        let request = match serde_json::from_str::<Value>(&line) {
            Ok(request) => request,
            Err(parse_error) => {
                emit(&mut output, error(Value::Null, parse_error.to_string()));
                continue;
            }
        };
        let response = handle(&mut engine, &request);
        emit(&mut output, response);
    }
}

fn handle(engine: &mut Engine, request: &Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return error(id, "'method'".into());
    };
    if !METHODS.contains(&method) {
        return error(id, format!("unknown method '{method}'"));
    }
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let result = match method {
        "ping" => Ok(json!({"cuda": false, "device": "CPU"})),
        "models" => Ok(models()),
        "open" => open(engine, &params),
        "render" => render(engine, &params),
        "accept_licence" => match params.get("model_id").and_then(Value::as_str) {
            Some(model_id) => accept_licence(model_id),
            None => {
                Err("accept_licence() missing 1 required positional argument: 'model_id'".into())
            }
        },
        "forget" => match params.get("path") {
            Some(path) => Ok(json!({"forgotten": path})),
            None => Err("forget() missing 1 required positional argument: 'path'".into()),
        },
        "presets" => Ok(presets()),
        "save_preset" => match (
            params.get("name").and_then(Value::as_str),
            params.get("settings"),
        ) {
            (Some(name), Some(settings)) => save_preset(name, settings).map(|()| presets()),
            _ => Err("save_preset() missing required arguments: 'name', 'settings'".into()),
        },
        "delete_preset" => match params.get("name").and_then(Value::as_str) {
            Some(name) => delete_preset(name).map(|()| presets()),
            None => Err("delete_preset() missing 1 required positional argument: 'name'".into()),
        },
        other => Err(format!(
            "native retouch method '{other}' is not implemented yet"
        )),
    };
    match result {
        Ok(result) => json!({"id": id, "result": result}),
        Err(message) => error(id, message),
    }
}

fn open(engine: &mut Engine, params: &Value) -> Result<Value, String> {
    let path = params
        .get("path")
        .and_then(Value::as_str)
        .ok_or("open() missing 1 required positional argument: 'path'")?;
    let turns = params.get("turns").and_then(Value::as_i64).unwrap_or(0);
    let image = preview::load(path, turns)?;
    let preview_jpeg = preview::encode_preview(&image.rgb, image.icc.as_deref())?;
    let (width, height) = image.rgb.dimensions();
    let bit_depth = image.bit_depth;
    engine.image = Some(image);
    engine.preview = Some(preview_jpeg.clone());
    Ok(json!({
        "width": width,
        "height": height,
        "bit_depth": bit_depth,
        "preview": preview_jpeg,
        "removals": 0,
        "removal_kinds": {},
        "mask_edits": 0,
        "region_edits": {"face": 0, "neck": 0, "body": 0, "clothes": 0, "dodge_burn": 0}
    }))
}

fn render(engine: &Engine, params: &Value) -> Result<Value, String> {
    const LOOK_KEYS: [&str; 10] = [
        "backdrop",
        "eyes",
        "skin",
        "mouth",
        "model",
        "clothes",
        "dodge_burn",
        "tone",
        "opacity",
        "relight",
    ];
    if engine.image.is_none() {
        return Err("no image open".into());
    }
    let Some(preview_jpeg) = &engine.preview else {
        return Err("no image open".into());
    };
    let look = params
        .as_object()
        .ok_or("render() params must be an object")?;
    let mut unknown: Vec<&str> = look
        .keys()
        .map(String::as_str)
        .filter(|key| !LOOK_KEYS.contains(key))
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        return Err(format!("unknown settings: {}", unknown.join(", ")));
    }
    for key in LOOK_KEYS {
        if look.get(key).is_some_and(|value| !value.is_null()) {
            return Err(format!(
                "native retouch setting '{key}' is not implemented yet"
            ));
        }
    }
    Ok(json!({
        "preview": preview_jpeg,
        "faces": Value::Null,
        "histogram": Value::Null
    }))
}

fn accept_licence(model_id: &str) -> Result<Value, String> {
    let path = data_dir().join("accepted_licences.json");
    let mut accepted: Vec<String> = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    if !accepted.iter().any(|id| id == model_id) {
        accepted.push(model_id.to_string());
        accepted.sort();
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(
        &path,
        serde_json::to_string(&accepted).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    Ok(json!({"accepted": model_id}))
}

fn presets() -> Value {
    let mut found = Vec::new();
    if let Ok(entries) = fs::read_dir(preset_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let (Some(name), Some(settings)) = (
                value.get("name").and_then(Value::as_str),
                value.get("settings"),
            ) else {
                continue;
            };
            found.push(json!({"name": name, "settings": settings}));
        }
    }
    found.sort_by(|left, right| {
        let left = left["name"].as_str().unwrap_or("").to_lowercase();
        let right = right["name"].as_str().unwrap_or("").to_lowercase();
        left.cmp(&right)
    });
    json!(found)
}

fn save_preset(name: &str, settings: &Value) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a preset needs a name".into());
    }
    let path = preset_file(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let data = json!({"name": name, "settings": settings});
    let text = serde_json::to_string_pretty(&data).map_err(|error| error.to_string())?;
    fs::write(&path, text).map_err(|error| error.to_string())
}

fn delete_preset(name: &str) -> Result<(), String> {
    match fs::remove_file(preset_file(name)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn preset_file(name: &str) -> PathBuf {
    let mut slug = String::new();
    for character in name.trim().to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "preset" } else { slug };
    preset_dir().join(format!("{slug}.json"))
}

fn preset_dir() -> PathBuf {
    env_dir("XDG_CONFIG_HOME", ".config").join("rapidretouch/presets")
}

fn data_dir() -> PathBuf {
    env_dir("XDG_DATA_HOME", ".local/share").join("rapidretouch")
}

fn env_dir(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| home_dir().join(fallback), PathBuf::from)
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

fn models() -> Value {
    json!([
        {
            "id": "birefnet_hr",
            "name": "BiRefNet HR",
            "task": "subject_mask",
            "licence": "MIT",
            "licence_url": "https://huggingface.co/ZhengPeng7/BiRefNet_HR",
            "commercial_use": true,
            "default": true,
            "accepted": true,
            "badges": ["High-resolution subject masking, good on hair"],
            "note": "High-resolution subject masking, good on hair"
        },
        {
            "id": "face_landmarker",
            "name": "MediaPipe Face Landmarker",
            "task": "face_landmarks",
            "licence": "Apache-2.0",
            "licence_url": "https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker#models",
            "commercial_use": true,
            "default": true,
            "accepted": true,
            "badges": ["478 landmarks per face; locates eyes and skin for the face tools"],
            "note": "478 landmarks per face; locates eyes and skin for the face tools"
        },
        {
            "id": "lama",
            "name": "LaMa",
            "task": "inpaint",
            "licence": "Apache-2.0",
            "licence_url": "https://github.com/advimman/lama/blob/main/LICENSE",
            "commercial_use": true,
            "default": true,
            "accepted": true,
            "badges": ["Fast, texture-aware fill for spots and small objects"],
            "note": "Fast, texture-aware fill for spots and small objects"
        },
        {
            "id": "selfie_multiclass",
            "name": "MediaPipe Multi-class Selfie Segmentation",
            "task": "person_parts",
            "licence": "Apache-2.0",
            "licence_url": "https://storage.googleapis.com/mediapipe-assets/Model%20Card%20Multiclass%20Segmentation.pdf",
            "commercial_use": true,
            "default": true,
            "accepted": true,
            "badges": ["labels each pixel background / hair / body skin / face skin / clothes / accessories at 256 px; tells skin from skin-coloured clothes"],
            "note": "labels each pixel background / hair / body skin / face skin / clothes / accessories at 256 px; tells skin from skin-coloured clothes"
        }
    ])
}

fn error(id: Value, message: String) -> Value {
    json!({"id": id, "error": {"message": message}})
}

fn emit(output: &mut impl Write, value: Value) {
    if writeln!(output, "{value}").is_err() || output.flush().is_err() {
        std::process::exit(0);
    }
}
