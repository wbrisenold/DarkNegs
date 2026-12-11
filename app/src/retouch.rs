//! Retouch: the optional RapidRetouch engine as a sidecar.
//!
//! The engine (AGPL-3.0-only) is installed outside this tree; the app talks
//! to it over its JSON-lines `serve` protocol: one `open` per edit, then a
//! `render` for the sliders. Stray hair (beta) is a second, one-shot pass
//! through the engine's `flyaways` tool and LaMa after the render.
//!
//! Preview only: the engine opens the app's developed preview (2048 px), so
//! the saved copy is that preview, not the full-resolution export.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use gpui::Context;
use negs_app::picture::Picture;
use serde_json::{json, Value};

use crate::NegsApp;

/// Setup and the hair helper travel inside the binary, so packaged builds can
/// use them without a source tree.
const SETUP_SCRIPT: &str = include_str!("../../scripts/setup_retouch.sh");
const HAIR_SCRIPT: &str = include_str!("../tools/retouch_hair.py");

/// Slider row ids start here; the masks use 20_0xx.
pub const SLIDER_BASE: usize = 21_000;

/// One Retouch slider, in the engine's words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RetouchSlider {
    Smooth,
    Blemishes,
    Acne,
    Even,
    Texture,
    Pores,
    Shine,
    Forehead,
    Frown,
    Smile,
    Chin,
    Whites,
    Iris,
    Catchlight,
    DarkCircles,
    EyeBags,
    EyeWrinkles,
    Veins,
    Lashes,
    IrisSaturation,
    IrisHue,
    Teeth,
    LipSaturation,
    LipHue,
    LipSmooth,
    Contour,
    Highlights,
    Shadows,
    BackdropStrength,
    BackdropSmoothness,
    BackdropEvenness,
    BackdropGrain,
    BackdropEdge,
    BackdropExposure,
    Hair,
}

pub const SLIDER_COUNT: usize = RetouchSlider::ALL.len();

impl RetouchSlider {
    pub const ALL: [RetouchSlider; 35] = [
        RetouchSlider::Smooth,
        RetouchSlider::Blemishes,
        RetouchSlider::Acne,
        RetouchSlider::Even,
        RetouchSlider::Texture,
        RetouchSlider::Pores,
        RetouchSlider::Shine,
        RetouchSlider::Forehead,
        RetouchSlider::Frown,
        RetouchSlider::Smile,
        RetouchSlider::Chin,
        RetouchSlider::Whites,
        RetouchSlider::Iris,
        RetouchSlider::Catchlight,
        RetouchSlider::DarkCircles,
        RetouchSlider::EyeBags,
        RetouchSlider::EyeWrinkles,
        RetouchSlider::Veins,
        RetouchSlider::Lashes,
        RetouchSlider::IrisSaturation,
        RetouchSlider::IrisHue,
        RetouchSlider::Teeth,
        RetouchSlider::LipSaturation,
        RetouchSlider::LipHue,
        RetouchSlider::LipSmooth,
        RetouchSlider::Contour,
        RetouchSlider::Highlights,
        RetouchSlider::Shadows,
        RetouchSlider::BackdropStrength,
        RetouchSlider::BackdropSmoothness,
        RetouchSlider::BackdropEvenness,
        RetouchSlider::BackdropGrain,
        RetouchSlider::BackdropEdge,
        RetouchSlider::BackdropExposure,
        RetouchSlider::Hair,
    ];

    pub fn id(self) -> usize {
        SLIDER_BASE + self as usize
    }

    pub fn from_id(id: usize) -> Option<RetouchSlider> {
        id.checked_sub(SLIDER_BASE).and_then(|index| Self::ALL.get(index).copied())
    }

