//! Retouch: the optional RapidRetouch engine as a sidecar.
//!
//! The engine (AGPL-3.0-only) is installed outside this tree; the app talks
//! to it over its JSON-lines `serve` protocol: one `open` per edit, then a
//! `render` for the sliders. Stray hair (beta) is a second, one-shot pass
//! through the engine's `flyaways` tool and LaMa after the render.
//!
//! The preview opens the app's developed preview (2048 px). Quick Export
//! opens the same engine on a full-size developed base and reruns the look
//! through its `export` method, so the saved photograph is not the preview.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use gpui::Context;
use negs_app::picture::Picture;
pub use negs_app::retouch_engine::{RetouchEngine, engine_binary};
use serde_json::{Value, json};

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
        id.checked_sub(SLIDER_BASE)
            .and_then(|index| Self::ALL.get(index).copied())
    }

    /// Stable sidecar key. Rename only with a migration.
    pub fn key(self) -> &'static str {
        match self {
            RetouchSlider::Smooth => "smooth",
            RetouchSlider::Blemishes => "blemishes",
            RetouchSlider::Acne => "acne",
            RetouchSlider::Even => "even",
            RetouchSlider::Texture => "texture",
            RetouchSlider::Pores => "pores",
            RetouchSlider::Shine => "shine",
            RetouchSlider::Forehead => "forehead",
            RetouchSlider::Frown => "frown",
            RetouchSlider::Smile => "smile",
            RetouchSlider::Chin => "chin",
            RetouchSlider::Whites => "whites",
            RetouchSlider::Iris => "iris",
            RetouchSlider::Catchlight => "catchlight",
            RetouchSlider::DarkCircles => "dark_circles",
            RetouchSlider::EyeBags => "eye_bags",
            RetouchSlider::EyeWrinkles => "eye_wrinkles",
            RetouchSlider::Veins => "veins",
            RetouchSlider::Lashes => "lashes",
            RetouchSlider::IrisSaturation => "iris_saturation",
            RetouchSlider::IrisHue => "iris_hue",
            RetouchSlider::Teeth => "teeth",
            RetouchSlider::LipSaturation => "lip_saturation",
            RetouchSlider::LipHue => "lip_hue",
            RetouchSlider::LipSmooth => "lip_smooth",
            RetouchSlider::Contour => "contour",
            RetouchSlider::Highlights => "highlights",
            RetouchSlider::Shadows => "shadows",
            RetouchSlider::BackdropStrength => "backdrop_strength",
            RetouchSlider::BackdropSmoothness => "backdrop_smoothness",
            RetouchSlider::BackdropEvenness => "backdrop_evenness",
            RetouchSlider::BackdropGrain => "backdrop_grain",
            RetouchSlider::BackdropEdge => "backdrop_edge",
            RetouchSlider::BackdropExposure => "backdrop_exposure",
            RetouchSlider::Hair => "hair",
        }
    }

    pub fn from_key(key: &str) -> Option<RetouchSlider> {
        Self::ALL.into_iter().find(|slider| slider.key() == key)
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
            RetouchSlider::Hair => "Stray hair (preview)",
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
        &[
            RetouchSlider::Contour,
            RetouchSlider::Highlights,
            RetouchSlider::Shadows,
        ],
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

const BEAUTY_RECIPE: &[(RetouchSlider, f64)] = &[
    (RetouchSlider::Smooth, 0.38),
    (RetouchSlider::Blemishes, 0.42),
    (RetouchSlider::Even, 0.30),
    (RetouchSlider::Texture, 0.10),
    (RetouchSlider::Pores, 0.20),
];
const PORTRAIT_RECIPE: &[(RetouchSlider, f64)] = &[
    (RetouchSlider::Smooth, 0.52),
    (RetouchSlider::Blemishes, 0.55),
    (RetouchSlider::Even, 0.42),
    (RetouchSlider::Texture, 0.14),
    (RetouchSlider::Pores, 0.28),
];
const FULL_BODY_RECIPE: &[(RetouchSlider, f64)] = &[
    (RetouchSlider::Smooth, 0.28),
    (RetouchSlider::Blemishes, 0.30),
    (RetouchSlider::Even, 0.35),
    (RetouchSlider::Texture, 0.06),
    (RetouchSlider::Pores, 0.12),
];
const DODGE_BURN_RECIPE: &[(RetouchSlider, f64)] = &[
    (RetouchSlider::Contour, 0.30),
    (RetouchSlider::Highlights, 0.20),
    (RetouchSlider::Shadows, 0.25),
];

/// One-click starting points, modelled on the PM action pack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RetouchPreset {
    Beauty,
    Portrait,
    FullBody,
    AutoDodgeBurn,
}

