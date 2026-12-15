//! Local adjustment masks: the sidecar's `post.background_masks` as typed
//! layers, the brush raster, and the clone/heal patch a repair layer carries.
//!
//! The engine already reads every one of these fields. The app owns the
//! pixels while a mask is painted, then writes the same base64 PNG the Mac
//! writes, so preview and export sample one mask.

use std::sync::atomic::{AtomicU64, Ordering};

use image::{GrayImage, RgbImage};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::json;

pub const MASKS_PATH: &str = "post.background_masks";
pub const LEGACY_MASK_PATH: &str = "post.background_mask_png_base64";
pub const LEGACY_SELECTION_PATH: &str = "post.background_mask_selection";
pub const MAX_MASK_SIDE: u32 = 4096;
pub const MAX_MASK_PIXELS: u32 = 4_000_000;
pub const DEFAULT_MASK_SIDE: u32 = 1600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptMode { Point, Path, Box }

impl PromptMode {
    pub fn title(self) -> &'static str {
        match self {
            PromptMode::Point => "Point",
            PromptMode::Path => "Path",
            PromptMode::Box => "Box",
        }
    }
}

/// SAM click region size: one spot, or a larger box around the click.
pub const CLICK_LEVELS: [(&str, f32); 3] = [
    ("Small", 0.03),
    ("Medium", 0.08),
    ("Large", 0.18),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptPolarity { Add, Subtract }

impl PromptPolarity {
    pub fn title(self) -> &'static str {
        match self {
            PromptPolarity::Add => "Add",
            PromptPolarity::Subtract => "Subtract",
        }
    }

    pub fn label(self) -> i64 {
        match self {
            PromptPolarity::Add => 1,
            PromptPolarity::Subtract => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PromptState {
    pub mode: PromptMode,
    pub polarity: PromptPolarity,
    pub points: Vec<[f32; 2]>,
    /// One label per point: where each send click goes.
    pub labels: Vec<PromptPolarity>,
    /// Freehand path points, one label each via polarity at send time.
    pub path: Vec<[f32; 2]>,
    /// Polarity of the drawn path.
    pub path_polarity: PromptPolarity,
    pub box_start: Option<[f32; 2]>,
    pub box_end: Option<[f32; 2]>,
    /// 0 small, 1 medium, 2 large.
    pub level: u8,
    pub feather: f32,
    pub expand: i32,
}

impl Default for PromptState {
    fn default() -> Self {
        Self {
            mode: PromptMode::Point,
            polarity: PromptPolarity::Add,
            points: Vec::new(),
            labels: Vec::new(),
            path: Vec::new(),
            path_polarity: PromptPolarity::Add,
            box_start: None,
            box_end: None,
            level: 1,
            feather: 0.0,
            expand: 0,
        }
    }
}

impl PromptState {
    pub fn clear(&mut self) {
        self.points.clear();
        self.labels.clear();
        self.path.clear();
        self.box_start = None;
        self.box_end = None;
    }
    pub fn add_point(&mut self, point: [f32; 2]) {
        self.points.push(point);
        self.labels.push(self.polarity);
    }
    pub fn add_path_point(&mut self, point: [f32; 2]) {
        if self.path.is_empty() {
            self.path_polarity = self.polarity;
        }
        self.path.push(point);
    }
    pub fn set_box(&mut self, start: [f32; 2], end: [f32; 2]) { self.box_start = Some(start); self.box_end = Some(end); }
    pub fn has_prompts(&self) -> bool {
        !self.points.is_empty() || !self.path.is_empty() || self.box_start.is_some() || self.box_end.is_some()
    }
    pub fn level_fraction(&self) -> f32 {
        CLICK_LEVELS[(self.level as usize).min(CLICK_LEVELS.len() - 1)].1
    }
    pub fn level_title(&self) -> &'static str {
        CLICK_LEVELS[(self.level as usize).min(CLICK_LEVELS.len() - 1)].0
    }

    /// Box prompt for a click level when no box was drawn: a region around
    /// the last positive click, sized small, medium or large.
    pub fn auto_box(&self) -> Option<([f32; 2], [f32; 2])> {
        if self.box_start.is_some() && self.box_end.is_some() {
            return None;
        }
        let center = self
            .labels
            .iter()
            .rposition(|polarity| *polarity == PromptPolarity::Add)
            .and_then(|index| self.points.get(index).copied())
            .or_else(|| self.points.last().copied())
            .or_else(|| self.path.first().copied())?;
        let half = self.level_fraction() * 0.5;
        Some((
            [(center[0] - half).clamp(0.0, 1.0), (center[1] - half).clamp(0.0, 1.0)],
            [(center[0] + half).clamp(0.0, 1.0), (center[1] + half).clamp(0.0, 1.0)],
        ))
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// What generated a mask layer. The engine stores this in `selection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskSource {
    Brush,
    Subject,
    Background,
    Foreground,
    Other,
    /// Reads a Mac sidecar's people layer. No Linux control makes one:
    /// same model as Subject, so a second button would be the same mask.
    People,
    Sky,
    DepthNear,
    DepthMiddle,
    DepthFar,
    Heal,
}

impl MaskSource {
    pub const ALL: [MaskSource; 11] = [
        MaskSource::People,
        MaskSource::Subject,
        MaskSource::Background,
        MaskSource::Foreground,
        MaskSource::Other,
        MaskSource::Sky,
        MaskSource::Brush,
        MaskSource::DepthNear,
        MaskSource::DepthMiddle,
        MaskSource::DepthFar,
        MaskSource::Heal,
    ];

    pub fn key(self) -> &'static str {
        match self {
            MaskSource::Brush => "brush",
            MaskSource::Subject => "subject",
            MaskSource::Background => "background",
            MaskSource::Foreground => "foreground",
            MaskSource::Other => "other",
            MaskSource::People => "people",
            MaskSource::Sky => "sky",
            // The Mac's spelling (`depth_\(preset)` in `appendDepthMask`),
            // so a Mac reads a Linux depth layer as one.
            MaskSource::DepthNear => "depth_near",
            MaskSource::DepthMiddle => "depth_middle",
            MaskSource::DepthFar => "depth_far",
            MaskSource::Heal => "heal",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            MaskSource::Brush => "Brush",
            MaskSource::Subject => "Subject",
            MaskSource::Background => "Background",
            MaskSource::Foreground => "Foreground",
            MaskSource::Other => "Other objects",
            MaskSource::People => "People",
            MaskSource::Sky => "Sky",
            MaskSource::DepthNear => "Near",
            MaskSource::DepthMiddle => "Middle",
            MaskSource::DepthFar => "Far",
            MaskSource::Heal => "Heal",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "subject" => MaskSource::Subject,
            "background" => MaskSource::Background,
            "foreground" => MaskSource::Foreground,
            "other" => MaskSource::Other,
            "people" => MaskSource::People,
            "sky" => MaskSource::Sky,
            // `depth-near` is what an earlier Linux build wrote; both load.
            "depth_near" | "depth-near" => MaskSource::DepthNear,
            "depth_middle" | "depth-middle" => MaskSource::DepthMiddle,
            "depth_far" | "depth-far" => MaskSource::DepthFar,
            "heal" => MaskSource::Heal,
            _ => MaskSource::Brush,
        }
    }

    /// The AI model that produces this source; `None` for a painted mask.
    pub fn provider(self) -> Option<Provider> {
        match self {
            MaskSource::Subject
            | MaskSource::Background
            | MaskSource::Foreground
            | MaskSource::Other
            | MaskSource::People => Some(Provider::Segmentation),
            // Estimated in the app from colour and position; no model.
            MaskSource::Sky => None,
            MaskSource::DepthNear | MaskSource::DepthMiddle | MaskSource::DepthFar => Some(Provider::Depth),
            MaskSource::Brush | MaskSource::Heal => None,
        }
    }
}

/// Which on-device model a selection needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Segmentation,
    Depth,
}

/// One mask's four adjustments, the controls the Masks tab edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskField {
    Exposure,
    Temperature,
    Tint,
    Saturation,
    Feather,
    Expand,
}