    pub fn title(self) -> &'static str {
        match self {
            RetouchSlider::Smooth => "Smooth",
            RetouchSlider::Blemishes => "Blemishes",
            RetouchSlider::Acne => "Acne",
            RetouchSlider::Even => "Even tone",
            RetouchSlider::Texture => "Texture",
            RetouchSlider::Pores => "Pores",
            RetouchSlider::Shine => "Shine",
            RetouchSlider::Forehead => "Forehead lines",
            RetouchSlider::Frown => "Frown lines",
            RetouchSlider::Smile => "Smile lines",
            RetouchSlider::Chin => "Chin lines",
            RetouchSlider::Whites => "Eye whites",
            RetouchSlider::Iris => "Iris",
            RetouchSlider::Catchlight => "Catchlight",
            RetouchSlider::DarkCircles => "Dark circles",
            RetouchSlider::EyeBags => "Eye bags",
            RetouchSlider::EyeWrinkles => "Under-eye wrinkles",
            RetouchSlider::Veins => "Veins",
            RetouchSlider::Lashes => "Lashes",
            RetouchSlider::IrisSaturation => "Iris saturation",
            RetouchSlider::IrisHue => "Iris hue",
            RetouchSlider::Teeth => "Teeth",
            RetouchSlider::LipSaturation => "Lip saturation",
            RetouchSlider::LipHue => "Lip hue",
            RetouchSlider::LipSmooth => "Lip smoothness",
            RetouchSlider::Contour => "Contour",
            RetouchSlider::Highlights => "Highlights",
            RetouchSlider::Shadows => "Shadows",
            RetouchSlider::BackdropStrength => "Backdrop",
            RetouchSlider::BackdropSmoothness => "Smoothness",
            RetouchSlider::BackdropEvenness => "Evenness",
            RetouchSlider::BackdropGrain => "Grain",
            RetouchSlider::BackdropEdge => "Edge protect",
            RetouchSlider::BackdropExposure => "Backdrop exposure",
            RetouchSlider::Hair => "Stray hair (beta)",
        }
    }

    pub fn range(self) -> (f64, f64, f64) {
        match self {
            RetouchSlider::BackdropSmoothness => (0.2, 5.0, 0.1),
            RetouchSlider::BackdropGrain => (0.0, 2.0, 0.01),
            RetouchSlider::BackdropExposure => (-2.0, 2.0, 0.1),
            RetouchSlider::Shine
            | RetouchSlider::IrisSaturation
            | RetouchSlider::IrisHue
            | RetouchSlider::LipSaturation
            | RetouchSlider::LipHue => (-1.0, 1.0, 0.01),
            _ => (0.0, 1.0, 0.01),
        }
    }

    pub fn default(self) -> f64 {
        match self {
            RetouchSlider::BackdropSmoothness => 1.5,
            RetouchSlider::BackdropGrain => 1.0,
            RetouchSlider::BackdropEdge => 0.4,
            _ => 0.0,
        }
    }
}

/// The panel's headings and their sliders.
pub const GROUPS: [(&str, &[RetouchSlider]); 7] = [
    (
        "Skin",
        &[
            RetouchSlider::Smooth,
            RetouchSlider::Blemishes,
            RetouchSlider::Acne,
            RetouchSlider::Even,
            RetouchSlider::Texture,
            RetouchSlider::Pores,
            RetouchSlider::Shine,
        ],
    ),
    (
        "Wrinkles",
        &[
            RetouchSlider::Forehead,
            RetouchSlider::Frown,
            RetouchSlider::Smile,
            RetouchSlider::Chin,
        ],
    ),
    (
        "Eyes",
        &[
            RetouchSlider::Whites,
            RetouchSlider::Iris,
            RetouchSlider::Catchlight,
            RetouchSlider::DarkCircles,
            RetouchSlider::EyeBags,
            RetouchSlider::EyeWrinkles,
            RetouchSlider::Veins,
            RetouchSlider::Lashes,
            RetouchSlider::IrisSaturation,
            RetouchSlider::IrisHue,
        ],
    ),
    (
        "Mouth",
        &[
            RetouchSlider::Teeth,
            RetouchSlider::LipSaturation,
            RetouchSlider::LipHue,
            RetouchSlider::LipSmooth,
        ],
    ),
    (
        "Dodge & burn",
        &[RetouchSlider::Contour, RetouchSlider::Highlights, RetouchSlider::Shadows],
    ),
    (
        "Backdrop",
        &[
            RetouchSlider::BackdropStrength,
            RetouchSlider::BackdropSmoothness,
            RetouchSlider::BackdropEvenness,
            RetouchSlider::BackdropGrain,
            RetouchSlider::BackdropEdge,
            RetouchSlider::BackdropExposure,
        ],
    ),
    ("Hair", &[RetouchSlider::Hair]),
];