impl RetouchPreset {
    pub const ALL: [RetouchPreset; 4] = [
        RetouchPreset::Beauty,
        RetouchPreset::Portrait,
        RetouchPreset::FullBody,
        RetouchPreset::AutoDodgeBurn,
    ];

    pub fn key(self) -> &'static str {
        match self {
            RetouchPreset::Beauty => "beauty",
            RetouchPreset::Portrait => "portrait",
            RetouchPreset::FullBody => "full-body",
            RetouchPreset::AutoDodgeBurn => "auto-dodge-burn",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            RetouchPreset::Beauty => "Beauty",
            RetouchPreset::Portrait => "Portrait",
            RetouchPreset::FullBody => "Full body",
            RetouchPreset::AutoDodgeBurn => "Auto D&B",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            RetouchPreset::Beauty => "Light skin recipe for a close portrait.",
            RetouchPreset::Portrait => "Medium skin recipe for head and shoulders.",
            RetouchPreset::FullBody => "Light skin recipe for a full-length frame.",
            RetouchPreset::AutoDodgeBurn => "Sets the contour, highlight and shadow shape.",
        }
    }

    fn recipe(self) -> &'static [(RetouchSlider, f64)] {
        match self {
            RetouchPreset::Beauty => BEAUTY_RECIPE,
            RetouchPreset::Portrait => PORTRAIT_RECIPE,
            RetouchPreset::FullBody => FULL_BODY_RECIPE,
            RetouchPreset::AutoDodgeBurn => DODGE_BURN_RECIPE,
        }
    }
}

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

    /// Sets recipe values. Other groups keep their values.
    pub fn apply_preset(&mut self, preset: RetouchPreset) {
        for &(slider, value) in preset.recipe() {
            self.set(slider, value);
        }
    }

    /// Reads known sliders from a sidecar object; unknown keys stay in `raw`.
    pub fn from_json(raw: &Value) -> Self {
        let mut look = Self::default();
        if let Some(values) = raw.as_object() {
            for slider in RetouchSlider::ALL {
                if let Some(value) = values.get(slider.key()).and_then(Value::as_f64) {
                    let (low, high, _) = slider.range();
                    look.set(slider, value.clamp(low, high));
                }
            }
        }
        look
    }

    /// Writes known sliders into `raw`, removing defaults and keeping keys
    /// this version does not know.
    pub fn write_into(&self, raw: &mut Value) {
        if !raw.is_object() {
            *raw = json!({});
        }
        let Some(values) = raw.as_object_mut() else {
            return;
        };
        for slider in RetouchSlider::ALL {
            let value = self.get(slider);
            if (value - slider.default()).abs() <= 1e-9 {
                values.remove(slider.key());
            } else {
                values.insert(slider.key().into(), json!(value));
            }
        }
    }

    /// How many sliders are off their defaults (the panel's count).
    pub fn edited(&self) -> usize {
        RetouchSlider::ALL
            .iter()
            .filter(|slider| (self.get(**slider) - slider.default()).abs() > 1e-9)
            .count()
    }

    /// Whether Quick Export has anything to rerun. Stray hair is a preview
    /// pass, not an engine export setting.
    pub fn exports(&self) -> bool {
        RetouchSlider::ALL
            .iter()
            .filter(|slider| **slider != RetouchSlider::Hair)
            .any(|slider| (self.get(*slider) - slider.default()).abs() > 1e-9)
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

        if [
            RetouchSlider::Contour,
            RetouchSlider::Highlights,
            RetouchSlider::Shadows,
        ]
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
    engine: Option<Arc<Mutex<RetouchEngine>>>,
    engine_bin: Option<PathBuf>,
    pub look: RetouchLook,
    pub preview: Option<Picture>,
    /// Shows the inverted grey skin check instead of the normal preview.
    pub check: bool,
    check_preview: Option<Picture>,
    /// The edit's picture id when the preview was made.
    source_id: Option<u64>,
    /// The photograph whose look is loaded.
    source_path: Option<PathBuf>,
    /// Sidecar object, including keys this version does not know.
    raw: Value,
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
            check: false,
            check_preview: None,
            source_id: None,
            source_path: None,
            raw: json!({}),
            status: None,
            running: false,
            dirty: false,
        }
    }
}

impl RetouchState {
    /// Hides the preview without stopping the engine.
    pub fn close(&mut self) {
        self.check = false;
        self.set_preview(None);
        self.source_id = None;
        self.dirty = false;
        self.status = Some("Retouch preview closed.".into());
    }