impl MaskField {
    /// Per-mask adjustments.
    pub const ADJUST: [MaskField; 4] = [
        MaskField::Exposure,
        MaskField::Temperature,
        MaskField::Tint,
        MaskField::Saturation,
    ];
    /// Edge shaping: every layer takes these.
    pub const EDGE: [MaskField; 2] = [MaskField::Feather, MaskField::Expand];
    pub const ALL: [MaskField; 6] = [
        MaskField::Exposure,
        MaskField::Temperature,
        MaskField::Tint,
        MaskField::Saturation,
        MaskField::Feather,
        MaskField::Expand,
    ];

    pub fn title(self) -> &'static str {
        match self {
            MaskField::Exposure => "Exposure (EV)",
            MaskField::Temperature => "Temperature",
            MaskField::Tint => "Tint",
            MaskField::Saturation => "Saturation",
            MaskField::Feather => "Feather",
            MaskField::Expand => "Expand",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            MaskField::Exposure => "exposure_ev",
            MaskField::Temperature => "temperature",
            MaskField::Tint => "tint",
            MaskField::Saturation => "saturation",
            MaskField::Feather => "feather",
            MaskField::Expand => "expand",
        }
    }

    pub fn range(self) -> (f64, f64, f64) {
        match self {
            MaskField::Exposure => (-5.0, 5.0, 0.01),
            MaskField::Temperature => (-100.0, 100.0, 1.0),
            MaskField::Tint | MaskField::Saturation => (-100.0, 100.0, 1.0),
            MaskField::Feather => (0.0, 50.0, 0.5),
            MaskField::Expand => (-50.0, 50.0, 1.0),
        }
    }
}

/// Keys `MaskLayer` reads and writes itself. Every other key rides in
/// `extra`, so a Mac depth layer keeps its map and range through a Linux save.
const KNOWN_KEYS: [&str; 17] = [
    "id",
    "selection",
    "mask_png_base64",
    "exposure_ev",
    "temperature",
    "tint",
    "saturation",
    "feather",
    "expand",
    "luminance_range",
    "hue_range",
    "luminance_softness",
    "hue_softness",
    "hue_min_chroma",
    "inpaint_patch_png_base64",
    "inpaint_bounds",
    "inpaint_color_space",
];

/// Range parameter the Masks tab edits with a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeParam {
    LuminanceSoftness,
    HueSoftness,
    MinChroma,
}

impl RangeParam {
    pub fn title(self) -> &'static str {
        match self {
            RangeParam::LuminanceSoftness => "Luminance softness",
            RangeParam::HueSoftness => "Hue softness",
            RangeParam::MinChroma => "Saturation threshold",
        }
    }
    /// Stored units: low, high, step, default.
    pub fn range(self) -> (f32, f32, f32, f32) {
        match self {
            RangeParam::LuminanceSoftness => (0.005, 0.5, 0.005, 0.05),
            RangeParam::HueSoftness => (0.5, 90.0, 0.5, 12.0),
            RangeParam::MinChroma => (0.015, 0.2, 0.005, 0.03),
        }
    }
}

/// A mask layer as the sidecar stores it, with its PNG still encoded until a
/// painter or an overlay asks for the pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct MaskLayer {
    pub id: String,
    pub selection: String,
    pub png: String,
    pub exposure_ev: f32,
    pub temperature: f32,
    pub tint: f32,
    pub saturation: f32,
    pub feather: f32,
    pub expand: f32,
    /// Luminance band on 0..1 encoded luma; [0, 1] leaves it open.
    pub luminance_range: [f32; 2],
    /// Hue band in degrees 0..360; low > high wraps across 0°.
    pub hue_range: [f32; 2],
    /// Soft edge width of the luminance band, in luma units.
    pub luminance_softness: f32,
    /// Soft edge width of the hue band, in degrees.
    pub hue_softness: f32,
    /// Minimum chroma for the hue band.
    pub hue_min_chroma: f32,
    pub inpaint_png: String,
    pub inpaint_bounds: [f32; 4],
    pub inpaint_color_space: String,
    /// Fields this build does not read: `depth_map_png_base64`,
    /// `depth_lower`, `depth_upper`, `depth_base_mask_png_base64`,
    /// `depth_refinements_png_base64`, and anything newer.
    pub extra: Map<String, Value>,
}

/// One engine fill: points and radius as fractions of the long edge, the
/// units the retouch engine's `remove` takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EraseStroke {
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
    #[serde(default)]
    pub radius: f64,
}

impl Default for MaskLayer {
    fn default() -> Self {
        Self {
            id: new_id(),
            selection: MaskSource::Brush.key().into(),
            png: String::new(),
            exposure_ev: 0.0,
            temperature: 0.0,
            tint: 0.0,
            saturation: 0.0,
            feather: 0.0,
            expand: 0.0,
            luminance_range: [0.0, 1.0],
            hue_range: [0.0, 360.0],
            luminance_softness: 0.05,
            hue_softness: 12.0,
            hue_min_chroma: 0.03,
            inpaint_png: String::new(),
            inpaint_bounds: [0.0; 4],
            inpaint_color_space: String::new(),
            extra: Map::new(),
        }
    }
}

impl MaskLayer {
    pub fn source(&self) -> MaskSource {
        MaskSource::from_key(&self.selection)
    }

    pub fn name(&self) -> String {
        self.source().title().to_string()
    }

    /// The list label the Mac builds (`backgroundMaskLabels`):
    /// `1 · Subject`, `2 · Depth · Near`.
    pub fn label(&self, index: usize) -> String {
        let source = self.source();
        let title = match source {
            MaskSource::DepthNear | MaskSource::DepthMiddle | MaskSource::DepthFar => {
                format!("Depth · {}", source.title())
            }
            source => source.title().to_string(),
        };
        format!("{} · {title}", index + 1)
    }

    pub fn has_image(&self) -> bool {
        !self.png.is_empty()
    }

    pub fn has_patch(&self) -> bool {
        !self.inpaint_png.is_empty()
    }

    pub fn erase_strokes(&self) -> Vec<EraseStroke> {
        self.extra
            .get("erase_strokes")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default()
    }

    /// Keeps the strokes that made the patch, so an export reruns them at its
    /// own size. An empty list removes them, as a heal or clone patch does.
    pub fn set_erase_strokes(&mut self, strokes: &[(Vec<[f64; 2]>, f64)]) {
        if strokes.is_empty() {
            self.extra.remove("erase_strokes");
            return;
        }
        let value: Vec<EraseStroke> = strokes
            .iter()
            .map(|(points, radius)| EraseStroke { points: points.clone(), radius: *radius })
            .collect();
        if let Ok(value) = serde_json::to_value(value) {
            self.extra.insert("erase_strokes".into(), value);
        }
    }

    pub fn field(&self, field: MaskField) -> f32 {
        match field {
            MaskField::Exposure => self.exposure_ev,
            MaskField::Temperature => self.temperature,
            MaskField::Tint => self.tint,
            MaskField::Saturation => self.saturation,
            MaskField::Feather => self.feather,
            MaskField::Expand => self.expand,
        }
    }

    pub fn set_field(&mut self, field: MaskField, value: f32) {
        let value = if value.is_finite() { value } else { 0.0 };
        match field {
            MaskField::Exposure => self.exposure_ev = value.clamp(-5.0, 5.0),
            MaskField::Temperature => self.temperature = value.clamp(-100.0, 100.0),
            MaskField::Tint => self.tint = value.clamp(-100.0, 100.0),
            MaskField::Saturation => self.saturation = value.clamp(-100.0, 100.0),
            MaskField::Feather => self.feather = value.clamp(0.0, 50.0),
            MaskField::Expand => self.expand = value.clamp(-50.0, 50.0),
        }
    }

    pub fn corrections(&self) -> usize {
        MaskField::ADJUST.iter().filter(|field| self.field(**field) != 0.0).count()
    }