/// Every slider's value. Defaults follow the engine's own except the backdrop
/// sub-sliders, whose engine defaults only apply once Backdrop is above zero.
#[derive(Clone)]
pub struct RetouchLook {
    values: [f64; SLIDER_COUNT],
}

impl Default for RetouchLook {
    fn default() -> Self {
        let mut values = [0.0; SLIDER_COUNT];
        for slider in RetouchSlider::ALL {
            values[slider as usize] = slider.default();
        }
        Self { values }
    }
}

impl RetouchLook {
    pub fn get(&self, slider: RetouchSlider) -> f64 {
        self.values[slider as usize]
    }

    pub fn set(&mut self, slider: RetouchSlider, value: f64) {
        self.values[slider as usize] = value;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// How many sliders are off their defaults (the panel's count).
    pub fn edited(&self) -> usize {
        RetouchSlider::ALL
            .iter()
            .filter(|slider| (self.get(**slider) - slider.default()).abs() > 1e-9)
            .count()
    }

    /// The engine's `render` look. Only groups the user moved go out: the
    /// engine's eye defaults are not zero, and its backdrop default is full
    /// strength, so an empty look must leave both out.
    pub fn json(&self) -> Value {
        let value = |slider: RetouchSlider| self.get(slider);
        let mut look = json!({"removals": true});

        let face = [
            RetouchSlider::Smooth,
            RetouchSlider::Blemishes,
            RetouchSlider::Acne,
            RetouchSlider::Even,
            RetouchSlider::Texture,
            RetouchSlider::Pores,
            RetouchSlider::Shine,
            RetouchSlider::Forehead,
            RetouchSlider::Frown,
            RetouchSlider::Smile,
            RetouchSlider::Chin,
        ];
        if face.iter().any(|slider| value(*slider).abs() > 1e-9) {
            look["skin"] = json!({
                "face": {
                    "acne": value(RetouchSlider::Acne),
                    "blemishes": value(RetouchSlider::Blemishes),
                    "smooth": value(RetouchSlider::Smooth),
                    "even": value(RetouchSlider::Even),
                    "shine": value(RetouchSlider::Shine),
                    "texture": value(RetouchSlider::Texture),
                    "pores": value(RetouchSlider::Pores),
                    "forehead_lines": value(RetouchSlider::Forehead),
                    "frown_lines": value(RetouchSlider::Frown),
                    "smile_lines": value(RetouchSlider::Smile),
                    "chin_lines": value(RetouchSlider::Chin),
                    "neck_lines": 0.0,
                }
            });
        }

        let eyes = [
            RetouchSlider::Whites,
            RetouchSlider::Iris,
            RetouchSlider::Catchlight,
            RetouchSlider::DarkCircles,
            RetouchSlider::EyeBags,
            RetouchSlider::EyeWrinkles,
            RetouchSlider::Veins,
            RetouchSlider::Lashes,
            RetouchSlider::IrisSaturation,
            RetouchSlider::IrisHue,
        ];
        if eyes.iter().any(|slider| value(*slider).abs() > 1e-9) {
            look["eyes"] = json!({
                "dark_circles": value(RetouchSlider::DarkCircles),
                "eye_bags": value(RetouchSlider::EyeBags),
                "wrinkles": value(RetouchSlider::EyeWrinkles),
                "whites": value(RetouchSlider::Whites),
                "iris": value(RetouchSlider::Iris),
                "iris_saturation": value(RetouchSlider::IrisSaturation),
                "iris_hue": value(RetouchSlider::IrisHue),
                "catchlight": value(RetouchSlider::Catchlight),
                "veins": value(RetouchSlider::Veins),
                "lashes": value(RetouchSlider::Lashes),
            });
        }

        let mouth = [
            RetouchSlider::Teeth,
            RetouchSlider::LipSaturation,
            RetouchSlider::LipHue,
            RetouchSlider::LipSmooth,
        ];
        if mouth.iter().any(|slider| value(*slider).abs() > 1e-9) {
            look["mouth"] = json!({
                "lip_saturation": value(RetouchSlider::LipSaturation),
                "lip_hue": value(RetouchSlider::LipHue),
                "lip_smooth": value(RetouchSlider::LipSmooth),
                "teeth_whiten": value(RetouchSlider::Teeth),
            });
        }

        if [RetouchSlider::Contour, RetouchSlider::Highlights, RetouchSlider::Shadows]
            .iter()
            .any(|slider| value(*slider).abs() > 1e-9)
        {
            look["dodge_burn"] = json!({
                "contour": value(RetouchSlider::Contour),
                "highlights": value(RetouchSlider::Highlights),
                "shadows": value(RetouchSlider::Shadows),
            });
        }

        if value(RetouchSlider::BackdropStrength) > 1e-9 {
            look["backdrop"] = json!({
                "strength": value(RetouchSlider::BackdropStrength),
                "smoothness": value(RetouchSlider::BackdropSmoothness),
                "evenness": value(RetouchSlider::BackdropEvenness),
                "grain": value(RetouchSlider::BackdropGrain),
                "edge_protect": value(RetouchSlider::BackdropEdge),
                "exposure": value(RetouchSlider::BackdropExposure),
                "seed": 0,
            });
        }

        look
    }
}

/// The app's Retouch state: one engine child, the last preview and the look.
pub struct RetouchState {
    engine: Option<Arc<Mutex<Engine>>>,
    engine_bin: Option<PathBuf>,
    pub look: RetouchLook,
    pub preview: Option<Picture>,
    /// The edit's picture id when the preview was made.
    source_id: Option<u64>,
    pub status: Option<String>,
    pub running: bool,
    dirty: bool,
}

impl Default for RetouchState {
    fn default() -> Self {
        Self {
            engine: None,
            engine_bin: None,
            look: RetouchLook::default(),
            preview: None,
            source_id: None,
            status: None,
            running: false,
            dirty: false,
        }
    }
}

impl RetouchState {
    /// Hides the preview without stopping the engine.
    pub fn close(&mut self) {
        self.preview = None;
        self.source_id = None;
        self.dirty = false;
        self.status = Some("Retouch preview closed.".into());
    }

