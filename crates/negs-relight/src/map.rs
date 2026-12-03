//! The surface map: a unit normal and a relative depth per pixel.

use crate::params::mix;

/// A small map estimated from the photograph: the direction every surface
/// faces, plus how far away it is (0 near, 1 far).
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    width: usize,
    height: usize,
    normals: Vec<[f32; 3]>,
    depth: Vec<f32>,
}

impl Map {
    /// Builds a map, normalising the normals; lengths must agree.
    pub fn new(
        width: usize,
        height: usize,
        mut normals: Vec<[f32; 3]>,
        depth: Vec<f32>,
    ) -> Option<Self> {
        if width == 0 || height == 0 || normals.len() != width * height || depth.len() != normals.len() {
            return None;
        }
        for normal in &mut normals {
            let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if !length.is_finite() || length < 1e-6 {
                *normal = [0.0, 0.0, 1.0];
            } else {
                *normal = [normal[0] / length, normal[1] / length, normal[2] / length];
            }
        }
        depth.iter().all(|d| d.is_finite()).then_some(Self {
            width,
            height,
            normals,
            depth,
        })
    }

    /// Decodes the render-time wire format: RGBA8, with the unit normal in
    /// RGB (`0…255` mapped from `−1…1`) and the relative depth in alpha.
    pub fn decode_rgba8(bytes: &[u8], width: usize, height: usize) -> Option<Self> {
        if width == 0 || height == 0 || bytes.len() != width * height * 4 {
            return None;
        }
        let mut normals = Vec::with_capacity(width * height);
        let mut depth = Vec::with_capacity(width * height);
        for index in 0..width * height {
            let pixel = &bytes[index * 4..index * 4 + 4];
            let normal = [
                f32::from(pixel[0]) / 255.0 * 2.0 - 1.0,
                f32::from(pixel[1]) / 255.0 * 2.0 - 1.0,
                f32::from(pixel[2]) / 255.0 * 2.0 - 1.0,
            ];
            // The encoding rounds towards the camera, so rebuild z from x and y
            // when the decoded vector is degenerate.
            let normal = if normal[0].abs() < 1e-4 && normal[1].abs() < 1e-4 {
                [0.0, 0.0, 1.0]
            } else {
                let z = normal[2].max(0.0);
                [normal[0], normal[1], if z == 0.0 { 0.01 } else { z }]
            };
            normals.push(normal);
            depth.push(f32::from(pixel[3]) / 255.0);
        }
        Self::new(width, height, normals, depth)
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Bilinear normal and depth at normalised coordinates, clamped at edges.
    pub fn sample(&self, u: f32, v: f32) -> ([f32; 3], f32) {
        let (x, y, wx, wy) = self.locate(u, v);
        let n00 = self.normals[y * self.width + x];
        let n10 = self.normals[y * self.width + (x + 1).min(self.width - 1)];
        let n01 = self.normals[(y + 1).min(self.height - 1) * self.width + x];
        let n11 = self.normals[(y + 1).min(self.height - 1) * self.width + (x + 1).min(self.width - 1)];
        let d00 = self.depth[y * self.width + x];
        let d10 = self.depth[y * self.width + (x + 1).min(self.width - 1)];
        let d01 = self.depth[(y + 1).min(self.height - 1) * self.width + x];
        let d11 = self.depth[(y + 1).min(self.height - 1) * self.width + (x + 1).min(self.width - 1)];
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let normal = [0, 1, 2].map(|c| {
            lerp(
                lerp(n00[c], n10[c], wx),
                lerp(n01[c], n11[c], wx),
                wy,
            )
        });
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let normal = if length > 1e-6 {
            [normal[0] / length, normal[1] / length, normal[2] / length]
        } else {
            [0.0, 0.0, 1.0]
        };
        (normal, lerp(lerp(d00, d10, wx), lerp(d01, d11, wx), wy))
    }

    /// Bilinear relative depth only; the shadow march does not need normals.
    pub fn depth_at(&self, u: f32, v: f32) -> f32 {
        let (x, y, wx, wy) = self.locate(u, v);
        let at = |x: usize, y: usize| self.depth[y * self.width + x];
        let x1 = (x + 1).min(self.width - 1);
        let y1 = (y + 1).min(self.height - 1);
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        lerp(lerp(at(x, y), at(x1, y), wx), lerp(at(x, y1), at(x1, y1), wx), wy)
    }

    fn locate(&self, u: f32, v: f32) -> (usize, usize, f32, f32) {
        let u = if u.is_finite() { u.clamp(0.0, 1.0) } else { 0.5 };
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        let fx = u * (self.width - 1) as f32;
        let fy = v * (self.height - 1) as f32;
        let x = (fx.floor() as usize).min(self.width.saturating_sub(1));
        let y = (fy.floor() as usize).min(self.height.saturating_sub(1));
        (x, y, fx - x as f32, fy - y as f32)
    }

    /// A stable hash for the render caches.
    pub fn digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        hash = mix(hash, self.width as f32);
        hash = mix(hash, self.height as f32);
        for normal in &self.normals {
            for value in normal {
                hash = mix(hash, *value);
            }
        }
        for value in &self.depth {
            hash = mix(hash, *value);
        }
        hash
    }
}
