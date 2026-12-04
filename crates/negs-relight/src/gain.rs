//! Shading pass: map and lights into a small per-channel gain.

use crate::color::light_colour;
use crate::map::Map;
use crate::params::{Light, LightKind, Params};

/// Gain pass never runs wider than this on its long side; caller samples it
/// bilinearly, which keeps dragging a light interactive.
pub const WORK_LONG_SIDE: usize = 512;

/// How far in front of the surface plane a point or spot light sits at Depth
/// 0, in long sides of the frame; Depth 100 puts it the same distance behind.
/// A whole long side made distance (and so attenuation) almost constant across
/// the frame, turning every light into a small overall brightness change
/// rather than a lamp with falloff.
pub(crate) const FRONT_DEPTH: f32 = 0.25;

/// How far Depth 100 puts the lamp behind the surface plane, in long sides.
/// Upstream's `depth / 100 * 1.25 - 0.25`, with the sign turned for our
/// normals: +Z points at the camera, so a lamp behind has negative Z.
pub(crate) const DEPTH_REACH: f32 = 1.25;

/// Shadow ray steps toward its light.
const SHADOW_STEPS: usize = 24;
/// Shadow ray reach along the frame, in frame widths.
const SHADOW_REACH: f32 = 0.35;
/// Reference "blocked" band: sample this much nearer than the pixel casts a
/// shadow, one further in front does not.
const SHADOW_NEAR: f32 = 0.01;
const SHADOW_FAR: f32 = 0.3;

/// Per-pixel multiplier for linear scene RGB.
#[derive(Clone, Debug, PartialEq)]
pub struct Gain {
    width: usize,
    height: usize,
    values: Vec<[f32; 3]>,
}