    pub fn set_luminance_range(&mut self, low: f32, high: f32) {
        let low = low.clamp(0.0, 1.0);
        let high = high.clamp(0.0, 1.0);
        self.luminance_range = [low.min(high), low.max(high)];
    }

    /// Keeps low > high as a wrap across 0°/360°.
    pub fn set_hue_range(&mut self, low: f32, high: f32) {
        self.hue_range = [low.clamp(0.0, 360.0), high.clamp(0.0, 360.0)];
    }

    pub fn has_range(&self) -> bool {
        self.luminance_range != [0.0, 1.0] || self.hue_range != [0.0, 360.0]
    }

    pub fn range_param(&self, param: RangeParam) -> f32 {
        match param {
            RangeParam::LuminanceSoftness => self.luminance_softness,
            RangeParam::HueSoftness => self.hue_softness,
            RangeParam::MinChroma => self.hue_min_chroma,
        }
    }

    pub fn set_range_param(&mut self, param: RangeParam, value: f32) {
        let value = if value.is_finite() { value } else { 0.0 };
        let (low, high, _, _) = param.range();
        let value = value.clamp(low, high);
        match param {
            RangeParam::LuminanceSoftness => self.luminance_softness = value,
            RangeParam::HueSoftness => self.hue_softness = value,
            RangeParam::MinChroma => self.hue_min_chroma = value,
        }
    }

    pub fn decode(&self) -> Option<GrayImage> {
        decode_mask(&self.png)
    }

    pub fn set_image(&mut self, image: &GrayImage) -> Result<(), String> {
        let image = bounded(image);
        self.png = encode_mask(&image)?;
        Ok(())
    }

    pub fn clear_image(&mut self) {
        self.png.clear();
    }

    pub fn invert(&mut self) -> Result<(), String> {
        let Some(mut image) = self.decode() else {
            return Err("This mask has no pixels yet.".into());
        };
        for pixel in image.pixels_mut() {
            pixel.0[0] = 255 - pixel.0[0];
        }
        self.set_image(&image)
    }

    fn from_value(value: &Value) -> Self {
        let object = value.as_object();
        let string = |key: &str| object.and_then(|o| o.get(key)).and_then(Value::as_str).unwrap_or("").to_string();
        let number = |key: &str| object.and_then(|o| o.get(key)).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let number_or = |key: &str, default: f32| {
            object.and_then(|o| o.get(key)).and_then(Value::as_f64).map_or(default, |v| v as f32)
        };
        let pair = |key: &str, default: [f32; 2]| {
            object
                .and_then(|o| o.get(key))
                .and_then(Value::as_array)
                .map(|values| {
                    let low = values.first().and_then(Value::as_f64).unwrap_or(default[0] as f64) as f32;
                    let high = values.get(1).and_then(Value::as_f64).unwrap_or(default[1] as f64) as f32;
                    [low, high]
                })
                .unwrap_or(default)
        };
        let bounds = object
            .and_then(|o| o.get("inpaint_bounds"))
            .and_then(Value::as_array)
            .map(|a| {
                let mut out = [0.0f32; 4];
                for (slot, value) in out.iter_mut().zip(a) {
                    *slot = value.as_f64().unwrap_or(0.0) as f32;
                }
                out
            })
            .unwrap_or([0.0; 4]);
        let mut extra = Map::new();
        if let Some(object) = object {
            for (key, value) in object {
                if !KNOWN_KEYS.contains(&key.as_str()) {
                    extra.insert(key.clone(), value.clone());
                }
            }
        }
        Self {
            id: string("id"),
            selection: object
                .and_then(|o| o.get("selection"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("brush")
                .to_string(),
            png: string("mask_png_base64"),
            exposure_ev: number("exposure_ev").clamp(-5.0, 5.0),
            temperature: number("temperature").clamp(-100.0, 100.0),
            tint: number("tint").clamp(-100.0, 100.0),
            saturation: number("saturation").clamp(-100.0, 100.0),
            feather: number("feather").clamp(0.0, 50.0),
            expand: number("expand").clamp(-50.0, 50.0),
            luminance_range: {
                let [low, high] = pair("luminance_range", [0.0, 1.0]);
                [low.clamp(0.0, 1.0), high.clamp(0.0, 1.0)]
            },
            hue_range: {
                let [low, high] = pair("hue_range", [0.0, 360.0]);
                [low.clamp(0.0, 360.0), high.clamp(0.0, 360.0)]
            },
            luminance_softness: number_or("luminance_softness", 0.05).clamp(0.005, 0.5),
            hue_softness: number_or("hue_softness", 12.0).clamp(0.5, 90.0),
            hue_min_chroma: number_or("hue_min_chroma", 0.03).clamp(0.015, 0.2),
            inpaint_png: string("inpaint_patch_png_base64"),
            inpaint_bounds: bounds,
            inpaint_color_space: string("inpaint_color_space"),
            extra,
        }
    }

    fn to_value(&self) -> Value {
        // Unknown keys first, so the fields this build owns win.
        let mut map = self.extra.clone();
        map.insert("id".into(), Value::String(self.id.clone()));
        map.insert("selection".into(), Value::String(self.selection.clone()));
        map.insert("mask_png_base64".into(), Value::String(self.png.clone()));
        map.insert("exposure_ev".into(), json::num(self.exposure_ev as f64));
        map.insert("temperature".into(), json::num(self.temperature as f64));
        map.insert("tint".into(), json::num(self.tint as f64));
        map.insert("saturation".into(), json::num(self.saturation as f64));
        map.insert("feather".into(), json::num(self.feather as f64));
        map.insert("expand".into(), json::num(self.expand as f64));
        map.insert(
            "luminance_range".into(),
            Value::Array(self.luminance_range.iter().map(|v| json::num(*v as f64)).collect()),
        );
        map.insert(
            "hue_range".into(),
            Value::Array(self.hue_range.iter().map(|v| json::num(*v as f64)).collect()),
        );
        map.insert("luminance_softness".into(), json::num(self.luminance_softness as f64));
        map.insert("hue_softness".into(), json::num(self.hue_softness as f64));
        map.insert("hue_min_chroma".into(), json::num(self.hue_min_chroma as f64));
        map.insert("inpaint_patch_png_base64".into(), Value::String(self.inpaint_png.clone()));
        map.insert(
            "inpaint_bounds".into(),
            Value::Array(self.inpaint_bounds.iter().map(|v| json::num(*v as f64)).collect()),
        );
        map.insert("inpaint_color_space".into(), Value::String(self.inpaint_color_space.clone()));
        Value::Object(map)
    }
}

/// The sidecar's layers in order, plus the selected layer the Masks tab
/// shows. Selection is a preference, not an edit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaskStack {
    pub layers: Vec<MaskLayer>,
}

impl MaskStack {
    pub fn load(params: &Value) -> Self {
        let mut layers: Vec<MaskLayer> = json::get(params, MASKS_PATH)
            .as_array()
            .map(|items| items.iter().map(MaskLayer::from_value).collect())
            .unwrap_or_default();
        // A sidecar written before independent masks has one legacy mask.
        if layers.is_empty() {
            let png = json::string(json::get(params, LEGACY_MASK_PATH)).to_string();
            if !png.is_empty() {
                let selection = json::string(json::get(params, LEGACY_SELECTION_PATH)).to_string();
                layers.push(MaskLayer {
                    id: "legacy".into(),
                    selection: if selection.is_empty() { "background".into() } else { selection },
                    png,
                    exposure_ev: json::number(json::get(params, "post.background_exposure_ev")) as f32,
                    temperature: json::number(json::get(params, "post.background_temperature")) as f32,
                    tint: json::number(json::get(params, "post.background_tint")) as f32,
                    saturation: json::number(json::get(params, "post.background_saturation")) as f32,
                    ..Default::default()
                });
            }
        }
        // Layers saved by earlier experiments may have no id; keep them
        // addressable without rewriting the sidecar.
        for (index, layer) in layers.iter_mut().enumerate() {
            if layer.id.is_empty() {
                layer.id = if index == 0 { "legacy".into() } else { format!("mask-{index}") };
            }
        }
        Self { layers }
    }

