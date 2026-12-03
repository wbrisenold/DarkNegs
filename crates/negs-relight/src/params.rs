//! Light and global Relight parameters.

use serde::{Deserialize, Serialize};

/// The three light types the reference offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LightKind {
    /// A bulb: spreads in every direction and fades with distance.
    #[default]
    Point,
    /// A bulb with a cone, aimed by a second handle.
    Spot,
    /// The sun: one direction, no falloff.
    Directional,
}

/// One virtual light.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Light {
    pub kind: LightKind,
    /// Colour in sRGB, 0…1 per channel (the panel's hex value, decoded).
    pub color: [f32; 3],
    /// 0…100. At 100 a surface facing the light gains 4.0 before falloff.
    pub intensity: f32,
    /// Point and spot placement in the frame, 0…1 from the top left.
    pub position: [f32; 2],
    /// Where a spot's beam points, 0…1 in the frame.
    pub aim: [f32; 2],
    /// Point and spot: 0 just in front of the scene, 100 behind it.
    pub depth: f32,
    /// Point and spot: 0…100, widening the distance over which light fades.
    pub falloff: f32,
    /// Directional and spot: degrees around the frame, 0…360.
    pub angle: f32,
    /// Directional and spot: degrees above the horizon, −180…180.
    pub elevation: f32,
    /// Spot: 0…100, which maps to a 5°…85° half angle.
    pub cone: f32,
    /// Spot: 0…100, softening the beam's edge.
    pub feather: f32,
    /// −100…100, shifting the colour warm or cool.
    pub temperature: f32,
    /// −100…100, shifting the colour toward green or magenta.
    pub tint: f32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            kind: LightKind::Point,
            color: [1.0, 1.0, 1.0],
            intensity: 40.0,
            position: [0.5, 0.5],
            aim: [0.5, 0.5],
            depth: 0.0,
            falloff: 30.0,
            angle: 135.0,
            elevation: 60.0,
            cone: 40.0,
            feather: 50.0,
            temperature: 0.0,
            tint: 0.0,
        }
    }
}

impl Light {
    /// Rejects values the reference's sliders cannot produce.
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("intensity", self.intensity),
            ("depth", self.depth),
            ("falloff", self.falloff),
            ("cone", self.cone),
            ("feather", self.feather),
            ("temperature", self.temperature),
            ("tint", self.tint),
            ("angle", self.angle),
            ("elevation", self.elevation),
        ] {
            if !value.is_finite() {
                return Err(format!("Relight light {name} is not finite"));
            }
        }
        if !(0.0..=100.0).contains(&self.intensity)
            || !(0.0..=100.0).contains(&self.depth)
            || !(0.0..=100.0).contains(&self.falloff)
            || !(0.0..=100.0).contains(&self.cone)
            || !(0.0..=100.0).contains(&self.feather)
        {
            return Err("Relight light settings are out of range".into());
        }
        if !(-100.0..=100.0).contains(&self.temperature) || !(-100.0..=100.0).contains(&self.tint) {
            return Err("Relight light colour shift is out of range".into());
        }
        if !(-180.0..=180.0).contains(&self.elevation) {
            return Err("Relight light elevation is out of range".into());
        }
        for value in self.position.into_iter().chain(self.aim).chain(self.color) {
            if !value.is_finite() {
                return Err("Relight light has a non-finite position or colour".into());
            }
        }
        if self.color.iter().any(|c| !(0.0..=1.0).contains(c)) {
            return Err("Relight light colour is out of range".into());
        }
        Ok(())
    }

    pub(crate) fn digest(&self, mut hash: u64) -> u64 {
        hash = mix(hash, self.kind as u64 as f32);
        hash = mix(hash, 0.0);
        for value in self
            .color
            .into_iter()
            .chain(self.position)
            .chain(self.aim)
            .chain([
                self.intensity,
                self.depth,
                self.falloff,
                self.angle,
                self.elevation,
                self.cone,
                self.feather,
                self.temperature,
                self.tint,
            ])
        {
            hash = mix(hash, value);
        }
        hash
    }
}

/// The whole tool: global light level, wrap, specular, shadows, and lights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    pub enabled: bool,
    /// −100…100; the scene starts at half brightness at the −50 default.
    pub ambient: f32,
    /// 0…100; how far light wraps around a surface.
    pub softness: f32,
    /// 0…100; specular highlights.
    pub shine: f32,
    /// Let the lights cast shadows.
    pub shadows: bool,
    /// 0…100; blur radius of the cast shadows.
    pub shadow_softness: f32,
    pub lights: Vec<Light>,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            enabled: false,
            ambient: -50.0,
            softness: 25.0,
            shine: 0.0,
            shadows: false,
            shadow_softness: 15.0,
            lights: Vec::new(),
        }
    }
}

impl Params {
    /// Off, or on with no lights: the render must be untouched.
    pub fn is_identity(&self) -> bool {
        !self.enabled || self.lights.is_empty()
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("ambient", self.ambient),
            ("softness", self.softness),
            ("shine", self.shine),
            ("shadow softness", self.shadow_softness),
        ] {
            if !value.is_finite() {
                return Err(format!("Relight {name} is not finite"));
            }
        }
        if !(-100.0..=100.0).contains(&self.ambient) {
            return Err("Relight ambient is out of range".into());
        }
        if !(0.0..=100.0).contains(&self.softness)
            || !(0.0..=100.0).contains(&self.shine)
            || !(0.0..=100.0).contains(&self.shadow_softness)
        {
            return Err("Relight settings are out of range".into());
        }
        for light in &self.lights {
            light.validate()?;
        }
        Ok(())
    }

    /// A stable hash for the render caches; equal settings, equal gain.
    pub fn digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for value in [
            self.enabled as u8 as f32,
            self.ambient,
            self.softness,
            self.shine,
            self.shadows as u8 as f32,
            self.shadow_softness,
            self.lights.len() as f32,
        ] {
            hash = mix(hash, value);
        }
        for light in &self.lights {
            hash = light.digest(hash);
        }
        hash
    }
}

/// FNV-1a over one value's bits.
pub(crate) fn mix(mut hash: u64, value: f32) -> u64 {
    for byte in value.to_bits().to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
