//! Local adjustment masks: the sidecar's `post.background_masks` as typed
//! layers, the brush raster, and the clone/heal patch a repair layer carries.
//!
//! The engine already reads every one of these fields. The app owns the
//! pixels while a mask is painted, then writes the same base64 PNG the Mac
//! writes, so preview and export sample one mask.

use std::sync::atomic::{AtomicU64, Ordering};

use image::{GrayImage, RgbImage};
use serde_json::{Map, Value};

use crate::json;

pub const MASKS_PATH: &str = "post.background_masks";
pub const LEGACY_MASK_PATH: &str = "post.background_mask_png_base64";
pub const LEGACY_SELECTION_PATH: &str = "post.background_mask_selection";
pub const MAX_MASK_SIDE: u32 = 4096;
pub const MAX_MASK_PIXELS: u32 = 4_000_000;
pub const DEFAULT_MASK_SIDE: u32 = 1600;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// What generated a mask layer. The engine stores this in `selection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskSource {
    Brush,
    Subject,
    Background,
    Foreground,
    Other,
    People,
    DepthNear,
    DepthMiddle,
    DepthFar,
    Heal,
}

impl MaskSource {
    pub const ALL: [MaskSource; 10] = [
        MaskSource::Subject,
        MaskSource::Background,
        MaskSource::Foreground,
        MaskSource::Other,
        MaskSource::People,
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
}

impl MaskField {
    pub const ALL: [MaskField; 4] = [
        MaskField::Exposure,
        MaskField::Temperature,
        MaskField::Tint,
        MaskField::Saturation,
    ];

    pub fn title(self) -> &'static str {
        match self {
            MaskField::Exposure => "Exposure (EV)",
            MaskField::Temperature => "Temperature",
            MaskField::Tint => "Tint",
            MaskField::Saturation => "Saturation",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            MaskField::Exposure => "exposure_ev",
            MaskField::Temperature => "temperature",
            MaskField::Tint => "tint",
            MaskField::Saturation => "saturation",
        }
    }

    pub fn range(self) -> (f64, f64, f64) {
        match self {
            MaskField::Exposure => (-5.0, 5.0, 0.01),
            MaskField::Temperature => (-100.0, 100.0, 1.0),
            MaskField::Tint | MaskField::Saturation => (-100.0, 100.0, 1.0),
        }
    }
}

/// Keys `MaskLayer` reads and writes itself. Every other key rides in
/// `extra`, so a Mac depth layer keeps its map and range through a Linux save.
const KNOWN_KEYS: [&str; 10] = [
    "id",
    "selection",
    "mask_png_base64",
    "exposure_ev",
    "temperature",
    "tint",
    "saturation",
    "inpaint_patch_png_base64",
    "inpaint_bounds",
    "inpaint_color_space",
];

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
    pub inpaint_png: String,
    pub inpaint_bounds: [f32; 4],
    pub inpaint_color_space: String,
    /// Fields this build does not read: `depth_map_png_base64`,
    /// `depth_lower`, `depth_upper`, `depth_base_mask_png_base64`,
    /// `depth_refinements_png_base64`, and anything newer.
    pub extra: Map<String, Value>,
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

    pub fn field(&self, field: MaskField) -> f32 {
        match field {
            MaskField::Exposure => self.exposure_ev,
            MaskField::Temperature => self.temperature,
            MaskField::Tint => self.tint,
            MaskField::Saturation => self.saturation,
        }
    }

    pub fn set_field(&mut self, field: MaskField, value: f32) {
        let value = if value.is_finite() { value } else { 0.0 };
        match field {
            MaskField::Exposure => self.exposure_ev = value.clamp(-5.0, 5.0),
            MaskField::Temperature => self.temperature = value.clamp(-100.0, 100.0),
            MaskField::Tint => self.tint = value.clamp(-100.0, 100.0),
            MaskField::Saturation => self.saturation = value.clamp(-100.0, 100.0),
        }
    }

    pub fn corrections(&self) -> usize {
        MaskField::ALL.iter().filter(|field| self.field(**field) != 0.0).count()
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

    /// A painted area covering the frame leaves nowhere to copy from: no
    /// patch, no panic. The caller reports it (`Model::heal_mask`).
    #[test]
    fn heal_patch_without_room_to_search_reports_none() {
        let source = RgbImage::from_pixel(32, 32, image::Rgb([100, 100, 100]));
        let spot = GrayImage::from_pixel(32, 32, image::Luma([255]));
        assert!(heal_patch(&source, &spot, false, "sRGB").is_none());
        assert!(heal_patch(&source, &spot, true, "sRGB").is_none(), "heal needs the same room");
    }
}