    pub fn write(&self, params: &mut Value) {
        let array = Value::Array(self.layers.iter().map(MaskLayer::to_value).collect());
        json::set(params, MASKS_PATH, array);
        // The legacy fields are the engine's fallback, not the current edit.
        // Clear them even when the last layer was removed, or the engine
        // would keep showing that pre-layer mask.
        json::set(params, LEGACY_MASK_PATH, Value::String(String::new()));
        json::set(params, LEGACY_SELECTION_PATH, Value::String(String::new()));
    }

    /// Active masks and repairs whose pixels cannot be read. Rendering them
    /// would silently drop the adjustment.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for layer in &self.layers {
            if !layer.png.is_empty() && layer.decode().is_none() {
                problems.push(format!("The mask “{}” has unreadable pixels.", layer.id));
            }
            if !layer.inpaint_png.is_empty() && decode_mask(&layer.inpaint_png).is_none() {
                problems.push(format!("The repair on “{}” has an unreadable patch.", layer.id));
            }
        }
        problems
    }

    pub fn layer(&self, id: &str) -> Option<&MaskLayer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn layer_mut(&mut self, id: &str) -> Option<&mut MaskLayer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    pub fn selected<'a>(&'a self, id: &str) -> Option<&'a MaskLayer> {
        self.layer(id).or_else(|| self.layers.last())
    }

    pub fn selected_mut<'a>(&'a mut self, id: &str) -> Option<&'a mut MaskLayer> {
        if let Some(index) = self.layers.iter().position(|layer| layer.id == id) {
            self.layers.get_mut(index)
        } else {
            self.layers.last_mut()
        }
    }

    pub fn add(&mut self, source: MaskSource, image: &GrayImage) -> Result<String, String> {
        let mut layer = MaskLayer {
            selection: source.key().into(),
            ..Default::default()
        };
        layer.set_image(image)?;
        let id = layer.id.clone();
        self.layers.push(layer);
        Ok(id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.layers.len();
        self.layers.retain(|layer| layer.id != id);
        self.layers.len() != before
    }

    /// Remove All Masks (`clearBackgroundMask`): every layer goes, and
    /// `write` clears the legacy fields with them.
    pub fn clear(&mut self) -> bool {
        let had = !self.layers.is_empty();
        self.layers.clear();
        had
    }

    /// The list labels, as the Mac's `backgroundMaskLabels` builds them.
    pub fn labels(&self) -> Vec<String> {
        self.layers.iter().enumerate().map(|(index, layer)| layer.label(index)).collect()
    }

    pub fn has_pixels(&self) -> bool {
        self.layers.iter().any(MaskLayer::has_image)
    }

    pub fn count(&self) -> usize {
        self.layers
            .iter()
            .map(|layer| 1 + layer.corrections() + layer.has_patch() as usize)
            .sum()
    }
}

/// A layer's visible summary, without decoding its PNG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaskSummary {
    pub id: String,
    pub name: String,
    pub source: MaskSource,
    pub has_image: bool,
    pub has_patch: bool,
    pub corrections: usize,
}

pub fn summaries(params: &Value) -> Vec<MaskSummary> {
    MaskStack::load(params)
        .layers
        .iter()
        .map(|layer| MaskSummary {
            id: layer.id.clone(),
            name: layer.name(),
            source: layer.source(),
            has_image: layer.has_image(),
            has_patch: layer.has_patch(),
            corrections: layer.corrections(),
        })
        .collect()
}

pub fn edit_count(params: &Value) -> usize {
    MaskStack::load(params).count()
}

/// A soft round brush. `radius` is in mask pixels; the edge fades over the
/// outer fifth so a painted mask does not show a hard stair step.
pub fn brush(image: &mut GrayImage, x: f32, y: f32, radius: f32, erase: bool, strength: u8) {
    if image.width() == 0 || image.height() == 0 || radius <= 0.0 {
        return;
    }
    let radius = radius.max(1.0);
    let feather = (radius * 0.2).max(1.0);
    let inner = (radius - feather).max(0.0);
    let x0 = (x - radius).floor().max(0.0) as u32;
    let y0 = (y - radius).floor().max(0.0) as u32;
    let x1 = (x + radius).ceil().min(image.width() as f32 - 1.0).max(0.0) as u32;
    let y1 = (y + radius).ceil().min(image.height() as f32 - 1.0).max(0.0) as u32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = px as f32 + 0.5 - x;
            let dy = py as f32 + 0.5 - y;
            let distance = dx.hypot(dy);
            if distance > radius {
                continue;
            }
            let coverage = if distance <= inner {
                1.0
            } else {
                ((radius - distance) / feather).clamp(0.0, 1.0)
            };
            let amount = (coverage * strength as f32 / 255.0 * 255.0).round() as u8;
            let pixel = &mut image.get_pixel_mut(px, py).0[0];
            *pixel = if erase {
                pixel.saturating_sub(amount)
            } else {
                pixel.saturating_add(amount)
            };
        }
    }
}

/// A line segment as a row of brush stamps, so a fast pointer leaves no gaps.
pub fn stroke(image: &mut GrayImage, from: (f32, f32), to: (f32, f32), radius: f32, erase: bool, strength: u8) {
    let distance = (to.0 - from.0).hypot(to.1 - from.1);
    let step = (radius * 0.35).max(1.0);
    let count = (distance / step).ceil().max(1.0) as usize;
    for i in 0..=count {
        let t = i as f32 / count as f32;
        brush(
            image,
            from.0 + (to.0 - from.0) * t,
            from.1 + (to.1 - from.1) * t,
            radius,
            erase,
            strength,
        );
    }
}

/// The smallest rectangle around the mask's non-zero pixels, padded enough
/// for a heal ring. Fractions of `width`/`height`.
pub fn bounds(image: &GrayImage, pad: f32) -> Option<[f32; 4]> {
    let (w, h) = (image.width(), image.height());
    if w == 0 || h == 0 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[0] > 0 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let padding = (pad * (x1 - x0).max(y1 - y0) as f32).max(2.0);
    let x0 = (x0 as f32 - padding).max(0.0);
    let y0 = (y0 as f32 - padding).max(0.0);
    let x1 = (x1 as f32 + padding).min(w as f32);
    let y1 = (y1 as f32 + padding).min(h as f32);
    Some([
        x0 as f32 / w as f32,
        y0 as f32 / h as f32,
        (x1 - x0) as f32 / w as f32,
        (y1 - y0) as f32 / h as f32,
    ])
}