impl Gain {
    /// Shade the map. `long_side_cap` bounds work resolution; pass never
    /// exceeds [`WORK_LONG_SIDE`].
    pub fn compute(params: &Params, map: &Map, long_side_cap: usize) -> Self {
        if params.is_identity() {
            return Self {
                width: 1,
                height: 1,
                values: vec![[1.0, 1.0, 1.0]],
            };
        }
        let cap = long_side_cap.clamp(1, WORK_LONG_SIDE);
        let (width, height) = fit(map.width(), map.height(), cap);
        let aspect = width as f32 / height as f32;

        let shadow_planes: Vec<Option<Vec<f32>>> = params
            .lights
            .iter()
            .map(|light| {
                params
                    .shadows
                    .then(|| shadow_plane(params, light, map, width, height, aspect))
            })
            .collect();

        let ambient = 2f32.powf(params.ambient / 50.0);
        let softness = params.softness / 100.0;
        let shine = params.shine / 100.0;
        let exponent = 8.0 + 56.0 * (1.0 - softness);
        let view = [0.0f32, 0.0, 1.0];

        let mut values = vec![[0.0f32; 3]; width * height];
        for y in 0..height {
            let v = (y as f32 + 0.5) / height as f32;
            for x in 0..width {
                let u = (x as f32 + 0.5) / width as f32;
                let (normal, _) = map.sample(u, v);
                let mut gain = [ambient, ambient, ambient];
                for (index, light) in params.lights.iter().enumerate() {
                    let shade = light_at(light, u, v, aspect);
                    let diffuse = ((dot(normal, shade.toward) + softness) / (1.0 + softness)).max(0.0);
                    let half = normalise([
                        shade.toward[0] + view[0],
                        shade.toward[1] + view[1],
                        shade.toward[2] + view[2],
                    ]);
                    let specular = dot(normal, half).max(0.0).powf(exponent) * shine * 2.0;
                    let mut weight =
                        (diffuse + specular) * shade.attenuation * 4.0 * (light.intensity / 100.0);
                    if let Some(plane) = &shadow_planes[index] {
                        weight *= plane[y * width + x];
                    }
                    if weight > 0.0 {
                        let colour = light_colour(light.color, light.temperature, light.tint);
                        for channel in 0..3 {
                            gain[channel] += colour[channel] * weight;
                        }
                    }
                }
                values[y * width + x] = gain;
            }
        }
        Self {
            width,
            height,
            values,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn values(&self) -> &[[f32; 3]] {
        &self.values
    }

    /// Bilinear gain at normalised coords, clamped at the edges.
    pub fn at(&self, u: f32, v: f32) -> [f32; 3] {
        if self.width == 1 && self.height == 1 {
            return self.values[0];
        }
        let u = if u.is_finite() { u.clamp(0.0, 1.0) } else { 0.5 };
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        let fx = u * (self.width - 1) as f32;
        let fy = v * (self.height - 1) as f32;
        let x = (fx.floor() as usize).min(self.width - 1);
        let y = (fy.floor() as usize).min(self.height - 1);
        let x1 = (x + 1).min(self.width - 1);
        let y1 = (y + 1).min(self.height - 1);
        let (wx, wy) = (fx - x as f32, fy - y as f32);
        let sample = |x: usize, y: usize| self.values[y * self.width + x];
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        [0, 1, 2].map(|c| {
            lerp(
                lerp(sample(x, y)[c], sample(x1, y)[c], wx),
                lerp(sample(x, y1)[c], sample(x1, y1)[c], wx),
                wy,
            )
        })
    }
}

struct Shade {
    /// Unit vector from surface toward light.
    toward: [f32; 3],
    /// Distance falloff times spot cone.
    attenuation: f32,
}

fn light_at(light: &Light, u: f32, v: f32, aspect: f32) -> Shade {
    match light.kind {
        LightKind::Directional => Shade {
            toward: direction(light.angle, light.elevation),
            attenuation: 1.0,
        },
        LightKind::Point | LightKind::Spot => {
            let surface = planar(u, v, aspect);
            let source = planar(light.position[0], light.position[1], aspect);
            let z = FRONT_DEPTH - DEPTH_REACH * (light.depth / 100.0);
            let delta = [source[0] - surface[0], source[1] - surface[1], z];
            let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            let toward = if distance > 1e-6 {
                [delta[0] / distance, delta[1] / distance, delta[2] / distance]
            } else {
                [0.0, 0.0, 1.0]
            };
            let radius = 0.05 + 1.45 * (light.falloff / 100.0);
            let mut attenuation = radius * radius / (radius * radius + distance * distance);
            if light.kind == LightKind::Spot {
                attenuation *= cone(light, surface, z, aspect);
            }
            Shade {
                toward,
                attenuation,
            }
        }
    }
}

/// Spot cone: 5°…85° half angle, softened by Feather.
fn cone(light: &Light, surface: [f32; 2], z: f32, aspect: f32) -> f32 {
    let source = planar(light.position[0], light.position[1], aspect);
    let aim = planar(light.aim[0], light.aim[1], aspect);
    let axis = normalise([aim[0] - source[0], aim[1] - source[1], -z]);
    let to_surface = normalise([surface[0] - source[0], surface[1] - source[1], -z]);
    let cos_angle = dot(axis, to_surface);
    let half = (5.0 + 80.0 * (light.cone / 100.0)).to_radians();
    let feather = (light.feather / 100.0) * half;
    let outer = half.cos();
    let inner = (half - feather).max(0.0).cos();
    if inner <= outer {
        return if cos_angle >= outer { 1.0 } else { 0.0 };
    }
    smoothstep(outer, inner, cos_angle)
}

/// Angle, elevation to unit vector; elevation 90° points at the camera.
fn direction(angle: f32, elevation: f32) -> [f32; 3] {
    let a = angle.to_radians();
    let e = elevation.to_radians();
    [e.cos() * a.cos(), -e.cos() * a.sin(), e.sin()]
}

fn planar(u: f32, v: f32, aspect: f32) -> [f32; 2] {
    [(u - 0.5) * aspect, v - 0.5]
}

/// One light's shadow mask at work resolution: 1 lit, 0 blocked.
fn shadow_plane(
    params: &Params,
    light: &Light,
    map: &Map,
    width: usize,
    height: usize,
    aspect: f32,
) -> Vec<f32> {
    let toward = match light.kind {
        LightKind::Directional => {
            let d = direction(light.angle, light.elevation);
            let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if length < 1e-4 {
                [0.0, 0.0]
            } else {
                [d[0] / length, d[1] / length]
            }
        }
        _ => {
            let dx = light.position[0] - 0.5;
            let dy = light.position[1] - 0.5;
            let length = (dx * dx + dy * dy).sqrt();
            if length < 1e-4 {
                [0.0, 0.0]
            } else {
                [dx / length, dy / length]
            }
        }
    };
    let mut plane = vec![1.0f32; width * height];
    if toward == [0.0, 0.0] {
        return plane;
    }
    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let own = map.depth_at(u, v);
            let mut lit = 1.0;
            for step in 1..=SHADOW_STEPS {
                let t = step as f32 / SHADOW_STEPS as f32;
                let su = u + toward[0] * t * SHADOW_REACH;
                let sv = v + toward[1] * t * SHADOW_REACH;
                if !(0.0..=1.0).contains(&su) || !(0.0..=1.0).contains(&sv) {
                    break;
                }
                let sample = map.depth_at(su, sv);
                if sample < own - SHADOW_NEAR && sample > own - SHADOW_FAR {
                    lit = 0.0;
                    break;
                }
            }
            plane[y * width + x] = lit;
        }
    }
    let radius = (params.shadow_softness / 100.0 * 0.02 * width.max(height) as f32).round() as usize;
    if radius > 0 {
        box_blur(&mut plane, width, height, radius);
    }
    let _ = aspect;
    plane
}

/// Separable box blur, softens cast shadows.
fn box_blur(values: &mut [f32], width: usize, height: usize, radius: usize) {
    let mut horizontal = vec![0.0f32; values.len()];
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let lo = x.saturating_sub(radius);
            let hi = (x + radius).min(width - 1);
            let mut sum = 0.0;
            for value in &values[row + lo..=row + hi] {
                sum += *value;
            }
            horizontal[row + x] = sum / (hi - lo + 1) as f32;
        }
    }
    for x in 0..width {
        for y in 0..height {
            let lo = y.saturating_sub(radius);
            let hi = (y + radius).min(height - 1);
            let mut sum = 0.0;
            for sample in lo..=hi {
                sum += horizontal[sample * width + x];
            }
            values[y * width + x] = sum / (hi - lo + 1) as f32;
        }
    }
}

fn fit(width: usize, height: usize, cap: usize) -> (usize, usize) {
    let long = width.max(height);
    if long <= cap {
        return (width.max(1), height.max(1));
    }
    let scale = cap as f32 / long as f32;
    (
        ((width as f32 * scale).round() as usize).max(1),
        ((height as f32 * scale).round() as usize).max(1),
    )
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalise(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 1e-6 {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