    /// Turns the inverted skin check on or off. The normal preview stays.
    pub fn set_check(&mut self, on: bool) {
        self.check = on;
        self.check_preview = if on {
            self.preview.as_ref().and_then(check_picture)
        } else {
            None
        };
        self.status = Some(
            if on && self.check_preview.is_none() && self.preview.is_some() {
                "The skin check needs the preview pixels. Open Retouch again.".into()
            } else if on {
                "Skin check. Uneven tone shows bright.".into()
            } else {
                "Normal retouch view.".into()
            },
        );
    }

    /// What the canvas paints: the skin check while it is on, else the preview.
    pub fn display_preview(&self) -> Option<Picture> {
        if self.check {
            self.check_preview.clone().or_else(|| self.preview.clone())
        } else {
            self.preview.clone()
        }
    }

    /// Render status, naming the check view when it is showing.
    fn preview_status(&self) -> &'static str {
        if self.check && self.check_preview.is_some() {
            "Retouch preview. Skin check is on."
        } else {
            "Retouch preview. The canvas shows it."
        }
    }

    fn set_preview(&mut self, preview: Option<Picture>) {
        self.check_preview = if self.check {
            preview.as_ref().and_then(check_picture)
        } else {
            None
        };
        self.preview = preview;
    }

    /// Loads the open photograph's look, and drops a preview from another
    /// photograph. The engine stays.
    pub fn sync(&mut self, model: &negs_app::model::Model) {
        let source = model.source.clone();
        let stored = model.state.retouch.clone().unwrap_or_else(|| json!({}));
        if self.source_path != source {
            self.source_path = source;
            self.raw = stored;
            self.look = RetouchLook::from_json(&self.raw);
            self.check = false;
            self.set_preview(None);
            self.source_id = None;
            self.dirty = false;
        } else if !self.running && stored != self.raw {
            self.raw = stored;
            self.look = RetouchLook::from_json(&self.raw);
            self.check = false;
            self.set_preview(None);
            self.source_id = None;
            self.status = Some("Retouch changed. Open it again.".into());
        }
    }

    /// Writes the look into the edit, so the sidecar keeps it and Quick
    /// Export can rerun it. `engine` holds the grouped look the engine's
    /// `export` takes; the flat sliders keep the panel's values.
    pub fn persist(&mut self, model: &mut negs_app::model::Model) {
        let stored = self.stored();
        model.set_retouch(stored);
    }

    /// Persists a preset or reset as one undo step.
    pub fn persist_undoable(&mut self, model: &mut negs_app::model::Model, action: &'static str) {
        let stored = self.stored();
        model.set_retouch_undoable(stored, action);
    }

    fn stored(&mut self) -> Option<Value> {
        self.look.write_into(&mut self.raw);
        if let Some(values) = self.raw.as_object_mut() {
            if self.look.exports() {
                values.insert("engine".into(), self.look.json());
            } else {
                values.remove("engine");
            }
        }
        self.raw
            .as_object()
            .is_some_and(|values| !values.is_empty())
            .then(|| self.raw.clone())
    }

    /// The edit changed under the preview: drop it, keep the engine.
    pub fn forget_if_changed(&mut self, model: &negs_app::model::Model) {
        self.sync(model);
        let current = model.image.as_ref().map(|picture| picture.id);
        if self.source_id.is_some() && self.source_id != current {
            self.check = false;
            self.set_preview(None);
            self.source_id = None;
            self.dirty = false;
            self.status = Some("The edit changed. Open it again in Retouch.".into());
        }
    }
}

fn ensure_engine(app: &mut NegsApp) -> Result<Arc<Mutex<RetouchEngine>>, String> {
    if let Some(engine) = &app.retouch.engine {
        return Ok(engine.clone());
    }
    let binary =
        engine_binary().ok_or("Retouch is not installed yet. Set it up, then try again.")?;
    let engine = Arc::new(Mutex::new(
        RetouchEngine::start(&binary).map_err(|error| format!("{error:#}"))?,
    ));
    app.retouch.engine = Some(engine.clone());
    app.retouch.engine_bin = Some(binary);
    Ok(engine)
}