/// One erase stroke per disconnected painted area, so erasing two objects
/// never paints over the space between them.
///
/// A stroke runs in horizontal passes across its area, joined end to end,
/// with a radius half the pass spacing. Points and radius are fractions of
/// the long edge: the retouch engine's brush units, so the same stroke lands
/// the same on the preview and on an export.
pub fn erase_strokes(mask: &GrayImage) -> (Vec<(Vec<[f64; 2]>, f64)>, usize) {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    if w < 2 || h < 2 {
        return (Vec::new(), 0);
    }
    // Label 4-connected painted areas. The brush has soft edges; 64 keeps the
    // faded rim out of the stroke.
    let mut labels = vec![0u32; w * h];
    let mut areas: Vec<(u32, usize, [u32; 4])> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if labels[start] != 0 || mask.as_raw()[start] <= 64 {
            continue;
        }
        let id = areas.len() as u32 + 1;
        let (x, y) = (start % w, start / w);
        let mut area = 0usize;
        let mut bounds = [x as u32, y as u32, x as u32 + 1, y as u32 + 1];
        labels[start] = id;
        stack.push(start);
        while let Some(index) = stack.pop() {
            area += 1;
            let (x, y) = (index % w, index / w);
            bounds[0] = bounds[0].min(x as u32);
            bounds[1] = bounds[1].min(y as u32);
            bounds[2] = bounds[2].max(x as u32 + 1);
            bounds[3] = bounds[3].max(y as u32 + 1);
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx >= w || ny >= h {
                    continue;
                }
                let next = ny * w + nx;
                if labels[next] == 0 && mask.as_raw()[next] > 64 {
                    labels[next] = id;
                    stack.push(next);
                }
            }
        }
        areas.push((id, area, bounds));
    }
    if areas.is_empty() {
        return (Vec::new(), 0);
    }
    // Drop only a one-pixel click: a small dab is still an object to erase.
    // A frame-relative floor would swallow a blemish on a large preview.
    areas.retain(|(_, area, _)| *area >= 4);
    areas.sort_by_key(|(_, area, _)| std::cmp::Reverse(*area));
    let skipped = areas.len().saturating_sub(6);
    areas.truncate(6);

    let long = w.max(h) as f32;
    let radius = (long * 0.02).clamp(3.0, long * 0.06);
    let mut strokes = Vec::new();
    for (id, _, bounds) in areas {
        let [x0, y0, x1, y1] = bounds;
        // A pass per brush diameter; cap the count so one call stays short.
        let step = radius.max((y1 - y0) as f32 / 240.0);
        let mut points: Vec<[f64; 2]> = Vec::new();
        let mut y = y0 as f32 + step * 0.5;
        let mut reverse = false;
        while y < y1 as f32 {
            let row = (y as usize).min(h - 1);
            let mut left = None;
            let mut right = 0usize;
            for x in x0 as usize..x1 as usize {
                if labels[row * w + x] == id {
                    left.get_or_insert(x);
                    right = x;
                }
            }
            if let Some(left) = left {
                let fy = row as f64 / h as f64;
                let (a, b) = (left as f64 / w as f64, (right + 1) as f64 / w as f64);
                if reverse {
                    points.push([b, fy]);
                    points.push([a, fy]);
                } else {
                    points.push([a, fy]);
                    points.push([b, fy]);
                }
                reverse = !reverse;
            }
            y += step;
        }
        if points.len() >= 2 {
            strokes.push((points, f64::from(radius / long)));
        }
    }
    (strokes, skipped)
}

/// The painted area's rectangle of `source`, encoded as a patch PNG. The
/// engine composites it through the mask, so the pixels outside the paint are
/// left alone.
pub fn patch_from_preview(
    source: &RgbImage,
    mask: &GrayImage,
    pad: f32,
    color_space: &str,
) -> Option<(String, [f32; 4], String)> {
    let bounds = bounds(mask, pad)?;
    let (w, h) = (source.width() as f32, source.height() as f32);
    if w < 1.0 || h < 1.0 {
        return None;
    }
    let x0 = (bounds[0] * w).floor().clamp(0.0, w - 1.0) as u32;
    let y0 = (bounds[1] * h).floor().clamp(0.0, h - 1.0) as u32;
    let cw = ((bounds[2] * w).round() as u32).max(1).min(source.width() - x0);
    let ch = ((bounds[3] * h).round() as u32).max(1).min(source.height() - y0);
    let patch = image::imageops::crop_imm(source, x0, y0, cw, ch).to_image();
    Some((encode_rgb(&patch).ok()?, bounds, color_space.into()))
}

/// Build a repair patch for a painted mask from the developed preview.
///
/// This follows RapidRAW's manual cleanup: search nearby for a clean source,
/// copy it into the mask's bounding box, and for Heal shift the source's
/// tone to the ring around the spot. The engine composites the patch through
/// the mask, so the area outside the painted stroke is left alone.
pub fn heal_patch(
    source: &RgbImage,
    mask: &GrayImage,
    heal: bool,
    color_space: &str,
) -> Option<(String, [f32; 4], String)> {
    let bounds = bounds(mask, 0.12)?;
    let (w, h) = (source.width() as f32, source.height() as f32);
    let bx = (bounds[0] * w).floor() as i32;
    let by = (bounds[1] * h).floor() as i32;
    let bw = ((bounds[2] * w).ceil() as i32).max(1);
    let bh = ((bounds[3] * h).ceil() as i32).max(1);
    let (bw, bh) = (bw.min(source.width() as i32 - bx), bh.min(source.height() as i32 - by));
    if bw <= 0 || bh <= 0 {
        return None;
    }
    let spot = (bw.max(bh) as f32).max(1.0);
    let search = (spot * 3.0).max((w.min(h)) * 0.06);
    let step = (spot / 32.0).max(1.0);
    let mut best: Option<(f64, i32, i32)> = None;
    let mut ring = vec![];
    let mask_at = |x: i32, y: i32| {
        let mx = ((bx + x) as f32 / w * mask.width() as f32).floor() as i32;
        let my = ((by + y) as f32 / h * mask.height() as f32).floor() as i32;
        let mx = mx.clamp(0, mask.width() as i32 - 1) as u32;
        let my = my.clamp(0, mask.height() as i32 - 1) as u32;
        mask.get_pixel(mx, my).0[0]
    };
    for y in 0..bh {
        for x in 0..bw {
            if mask_at(x, y) == 0 {
                ring.push((x, y));
            }
        }
    }
    let compare: Vec<(i32, i32)> = if ring.is_empty() {
        (0..bh).step_by(step.max(1.0) as usize).flat_map(|y| (0..bw).step_by(step.max(1.0) as usize).map(move |x| (x, y))).collect()
    } else {
        ring.into_iter().step_by((ring_len_step(bw, bh)).max(1)).collect()
    };
    let directions = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, 1),
        (1, -1),
        (-1, -1),
    ];
    for factor in [1.0f32, 0.5, 1.5] {
        for (dx, dy) in directions {
            let ox = bx + dx * (search * factor).ceil() as i32;
            let oy = by + dy * (search * factor).ceil() as i32;
            if ox < 0 || oy < 0 || ox + bw > source.width() as i32 || oy + bh > source.height() as i32 {
                continue;
            }
            let mut difference = 0.0f64;
            let mut count = 0u32;
            for &(x, y) in &compare {
                let a = source.get_pixel((bx + x) as u32, (by + y) as u32);
                let b = source.get_pixel((ox + x) as u32, (oy + y) as u32);
                for c in 0..3 {
                    difference += (a.0[c] as f64 - b.0[c] as f64).abs();
                }
                count += 1;
            }
            let score = difference / (count.max(1) as f64 * 3.0);
            if best.is_none_or(|(score_best, _, _)| score < score_best) {
                best = Some((score, ox, oy));
            }
        }
    }
    let (_, ox, oy) = best?;
    // Heal: the destination ring's mean minus the source ring's mean.
    let correction = if heal {
        let mut sum = [0.0f64; 3];
        let mut count = 0u32;
        for &(x, y) in &compare {
            let a = source.get_pixel((bx + x) as u32, (by + y) as u32);
            let b = source.get_pixel((ox + x) as u32, (oy + y) as u32);
            for c in 0..3 {
                sum[c] += a.0[c] as f64 - b.0[c] as f64;
            }
            count += 1;
        }
        if count == 0 {
            [0.0; 3]
        } else {
            sum.map(|v| (v / count as f64).clamp(-64.0, 64.0))
        }
    } else {
        [0.0; 3]
    };
    let mut patch = RgbImage::new(bw as u32, bh as u32);
    for y in 0..bh {
        for x in 0..bw {
            let p = source.get_pixel((ox + x) as u32, (oy + y) as u32);
            let mut out = [0u8; 3];
            for c in 0..3 {
                out[c] = (p.0[c] as f64 + correction[c]).round().clamp(0.0, 255.0) as u8;
            }
            patch.put_pixel(x as u32, y as u32, image::Rgb(out));
        }
    }
    let png = encode_rgb(&patch).ok()?;
    Some((png, bounds, color_space.to_string()))
}

fn ring_len_step(w: i32, h: i32) -> usize {
    (((w * h) as usize) / 512).max(1)
}