    /// The edit changed under the preview: drop it, keep the engine.
    pub fn forget_if_changed(&mut self, model: &negs_app::model::Model) {
        let current = model.image.as_ref().map(|picture| picture.id);
        if self.source_id.is_some() && self.source_id != current {
            self.preview = None;
            self.source_id = None;
            self.dirty = false;
            self.status = Some("The edit changed. Open it again in Retouch.".into());
        }
    }
}

/// The engine child and its JSON-lines reader.
struct Engine {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next_id: u64,
}

impl Engine {
    fn start(bin: &Path) -> Result<Self, String> {
        let mut child = Command::new(bin)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("The retouch engine did not start: {error}"))?;
        let stdin = child.stdin.take().ok_or("The retouch engine has no input.")?;
        let stdout = child.stdout.take().ok_or("The retouch engine has no output.")?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if let Ok(value) = serde_json::from_str::<Value>(&line) {
                    if tx.send(value).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Self { child, stdin, rx, next_id: 0 })
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let line = serde_json::to_string(&json!({"id": id, "method": method, "params": params}))
            .map_err(|error| format!("The retouch request could not be written: {error}"))?;
        writeln!(self.stdin, "{line}")
            .and_then(|_| self.stdin.flush())
            .map_err(|error| format!("The retouch engine stopped: {error}"))?;
        loop {
            let value = self.rx.recv_timeout(Duration::from_secs(600)).map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => "The retouch engine took too long.".to_string(),
                mpsc::RecvTimeoutError::Disconnected => "The retouch engine stopped.".to_string(),
            })?;
            if value.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = value.get("error") {
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("The retouch engine reported an error.");
                return Err(message.to_string());
            }
            return Ok(value.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    fn open(&mut self, path: &Path) -> Result<Value, String> {
        self.request("open", json!({"path": path.to_string_lossy()}))
    }

    fn render(&mut self, look: Value) -> Result<Value, String> {
        self.request("render", look)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The engine's console script: `NEGS_RETOUCH_ENGINE` (dir or binary), the
/// `setup_retouch.sh` install, then this checkout's `.work` engine.
pub fn engine_binary() -> Option<PathBuf> {
    let mut directories = Vec::new();
    if let Some(value) = std::env::var_os("NEGS_RETOUCH_ENGINE") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
        directories.push(path);
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    if let Some(data) = data {
        directories.push(data.join("negs/retouch/RapidRetouch/engine"));
    }
    directories.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.work/RapidRetouch/engine"));
    for directory in directories {
        for relative in [".venv/bin/rapidretouch-engine", ".venv/Scripts/rapidretouch-engine.exe"] {
            let binary = directory.join(relative);
            if binary.is_file() {
                return Some(binary);
            }
        }
    }
    None
}

fn ensure_engine(app: &mut NegsApp) -> Result<Arc<Mutex<Engine>>, String> {
    if let Some(engine) = &app.retouch.engine {
        return Ok(engine.clone());
    }
    let binary = engine_binary().ok_or("Retouch is not installed yet. Set it up, then try again.")?;
    let engine = Arc::new(Mutex::new(Engine::start(&binary)?));
    app.retouch.engine = Some(engine.clone());
    app.retouch.engine_bin = Some(binary);
    Ok(engine)
}

/// Opens the current developed preview in the engine and renders the look.
pub fn open(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.retouch.running {
        return;
    }
    let Some(image) = app.model.image.clone() else {
        app.retouch.status = Some("Open a photograph first.".into());
        cx.notify();
        return;
    };
    let Some(pixels) = image.with_pixels(|pixels| pixels.to_vec()) else {
        app.retouch.status = Some("The preview is still developing. Try again in a moment.".into());
        cx.notify();
        return;
    };
    if engine_binary().is_none() {
        app.retouch.status = Some("Retouch is not installed yet. Set it up, then try again.".into());
        cx.notify();
        return;
    }
    let engine = match ensure_engine(app) {
        Ok(engine) => engine,
        Err(error) => {
            app.retouch.status = Some(error);
            cx.notify();
            return;
        }
    };
    let Some(binary) = app.retouch.engine_bin.clone() else {
        return;
    };
    // The engine opens RAW, TIFF and JPEG only, so the preview goes out as
    // a high-quality JPEG.
    let preview_file = match crate::temp_file::TempFile::create("retouch-open", "jpg") {
        Ok(file) => file,
        Err(error) => {
            app.retouch.status = Some(format!("The retouch preview could not be written: {error}"));
            cx.notify();
            return;
        }
    };
    if let Err(error) = write_preview(preview_file.path(), &pixels, image.width, image.height) {
        app.retouch.status = Some(error);
        cx.notify();
        return;
    }
    let look = app.retouch.look.json();
    let hair = app.retouch.look.get(RetouchSlider::Hair);
    let source_id = image.id;
    app.retouch.running = true;
    app.retouch.dirty = false;
    app.retouch.status = Some("Loading the retouch models and rendering the preview…".into());
    cx.notify();
    let task = cx.background_executor().spawn(async move {
        let result = (|| -> Result<Vec<u8>, String> {
            let mut engine = engine.lock().map_err(|_| "The retouch engine is busy.".to_string())?;
            engine.open(preview_file.path())?;
            let response = engine.render(look)?;
            let bytes = decode_preview(&response)?;
            if hair > 0.0 {
                run_hair(&binary, &bytes, hair)
            } else {
                Ok(bytes)
            }
        })();
        (result, source_id)
    });
    cx.spawn(async move |this, cx| {
        let (result, source_id) = task.await;
        let _ = this.update(cx, |app, cx| {
            app.retouch.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(source_id) {
                app.retouch.preview = None;
                app.retouch.source_id = None;
                app.retouch.status = Some("The edit changed while Retouch rendered. Open it again.".into());
                cx.notify();
                return;
            }
            match result {
                Ok(bytes) => match decode_picture(&bytes) {
                    Some(picture) => {
                        app.retouch.preview = Some(picture);
                        app.retouch.source_id = Some(source_id);
                        app.retouch.status = Some("Retouch preview. The canvas shows it.".into());
                    }
                    None => app.retouch.status = Some("The retouch preview could not be read.".into()),
                },
                Err(error) => {
                    app.retouch.engine = None;
                    app.retouch.status = Some(error);
                }
            }
            if app.retouch.dirty {
                app.retouch.dirty = false;
                render(app, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Renders the current look again after a slider moves. One render at a time;
/// another request waits for the current one (`dirty`).
pub fn render(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.retouch.preview.is_none() {
        return;
    }
    if app.retouch.running {
        app.retouch.dirty = true;
        return;
    }
    let Some(engine) = app.retouch.engine.clone() else { return };
    let Some(binary) = app.retouch.engine_bin.clone() else { return };
    let look = app.retouch.look.json();
    let hair = app.retouch.look.get(RetouchSlider::Hair);
    app.retouch.running = true;
    app.retouch.dirty = false;
    app.retouch.status = Some(if hair > 0.0 {
        "Rendering and removing stray hairs…".into()
    } else {
        "Rendering the retouch…".into()
    });
    cx.notify();
    let task = cx.background_executor().spawn(async move {
        (|| -> Result<Vec<u8>, String> {
            let mut engine = engine.lock().map_err(|_| "The retouch engine is busy.".to_string())?;
            let response = engine.render(look)?;
            let bytes = decode_preview(&response)?;
            if hair > 0.0 {
                run_hair(&binary, &bytes, hair)
            } else {
                Ok(bytes)
            }
        })()
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.retouch.running = false;
            if app.retouch.source_id.is_none()
                || app.model.image.as_ref().map(|picture| picture.id) != app.retouch.source_id
            {
                app.retouch.preview = None;
                app.retouch.source_id = None;
                app.retouch.status = Some("The edit changed while Retouch rendered. Open it again.".into());
                cx.notify();
                return;
            }
            match result {
                Ok(bytes) => match decode_picture(&bytes) {
                    Some(picture) => {
                        app.retouch.preview = Some(picture);
                        app.retouch.status = Some("Retouch preview. The canvas shows it.".into());
                    }
                    None => app.retouch.status = Some("The retouch preview could not be read.".into()),
                },
                Err(error) => {
                    app.retouch.engine = None;
                    app.retouch.status = Some(error);
                }
            }
            if app.retouch.dirty {
                app.retouch.dirty = false;
                render(app, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Saves the preview beside the original as `<name>-retouched.jpg`.
pub fn save_copy(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let Some(picture) = app.retouch.preview.clone() else {
        app.retouch.status = Some("Render a retouch preview first.".into());
        cx.notify();
        return;
    };
    let Some(source) = app.model.source.clone() else {
        app.retouch.status = Some("Open a photograph first.".into());
        cx.notify();
        return;
    };
    let Some((rgba, width, height)) = picture.shown_pixels_large(
        &app.model.state.crop,
        app.model.state.orientation(),
        16_777_216,
    ) else {
        app.retouch.status = Some("The retouch preview is not in memory.".into());
        cx.notify();
        return;
    };
    let Some(image) = image::RgbaImage::from_raw(width as u32, height as u32, rgba) else {
        app.retouch.status = Some("The retouch preview has invalid dimensions.".into());
        cx.notify();
        return;
    };
    let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
    let directory = source.parent().unwrap_or_else(|| Path::new("."));
    let stem = source.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_else(|| "retouched".into());
    let mut path = directory.join(format!("{stem}-retouched.jpg"));
    let mut number = 2;
    while path.exists() {
        path = directory.join(format!("{stem}-retouched-{number}.jpg"));
        number += 1;
    }
    let result = File::create(&path)
        .map_err(|error| error.to_string())
        .and_then(|file| {
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(BufWriter::new(file), 92);
            encoder.encode_image(&rgb).map_err(|error| error.to_string())
        });
    app.retouch.status = Some(match result {
        Ok(()) => format!("Saved {}", path.display()),
        Err(error) => format!("Could not save the retouch copy: {error}"),
    });
    cx.notify();
}

/// Installs the engine and its models with the repo's setup script.
pub fn setup(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.retouch.running {
        return;
    }
    let mut script = match crate::temp_file::TempFile::create("retouch-setup", "sh") {
        Ok(file) => file,
        Err(error) => {
            app.retouch.status = Some(format!("The retouch setup script could not be written: {error}"));
            cx.notify();
            return;
        }
    };
    if let Err(error) = script.write(SETUP_SCRIPT.as_bytes()) {
        app.retouch.status = Some(format!("The retouch setup script could not be written: {error}"));
        cx.notify();
        return;
    }
    app.retouch.running = true;
    app.retouch.status = Some("Installing the retouch engine and its models… this can take a few minutes.".into());
    cx.notify();
    let task = cx.background_executor().spawn(async move {
        let run = Command::new("bash").arg(script.path()).output().map_err(|error| format!("The setup script did not start: {error}"))?;
        if run.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&run.stderr);
            let last = stderr.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("the setup script failed");
            Err(last.to_string())
        }
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.retouch.running = false;
            app.retouch.engine_bin = engine_binary();
            app.retouch.status = Some(match result {
                Ok(()) if app.retouch.engine_bin.is_some() => "Retouch is ready. Open this edit.".into(),
                Ok(()) => "The setup finished, but the engine was not found. See docs/retouch.md.".into(),
                Err(error) => format!("Retouch setup failed: {error}"),
            });
            cx.notify();
        });
    })
    .detach();
}

/// The engine's own input: a JPEG of the developed preview, 2048 px.
fn write_preview(path: &Path, rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
    let image = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or("The preview has invalid dimensions.")?;
    let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
    let file = File::create(path).map_err(|error| format!("The preview could not be written: {error}"))?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(BufWriter::new(file), 95)
        .encode_image(&rgb)
        .map_err(|error| format!("The preview could not be written: {error}"))
}

fn decode_preview(response: &Value) -> Result<Vec<u8>, String> {
    let text = response
        .get("preview")
        .and_then(Value::as_str)
        .ok_or("The retouch engine returned no preview.")?;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|error| format!("The retouch preview was not valid base64: {error}"))
}

fn decode_picture(bytes: &[u8]) -> Option<Picture> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(Picture::new(image.into_raw(), width, height))
}

/// The beta hair pass: the engine's `flyaways` tool and LaMa in the engine's
/// own venv, on the JPEG the render just produced.
fn run_hair(engine_bin: &Path, jpeg: &[u8], amount: f64) -> Result<Vec<u8>, String> {
    let mut script = crate::temp_file::TempFile::create("retouch-hair", "py")
        .map_err(|error| format!("The hair pass could not write its helper: {error}"))?;
    script
        .write(HAIR_SCRIPT.as_bytes())
        .map_err(|error| format!("The hair pass could not write its helper: {error}"))?;
    let python = engine_bin
        .parent()
        .ok_or("The retouch engine path has no folder.")?
        .join(if cfg!(windows) { "python.exe" } else { "python" });
    if !python.is_file() {
        return Err("The retouch engine's Python was not found.".into());
    }
    let mut input = crate::temp_file::TempFile::create("retouch-hair-in", "jpg")
        .map_err(|error| format!("The hair pass could not write its input: {error}"))?;
    input
        .write(jpeg)
        .map_err(|error| format!("The hair pass could not write its input: {error}"))?;
    let output = crate::temp_file::TempFile::create("retouch-hair-out", "jpg")
        .map_err(|error| format!("The hair pass could not write its output: {error}"))?;
    let run = Command::new(&python)
        .arg(script.path())
        .arg("--input")
        .arg(input.path())
        .arg("--output")
        .arg(output.path())
        .arg("--amount")
        .arg(format!("{amount:.3}"))
        .output()
        .map_err(|error| format!("The hair pass did not start: {error}"))?;
    if !run.status.success() {
        let stderr = String::from_utf8_lossy(&run.stderr);
        let last = stderr.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("the hair pass failed");
        return Err(format!("Stray hair removal failed: {last}"));
    }
    std::fs::read(output.path()).map_err(|error| format!("The hair pass wrote no image: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_have_unique_rows() {
        let mut ids = std::collections::HashSet::new();
        for slider in RetouchSlider::ALL {
            assert!(ids.insert(slider.id()));
            assert_eq!(RetouchSlider::from_id(slider.id()), Some(slider));
        }
        assert_eq!(RetouchSlider::from_id(SLIDER_BASE + RetouchSlider::ALL.len()), None);
    }

    #[test]
    fn an_empty_look_sends_no_groups() {
        let look = RetouchLook::default().json();
        assert_eq!(look["removals"], true);
        for key in ["skin", "eyes", "mouth", "dodge_burn", "backdrop"] {
            assert!(look.get(key).is_none(), "{key} must stay out of an empty look");
        }
    }

    #[test]
    fn changed_sliders_reach_the_look() {
        let mut look = RetouchLook::default();
        look.set(RetouchSlider::Smooth, 0.5);
        look.set(RetouchSlider::Teeth, 0.4);
        look.set(RetouchSlider::BackdropStrength, 0.7);
        let json = look.json();
        assert_eq!(json["skin"]["face"]["smooth"], 0.5);
        assert_eq!(json["mouth"]["teeth_whiten"], 0.4);
        assert_eq!(json["backdrop"]["strength"], 0.7);
    }
}