/// Opens the current developed preview in the engine and renders the look.
pub fn open(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.retouch.running {
        return;
    }
    if app.model.comparison().is_some()
        || matches!(
            app.preview_compare,
            crate::develop_capsule::PreviewCompare::VersionWipe
                | crate::develop_capsule::PreviewCompare::ThreeUp
        )
        || app.model.shown_trial().is_some()
    {
        app.retouch.status = Some("Close Compare or the stock preview to use Retouch.".into());
        cx.notify();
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
        app.retouch.status =
            Some("Retouch is not installed yet. Set it up, then try again.".into());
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
    app.retouch.persist(&mut app.model);
    let look = app.retouch.look.json();
    let hair = app.retouch.look.get(RetouchSlider::Hair);
    let source_id = image.id;
    app.retouch.running = true;
    app.retouch.dirty = false;
    app.retouch.status = Some("Loading the retouch models and rendering the preview…".into());
    cx.notify();
    let task = cx.background_executor().spawn(async move {
        let result = (|| -> Result<Vec<u8>, String> {
            let mut engine = engine
                .lock()
                .map_err(|_| "The retouch engine is busy.".to_string())?;
            engine
                .open(preview_file.path())
                .map_err(|error| format!("{error:#}"))?;
            let response = engine.render(look).map_err(|error| format!("{error:#}"))?;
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
                app.retouch.set_preview(None);
                app.retouch.source_id = None;
                app.retouch.status =
                    Some("The edit changed while Retouch rendered. Open it again.".into());
                cx.notify();
                return;
            }
            match result {
                Ok(bytes) => match decode_picture(&bytes) {
                    Some(picture) => {
                        app.retouch.set_preview(Some(picture));
                        app.retouch.source_id = Some(source_id);
                        app.retouch.status = Some(app.retouch.preview_status().into());
                    }
                    None => {
                        app.retouch.status = Some("The retouch preview could not be read.".into())
                    }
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
    let Some(engine) = app.retouch.engine.clone() else {
        return;
    };
    let Some(binary) = app.retouch.engine_bin.clone() else {
        return;
    };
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
            let mut engine = engine
                .lock()
                .map_err(|_| "The retouch engine is busy.".to_string())?;
            let response = engine.render(look).map_err(|error| format!("{error:#}"))?;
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
                app.retouch.set_preview(None);
                app.retouch.source_id = None;
                app.retouch.status =
                    Some("The edit changed while Retouch rendered. Open it again.".into());
                cx.notify();
                return;
            }
            match result {
                Ok(bytes) => match decode_picture(&bytes) {
                    Some(picture) => {
                        app.retouch.set_preview(Some(picture));
                        app.retouch.status = Some(app.retouch.preview_status().into());
                    }
                    None => {
                        app.retouch.status = Some("The retouch preview could not be read.".into())
                    }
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

/// Installs the engine and its models with the repo's setup script.
pub fn setup(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.retouch.running {
        return;
    }
    let mut script = match crate::temp_file::TempFile::create("retouch-setup", "sh") {
        Ok(file) => file,
        Err(error) => {
            app.retouch.status = Some(format!(
                "The retouch setup script could not be written: {error}"
            ));
            cx.notify();
            return;
        }
    };
    if let Err(error) = script.write(SETUP_SCRIPT.as_bytes()) {
        app.retouch.status = Some(format!(
            "The retouch setup script could not be written: {error}"
        ));
        cx.notify();
        return;
    }
    app.retouch.running = true;
    app.retouch.status =
        Some("Installing the retouch engine and its models… this can take a few minutes.".into());
    cx.notify();
    let task = cx.background_executor().spawn(async move {
        let run = Command::new("bash")
            .arg(script.path())
            .output()
            .map_err(|error| format!("The setup script did not start: {error}"))?;
        if run.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&run.stderr);
            let last = stderr
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("the setup script failed");
            Err(last.to_string())
        }
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.retouch.running = false;
            app.retouch.engine_bin = engine_binary();
            app.retouch.status = Some(match result {
                Ok(()) if app.retouch.engine_bin.is_some() => {
                    "Retouch is ready. Open this edit.".into()
                }
                Ok(()) => {
                    "The setup finished, but the engine was not found. See docs/retouch.md.".into()
                }
                Err(error) => format!("Retouch setup failed: {error}"),
            });
            cx.notify();
        });
    })
    .detach();
}

/// The engine's own input: a JPEG of the developed preview, 2048 px.
pub(crate) fn write_preview(
    path: &Path,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<(), String> {
    let image = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or("The preview has invalid dimensions.")?;
    let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
    let file =
        File::create(path).map_err(|error| format!("The preview could not be written: {error}"))?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(BufWriter::new(file), 95)
        .encode_image(&rgb)
        .map_err(|error| format!("The preview could not be written: {error}"))
}

pub(crate) fn decode_preview(response: &Value) -> Result<Vec<u8>, String> {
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
    // Keep pixels for skin check.
    Some(Picture::kept(image.into_raw(), width, height))
}

/// Inverted grey copy: uneven skin tone reads as bright blotches.
fn check_picture(picture: &Picture) -> Option<Picture> {
    let width = picture.width;
    let height = picture.height;
    let rgba = picture.with_pixels(check_pixels)?;
    Some(Picture::new(rgba, width, height))
}

fn check_pixels(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        let luma = 0.2126 * pixel[0] as f64 + 0.7152 * pixel[1] as f64 + 0.0722 * pixel[2] as f64;
        // Invert luma; keep detail for uneven tone.
        let gray = 255 - luma.round() as u8;
        out.extend_from_slice(&[gray, gray, gray, 255]);
    }
    out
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
        .join(if cfg!(windows) {
            "python.exe"
        } else {
            "python"
        });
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
        let last = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("the hair pass failed");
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
        assert_eq!(
            RetouchSlider::from_id(SLIDER_BASE + RetouchSlider::ALL.len()),
            None
        );
    }

    #[test]
    fn an_empty_look_sends_no_groups() {
        let look = RetouchLook::default().json();
        assert_eq!(look["removals"], true);
        for key in ["skin", "eyes", "mouth", "dodge_burn", "backdrop"] {
            assert!(
                look.get(key).is_none(),
                "{key} must stay out of an empty look"
            );
        }
    }

    #[test]
    fn hair_is_preview_only_for_export() {
        let mut look = RetouchLook::default();
        look.set(RetouchSlider::Hair, 0.5);
        assert!(!look.exports());
        look.set(RetouchSlider::Smooth, 0.5);
        assert!(look.exports());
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

    #[test]
    fn presets_keep_other_groups() {
        let mut look = RetouchLook::default();
        look.set(RetouchSlider::Whites, 0.4);
        look.apply_preset(RetouchPreset::Portrait);
        let json = look.json();
        assert!(
            json["skin"]["face"]["smooth"]
                .as_f64()
                .is_some_and(|value| value > 0.0)
        );
        assert_eq!(json["eyes"]["whites"], 0.4);
        assert!(look.get(RetouchSlider::Smooth) > look.get(RetouchSlider::Texture));
    }

    #[test]
    fn portrait_is_stronger_than_full_body() {
        let mut portrait = RetouchLook::default();
        portrait.apply_preset(RetouchPreset::Portrait);
        let mut full_body = RetouchLook::default();
        full_body.apply_preset(RetouchPreset::FullBody);
        for slider in [
            RetouchSlider::Smooth,
            RetouchSlider::Blemishes,
            RetouchSlider::Even,
            RetouchSlider::Texture,
            RetouchSlider::Pores,
        ] {
            assert!(
                portrait.get(slider) > full_body.get(slider),
                "{}",
                slider.title()
            );
        }
    }

    #[test]
    fn auto_dodge_burn_leaves_skin_alone() {
        let mut look = RetouchLook::default();
        look.apply_preset(RetouchPreset::AutoDodgeBurn);
        assert_eq!(look.get(RetouchSlider::Smooth), 0.0);
        let json = look.json();
        assert!(json.get("skin").is_none());
        assert_eq!(json["dodge_burn"]["contour"], 0.30);
    }

    #[test]
    fn skin_check_inverts_luma() {
        let checked = check_pixels(&[0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 255]);
        assert_eq!(&checked[0..4], &[255, 255, 255, 255]);
        assert_eq!(&checked[4..8], &[0, 0, 0, 255]);
        assert_eq!(checked[8], checked[9]);
        assert_eq!(checked[8], checked[10]);
        assert_eq!(checked[11], 255);
    }

    #[test]
    fn check_rebuilds_and_resets() {
        let mut state = RetouchState::default();
        state.set_preview(Some(Picture::new(vec![0, 0, 0, 255], 1, 1)));
        state.set_check(true);
        assert!(state.check);
        assert_eq!(
            state.display_preview().unwrap().with_pixels(|p| p[0]),
            Some(255)
        );
        state.set_preview(Some(Picture::new(vec![255, 255, 255, 255], 1, 1)));
        assert_eq!(
            state.display_preview().unwrap().with_pixels(|p| p[0]),
            Some(0)
        );
        state.close();
        assert!(!state.check);
        assert!(state.preview.is_none());
    }

    #[test]
    fn preset_persist_is_one_undo_step() {
        let mut model = negs_app::model::Model::new(Default::default());
        let mut state = RetouchState::default();
        state.look.apply_preset(RetouchPreset::Portrait);
        state.persist_undoable(&mut model, "Retouch Preset");
        assert!(model.state.retouch.is_some());
        model.perform_undo();
        assert!(model.state.retouch.is_none());
    }
}