/// Decode, resize into the stored-mask budget, and encode a gray PNG.
pub fn encode_mask(image: &GrayImage) -> Result<String, String> {
    let image = bounded(image);
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageLuma8(image)
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(base64_encode(&png.into_inner()))
}

pub fn decode_mask(encoded: &str) -> Option<GrayImage> {
    if encoded.is_empty() {
        return None;
    }
    let bytes = base64_decode(encoded)?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?.to_luma8();
    (image.width() > 0 && image.height() > 0).then_some(image)
}

fn encode_rgb(image: &RgbImage) -> Result<String, String> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image.clone())
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(base64_encode(&png.into_inner()))
}

/// Layers that carry erase strokes, with their index in the sidecar array.
pub fn erase_stroke_layers(params: &Value) -> Vec<(usize, Vec<EraseStroke>)> {
    json::get(params, MASKS_PATH)
        .as_array()
        .map(|layers| {
            layers
                .iter()
                .enumerate()
                .filter_map(|(index, layer)| {
                    let strokes: Vec<EraseStroke> =
                        serde_json::from_value(layer.get("erase_strokes")?.clone()).ok()?;
                    (!strokes.is_empty()).then_some((index, strokes))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn has_erase_strokes(params: &Value) -> bool {
    !erase_stroke_layers(params).is_empty()
}

/// Pixel box an erase can change: the points with the engine's brush and LaMa
/// margin. Fractions are of the frame the patch is composited through.
pub fn stroke_box(strokes: &[EraseStroke], width: u32, height: u32) -> Option<[u32; 4]> {
    let (w, h) = (width as f64, height as f64);
    if w < 1.0 || h < 1.0 {
        return None;
    }
    let long = w.max(h);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for stroke in strokes {
        let pad = 2.5 * stroke.radius * long + 4.0;
        for [x, y] in &stroke.points {
            let px = x.clamp(0.0, 1.0) * w;
            let py = y.clamp(0.0, 1.0) * h;
            x0 = x0.min(px - pad);
            y0 = y0.min(py - pad);
            x1 = x1.max(px + pad);
            y1 = y1.max(py + pad);
        }
    }
    if ![x0, y0, x1, y1].iter().all(|value| value.is_finite()) || x1 <= x0 || y1 <= y0 {
        return None;
    }
    let x0 = x0.floor().max(0.0);
    let y0 = y0.floor().max(0.0);
    let x1 = x1.ceil().min(w);
    let y1 = y1.ceil().min(h);
    (x1 > x0 && y1 > y0).then(|| [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32])
}

/// A crop of `source` as a patch PNG and its normalized bounds.
pub fn patch_from_area(source: &RgbImage, area: [u32; 4], color_space: &str) -> Option<(String, [f32; 4], String)> {
    let (w, h) = (source.width(), source.height());
    if w == 0 || h == 0 {
        return None;
    }
    let x = area[0].min(w - 1);
    let y = area[1].min(h - 1);
    let cw = area[2].min(w - x);
    let ch = area[3].min(h - y);
    if cw == 0 || ch == 0 {
        return None;
    }
    let patch = image::imageops::crop_imm(source, x, y, cw, ch).to_image();
    let bounds = [
        x as f32 / w as f32,
        y as f32 / h as f32,
        cw as f32 / w as f32,
        ch as f32 / h as f32,
    ];
    Some((encode_rgb(&patch).ok()?, bounds, color_space.into()))
}

/// Keep a painted mask within the engine's display budget. Masks are sampled
/// by the renderer, so a preview-resolution mask is enough for a full export.
pub fn bounded(image: &GrayImage) -> GrayImage {
    let (w, h) = (image.width(), image.height());
    if w == 0 || h == 0 {
        return image.clone();
    }
    let by_side = (MAX_MASK_SIDE as f32 / w.max(h) as f32).min(1.0);
    let by_pixels = (MAX_MASK_PIXELS as f32 / (w as f32 * h as f32)).sqrt().min(1.0);
    let scale = by_side.min(by_pixels);
    if scale >= 1.0 {
        return image.clone();
    }
    image::imageops::resize(
        image,
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
        image::imageops::FilterType::Triangle,
    )
}

/// A blank mask at the photograph's aspect, no larger than the mask budget.
pub fn blank_for(width: u32, height: u32) -> GrayImage {
    let (w, h) = if width == 0 || height == 0 {
        (DEFAULT_MASK_SIDE, DEFAULT_MASK_SIDE)
    } else {
        (width, height)
    };
    let by_side = (MAX_MASK_SIDE as f32 / w.max(h) as f32).min(1.0);
    let by_pixels = (MAX_MASK_PIXELS as f32 / (w as f32 * h as f32)).sqrt().min(1.0);
    let scale = by_side.min(by_pixels).min(1.0);
    GrayImage::new((w as f32 * scale).round().max(1.0) as u32, (h as f32 * scale).round().max(1.0) as u32)
}

/// Shapes a mask as the engine does, for the overlay: grow or shrink, then
/// soften. Radius uses the long edge, so the overlay matches the render.
pub fn shape_mask(mask: &GrayImage, feather: f32, expand: f32) -> GrayImage {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    if w == 0 || h == 0 {
        return mask.clone();
    }
    let expand_radius = expand.clamp(-50.0, 50.0).abs().round() as usize;
    let feather_radius = feather.clamp(0.0, 50.0).round() as usize;
    if expand_radius == 0 && feather_radius == 0 {
        return mask.clone();
    }
    let mut values: Vec<f32> = mask.pixels().map(|p| p.0[0] as f32 / 255.0).collect();
    if expand_radius > 0 {
        let radius = expand_radius.min(50);
        let grow = expand > 0.0;
        let mut across = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut value = values[y * w + x];
                for xx in x.saturating_sub(radius)..=(x + radius).min(w - 1) {
                    value = if grow { value.max(values[y * w + xx]) } else { value.min(values[y * w + xx]) };
                }
                across[y * w + x] = value;
            }
        }
        let mut out = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut value = across[y.min(h - 1) * w + x];
                for yy in y.saturating_sub(radius)..=(y + radius).min(h - 1) {
                    value = if grow { value.max(across[yy * w + x]) } else { value.min(across[yy * w + x]) };
                }
                out[y * w + x] = value;
            }
        }
        values = out;
    }
    if feather_radius > 0 {
        let radius = feather_radius.min(50);
        for _ in 0..3 {
            let mut across = vec![0.0f32; w * h];
            for y in 0..h {
                for x in 0..w {
                    let lo = x.saturating_sub(radius);
                    let hi = (x + radius).min(w - 1);
                    let sum: f32 = values[y * w + lo..=y * w + hi].iter().sum();
                    across[y * w + x] = sum / (hi - lo + 1) as f32;
                }
            }
            let mut out = vec![0.0f32; w * h];
            for y in 0..h {
                let lo = y.saturating_sub(radius);
                let hi = (y + radius).min(h - 1);
                for x in 0..w {
                    let sum: f32 = (lo..=hi).map(|yy| across[yy * w + x]).sum();
                    out[y * w + x] = sum / (hi - lo + 1) as f32;
                }
            }
            values = out;
        }
    }
    let mut out = GrayImage::new(mask.width(), mask.height());
    for (index, value) in values.iter().enumerate() {
        out.put_pixel((index % w) as u32, (index / w) as u32, image::Luma([(value.clamp(0.0, 1.0) * 255.0).round() as u8]));
    }
    out
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    if edge1 <= edge0 {
        return if value < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much an sRGB byte colour falls inside the luma and hue bands, as the
/// engine gates the mask. Matches engine `range_coverage`.
pub fn range_coverage(
    rgb: [u8; 3],
    luminance_range: [f32; 2],
    hue_range: [f32; 2],
    luminance_softness: f32,
    hue_softness: f32,
    hue_min_chroma: f32,
) -> f32 {
    let [r, g, b] = rgb.map(|value| value as f32 / 255.0);
    let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
    let [low, high] = luminance_range;
    let luma_gate = if low <= 0.0 && high >= 1.0 {
        1.0
    } else {
        let soft = luminance_softness.max(0.001);
        smoothstep(low - soft, low, luma) * (1.0 - smoothstep(high, high + soft, luma))
    };
    if luma_gate <= 0.0 {
        return 0.0;
    }
    let [hue_low, hue_high] = hue_range;
    if hue_low <= 0.0 && hue_high >= 360.0 {
        return luma_gate;
    }
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    let chroma_gate = if hue_min_chroma <= 0.0 { 1.0 } else { smoothstep(0.0, hue_min_chroma, chroma) };
    if chroma <= 1e-6 {
        return 0.0;
    }
    let mut hue = if max == r {
        (g - b) / chroma
    } else if max == g {
        2.0 + (b - r) / chroma
    } else {
        4.0 + (r - g) / chroma
    };
    hue = (hue * 60.0).rem_euclid(360.0);
    let width = if hue_high >= hue_low { hue_high - hue_low } else { 360.0 - hue_low + hue_high };
    let offset = (hue - hue_low).rem_euclid(360.0);
    let distance = if offset <= width { 0.0 } else { (offset - width).min(360.0 - offset) };
    let hue_gate = 1.0 - smoothstep(0.0, hue_softness.max(0.01), distance);
    luma_gate * hue_gate * chroma_gate
}

pub fn new_id() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("mask-{now:x}-{:x}", NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

/// Standard base64, implemented here so the shared app keeps no extra codec
/// dependency for one sidecar field.
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut quartet = [0u8; 4];
    let mut count = 0usize;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            b'\n' | b'\r' | b'\t' | b' ' => continue,
            _ => return None,
        };
        quartet[count] = value;
        count += 1;
        if count == 4 {
            out.push((quartet[0] << 2) | (quartet[1] >> 4));
            if quartet[2] != 64 {
                out.push((quartet[1] << 4) | (quartet[2] >> 2));
            }
            if quartet[3] != 64 {
                out.push((quartet[2] << 6) | quartet[3]);
            }
            count = 0;
        }
    }
    (count == 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(pixels: &[u8], w: u32, h: u32) -> GrayImage {
        GrayImage::from_raw(w, h, pixels.to_vec()).unwrap()
    }

    #[test]
    fn png_round_trip_keeps_pixels() {
        let image = mask(&[0, 64, 255, 128], 2, 2);
        let encoded = encode_mask(&image).unwrap();
        assert_eq!(decode_mask(&encoded).unwrap(), image);
    }

    #[test]
    fn base64_round_trip_and_rejects_junk() {
        for bytes in [b"".as_slice(), b"a", b"ab", b"abc", b"abcd", b"\0\xff\x10"] {
            assert_eq!(base64_decode(&base64_encode(bytes)).unwrap(), bytes);
        }
        assert!(base64_decode("!!!!").is_none());
    }

    #[test]
    fn brush_adds_and_erases_with_a_soft_edge() {
        let mut image = mask(&[0; 64], 8, 8);
        brush(&mut image, 4.0, 4.0, 3.0, false, 255);
        assert_eq!(image.get_pixel(4, 4).0[0], 255);
        assert!(image.get_pixel(6, 4).0[0] < 255);
        brush(&mut image, 4.0, 4.0, 3.0, true, 255);
        assert_eq!(image.get_pixel(4, 4).0[0], 0);
    }

    #[test]
    fn layer_round_trips_through_sidecar_json() {
        let mut stack = MaskStack::default();
        let id = stack.add(MaskSource::Subject, &mask(&[0, 255], 2, 1)).unwrap();
        stack.layer_mut(&id).unwrap().set_field(MaskField::Exposure, 1.5);
        assert_eq!(stack.layer(&id).unwrap().corrections(), 1);
        let mut params = Value::Object(Map::new());
        stack.write(&mut params);
        let loaded = MaskStack::load(&params);
        assert_eq!(loaded.layers.len(), 1);
        assert_eq!(loaded.layer(&id).unwrap().exposure_ev, 1.5);
        assert_eq!(loaded.layer(&id).unwrap().decode().unwrap(), mask(&[0, 255], 2, 1));
    }

    #[test]
    fn unreadable_mask_pixels_are_named() {
        let mut stack = MaskStack::default();
        stack.layers.push(MaskLayer { id: "m".into(), png: "not a png".into(), ..Default::default() });
        assert!(stack.problems().iter().any(|p| p.contains("unreadable pixels")), "{:?}", stack.problems());
        stack.layers[0].png.clear();
        stack.layers[0].inpaint_png = "not a png".into();
        assert!(stack.problems().iter().any(|p| p.contains("unreadable patch")), "{:?}", stack.problems());
    }

    #[test]
    fn legacy_mask_loads_as_one_layer() {
        let mut params = Value::Object(Map::new());
        json::set(
            &mut params,
            LEGACY_MASK_PATH,
            Value::String(encode_mask(&mask(&[255, 0], 2, 1)).unwrap()),
        );
        json::set(&mut params, LEGACY_SELECTION_PATH, Value::String("subject".into()));
        let stack = MaskStack::load(&params);
        assert_eq!(stack.layers.len(), 1);
        assert_eq!(stack.layers[0].source(), MaskSource::Subject);
        assert_eq!(stack.layers[0].id, "legacy");
    }

    /// A photo-sized frame with texture, one painted spot: the patch is
    /// copied from clean pixels the same frame has room for.
    #[test]
    fn heal_patch_keeps_the_painted_area_and_finds_a_source() {
        let mut source = RgbImage::new(256, 256);
        for y in 0..256 {
            for x in 0..256 {
                let tone = ((x / 4 + y / 4) % 2 * 40 + 80) as u8;
                source.put_pixel(x, y, image::Rgb([tone, 120, 90]));
            }
        }
        let mut spot = GrayImage::new(256, 256);
        for y in 120..124 {
            for x in 120..124 {
                spot.put_pixel(x, y, image::Luma([255]));
            }
        }
        let (png, bounds, space) = heal_patch(&source, &spot, false, "sRGB").expect("source found");
        assert!(!png.is_empty());
        assert_eq!(space, "sRGB");
        assert!(bounds[2] > 0.0 && bounds[3] > 0.0);
        assert!(bounds[2] < 1.0 && bounds[3] < 1.0, "patch is the spot and its ring, not the frame");
        let patch = image::load_from_memory_with_format(&base64_decode(&png).unwrap(), image::ImageFormat::Png).unwrap().to_rgb8();
        assert!(patch.pixels().any(|p| p.0 != [0, 0, 0]), "patch carries frame pixels");
    }

    /// A Mac depth layer keeps its map and range through a Linux load and
    /// save: this build does not read them, so it must not drop them.
    #[test]
    fn depth_fields_survive_a_linux_round_trip() {
        let mut params = Value::Object(Map::new());
        json::set(
            &mut params,
            MASKS_PATH,
            Value::Array(vec![Value::Object(Map::from_iter([
                ("id".to_string(), Value::String("d1".into())),
                ("selection".to_string(), Value::String("depth_near".into())),
                ("mask_png_base64".to_string(), Value::String(encode_mask(&mask(&[0, 255], 2, 1)).unwrap())),
                ("depth_map_png_base64".to_string(), Value::String("MAP".into())),
                ("depth_base_mask_png_base64".to_string(), Value::String("BASE".into())),
                ("depth_refinements_png_base64".to_string(), Value::String("REF".into())),
                ("depth_lower".to_string(), json::num(0.66)),
                ("depth_upper".to_string(), json::num(1.0)),
                ("exposure_ev".to_string(), json::num(0.5)),
            ]))]),
        );
        let stack = MaskStack::load(&params);
        assert_eq!(stack.layers[0].source(), MaskSource::DepthNear);
        let mut written = Value::Object(Map::new());
        stack.write(&mut written);
        let layer = &json::get(&written, MASKS_PATH).as_array().unwrap()[0];
        assert_eq!(layer["depth_map_png_base64"], Value::String("MAP".into()));
        assert_eq!(layer["depth_base_mask_png_base64"], Value::String("BASE".into()));
        assert_eq!(layer["depth_refinements_png_base64"], Value::String("REF".into()));
        assert_eq!(layer["depth_lower"], json::num(0.66));
        assert_eq!(layer["depth_upper"], json::num(1.0));
        assert_eq!(layer["exposure_ev"], json::num(0.5));
    }

    #[test]
    fn labels_read_as_the_mac_lists_them() {
        let mut stack = MaskStack::default();
        stack.add(MaskSource::Subject, &mask(&[0, 255], 2, 1)).unwrap();
        stack.add(MaskSource::DepthNear, &mask(&[0, 255], 2, 1)).unwrap();
        stack.add(MaskSource::Brush, &mask(&[0, 255], 2, 1)).unwrap();
        assert_eq!(stack.labels(), ["1 · Subject", "2 · Depth · Near", "3 · Brush"]);
    }

    #[test]
    fn remove_all_clears_layers_and_legacy_fields() {
        let mut stack = MaskStack::default();
        stack.add(MaskSource::Subject, &mask(&[0, 255], 2, 1)).unwrap();
        stack.add(MaskSource::Brush, &mask(&[0, 255], 2, 1)).unwrap();
        let mut params = Value::Object(Map::new());
        json::set(&mut params, LEGACY_MASK_PATH, Value::String("old".into()));
        assert!(stack.clear());
        assert!(!stack.clear(), "nothing left to clear");
        stack.write(&mut params);
        assert_eq!(json::get(&params, MASKS_PATH).as_array().map(Vec::len), Some(0));
        assert_eq!(json::string(json::get(&params, LEGACY_MASK_PATH)), "");
        assert_eq!(json::string(json::get(&params, LEGACY_SELECTION_PATH)), "");
    }

    #[test]
    fn erase_strokes_cover_each_painted_area_once() {
        let mut pixels = vec![0u8; 64 * 64];
        for y in 10..20 {
            for x in 5..15 {
                pixels[y * 64 + x] = 255;
            }
        }
        for y in 40..50 {
            for x in 45..55 {
                pixels[y * 64 + x] = 255;
            }
        }
        let (strokes, skipped) = erase_strokes(&mask(&pixels, 64, 64));
        assert_eq!(strokes.len(), 2, "one stroke per painted object");
        assert_eq!(skipped, 0);
        for (points, radius) in &strokes {
            assert!(points.len() >= 2);
            assert!(*radius > 0.0 && *radius < 0.2, "{radius}");
            assert!(points.iter().flatten().all(|value| (0.0..=1.0).contains(value)));
        }
        // Each stroke stays over its own painted area, never across the gap.
        let mut spans: Vec<(f64, f64)> = strokes
            .iter()
            .map(|(points, _)| {
                let xs: Vec<f64> = points.iter().map(|point| point[0]).collect();
                (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max))
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(spans[0].1 < 0.35, "first area's stroke stays left: {spans:?}");
        assert!(spans[1].0 > 0.60, "second area's stroke stays right: {spans:?}");
    }

    #[test]
    fn erase_strokes_ignore_an_empty_mask() {
        assert!(erase_strokes(&mask(&[0; 100], 10, 10)).0.is_empty());
    }

    /// A blemish is small. A frame-relative speck floor on a 1024 px mask
    /// used to swallow this dab, so Erase said "Nothing painted".
    #[test]
    fn a_small_dab_on_a_large_mask_makes_a_stroke() {
        let (w, h) = (1024usize, 683usize);
        let mut pixels = vec![0u8; w * h];
        for y in 300..312 {
            for x in 500..512 {
                pixels[y * w + x] = 255;
            }
        }
        let (strokes, skipped) = erase_strokes(&mask(&pixels, w as u32, h as u32));
        assert_eq!(strokes.len(), 1, "a 12 px dab is an object");
        assert_eq!(skipped, 0);
    }

    #[test]
    fn areas_past_the_six_that_run_are_reported() {
        let mut pixels = vec![0u8; 64 * 64];
        for i in 0..8usize {
            let x = 4 + (i % 4) * 14;
            let y = 4 + (i / 4) * 14;
            for dy in 0..3 {
                for dx in 0..3 {
                    pixels[(y + dy) * 64 + x + dx] = 255;
                }
            }
        }
        let (strokes, skipped) = erase_strokes(&mask(&pixels, 64, 64));
        assert_eq!(strokes.len(), 6);
        assert_eq!(skipped, 2, "the rest are named, not hidden");
    }

    #[test]
    fn a_patch_covers_the_painted_area() {
        let source = RgbImage::from_fn(100, 80, |x, y| image::Rgb([x as u8, y as u8, 10]));
        let mut pixels = vec![0u8; 100 * 80];
        for y in 30..40 {
            for x in 20..30 {
                pixels[y * 100 + x] = 255;
            }
        }
        let (png, bounds, space) = patch_from_preview(&source, &mask(&pixels, 100, 80), 0.0, "sRGB").unwrap();
        assert!(!png.is_empty());
        assert!((0.18..=0.22).contains(&bounds[0]), "{bounds:?}");
        assert_eq!(space, "sRGB");
    }

    /// A painted area covering the frame leaves nowhere to copy from: no
    /// patch, no panic. The caller reports it (`Model::heal_mask`).
    #[test]
    fn heal_patch_without_room_to_search_reports_none() {
        let source = RgbImage::from_pixel(32, 32, image::Rgb([100, 100, 100]));
        let spot = GrayImage::from_pixel(32, 32, image::Luma([255]));
        assert!(heal_patch(&source, &spot, false, "sRGB").is_none());
        assert!(heal_patch(&source, &spot, true, "sRGB").is_none(), "heal needs the same room");
    }

    /// Erase keeps its strokes beside the patch, so export reruns the fill at
    /// export size.
    #[test]
    fn erase_strokes_round_trip_with_a_layer() {
        let mut layer = MaskLayer::default();
        layer.set_image(&mask(&[255; 64], 8, 8)).unwrap();
        layer.set_erase_strokes(&[(vec![[0.25, 0.5], [0.75, 0.5]], 0.02)]);
        let mut stack = MaskStack::default();
        stack.layers.push(layer);
        let mut params = serde_json::json!({});
        stack.write(&mut params);
        assert!(has_erase_strokes(&params));
        let loaded = MaskStack::load(&params);
        assert_eq!(
            loaded.layers[0].erase_strokes(),
            vec![EraseStroke { points: vec![[0.25, 0.5], [0.75, 0.5]], radius: 0.02 }]
        );
        assert_eq!(erase_stroke_layers(&params).len(), 1);
    }

    #[test]
    fn clearing_the_strokes_leaves_no_erase() {
        let mut layer = MaskLayer::default();
        layer.set_erase_strokes(&[(vec![[0.5, 0.5]], 0.02)]);
        layer.set_erase_strokes(&[]);
        assert!(layer.erase_strokes().is_empty());
    }

    #[test]
    fn the_stroke_box_covers_the_brush_margin() {
        let strokes = [EraseStroke { points: vec![[0.5, 0.5]], radius: 0.02 }];
        assert_eq!(stroke_box(&strokes, 100, 80), Some([41, 31, 18, 18]));
    }

    #[test]
    fn a_full_size_patch_keeps_its_normalized_place() {
        let source = RgbImage::from_fn(400, 300, |x, y| image::Rgb([x as u8, y as u8, 5]));
        let (png, bounds, space) = patch_from_area(&source, [100, 75, 200, 150], "Display P3").unwrap();
        assert_eq!(bounds, [0.25, 0.25, 0.5, 0.5]);
        assert_eq!(space, "Display P3");
        let patch = image::load_from_memory(&base64_decode(&png).unwrap()).unwrap().to_rgb8();
        assert_eq!(patch.dimensions(), (200, 150));
        assert_eq!(patch.get_pixel(0, 0), &image::Rgb([100, 75, 5]));
    }
}
