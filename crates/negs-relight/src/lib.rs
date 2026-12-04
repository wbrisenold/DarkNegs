//! Virtual lights on an estimated surface-normal map.
//!
//! Input: one small map (unit normal, relative depth per pixel) and a list of
//! lights. Output: per-pixel gain to multiply linear scene RGB before film
//! exposure. Shading follows RapidRAW's documented Relight behaviour (wrapped
//! Lambert plus Blinn specular, distance attenuation, spot cone, optional cast
//! shadows), re-implemented for Negs; see `NOTICE`.
//!
//! ```no_run
//! use negs_relight::{Gain, Map, Params};
//!
//! # fn run(map: Map) {
//! let params = Params::default();
//! let gain = Gain::compute(&params, &map, 512).at(0.5, 0.5);
//! let linear = [0.2f32, 0.2, 0.2];
//! let lit = [linear[0] * gain[0], linear[1] * gain[1], linear[2] * gain[2]];
//! # let _ = lit;
//! # }
//! ```
//!
//! # Contract
//!
//! * Input is a **linear** scene: gain multiplies linear RGB, so it applies
//!   before tone, colour or print adjustments.
//! * `Params::is_identity` is true when the tool is off or has no lights;
//!   neither case changes a single pixel.
//! * Gain is never negative and never not-finite for validated parameters.
//! * Map sampled bilinearly, edges clamped; a map smaller than the frame is
//!   expected: shading runs at its own resolution.

#![forbid(unsafe_code)]

mod color;
mod gain;
mod map;
mod params;

pub use gain::{Gain, WORK_LONG_SIDE};
pub use map::Map;
pub use params::{Light, LightKind, Params};

#[cfg(test)]
mod tests {
    use crate::{Gain, Light, LightKind, Map, Params};

    /// Flat surface facing camera, one pixel per map cell.
    fn flat_map(depth: f32) -> Map {
        Map::new(4, 4, vec![[0.0, 0.0, 1.0]; 16], vec![depth; 16]).unwrap()
    }

    /// White light straight at camera.
    fn facing_light(intensity: f32) -> Light {
        Light {
            kind: LightKind::Directional,
            intensity,
            angle: 90.0,
            elevation: 90.0,
            ..Light::default()
        }
    }

    fn params(lights: Vec<Light>) -> Params {
        Params {
            enabled: true,
            ambient: -50.0,
            softness: 0.0,
            shine: 0.0,
            shadows: false,
            shadow_softness: 15.0,
            lights,
        }
    }

    /// Gain of single work cell, sampled at cell centre.
    fn one_pixel(params: &Params, map: &Map) -> f32 {
        let gain = Gain::compute(params, map, 1).at(0.5, 0.5);
        (gain[0] + gain[1] + gain[2]) / 3.0
    }

    fn lum(c: [f32; 3]) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    #[test]
    fn default_ambient_halves_the_scene() {
        let p = Params::default();
        assert_eq!(2f32.powf(p.ambient / 50.0), 0.5);
    }

    #[test]
    fn intensity_100_adds_four_to_a_facing_surface() {
        let map = flat_map(0.5);
        let p = params(vec![facing_light(100.0)]);
        assert!((one_pixel(&p, &map) - (0.5 + 4.0)).abs() < 1e-4);
    }

    #[test]
    fn the_default_intensity_adds_one_point_six() {
        let map = flat_map(0.5);
        let p = params(vec![facing_light(40.0)]);
        assert!((one_pixel(&p, &map) - (0.5 + 1.6)).abs() < 1e-4);
    }

    #[test]
    fn softness_wraps_the_terminator() {
        // Surface edge-on to light from right.
        let map = Map::new(2, 2, vec![[1.0, 0.0, 0.0]; 4], vec![0.5; 4]).unwrap();
        let mut light = Light {
            kind: LightKind::Directional,
            intensity: 100.0,
            angle: 90.0,
            elevation: 0.0,
            ..Light::default()
        };
        // Straight at camera: no light reaches sideways surface.
        light.elevation = 90.0;
        let mut hard = params(vec![light.clone()]);
        hard.softness = 0.0;
        assert!(one_pixel(&hard, &map) < 0.5 + 1e-4);
        let mut soft = params(vec![light]);
        soft.softness = 100.0;
        // Wrapped Lambert at N·L = 0 gives half face-on light.
        assert!((one_pixel(&soft, &map) - (0.5 + 2.0)).abs() < 1e-3);
    }

    #[test]
    fn point_attenuation_follows_the_documented_radius() {
        // Point light at Depth 0 sits a quarter long side in front of surface
        // at frame centre, so distance there is exactly `FRONT_DEPTH`.
        let map = flat_map(0.5);
        let light = Light {
            kind: LightKind::Point,
            intensity: 100.0,
            position: [0.5, 0.5],
            depth: 0.0,
            falloff: 30.0,
            ..Light::default()
        };
        let distance = crate::gain::FRONT_DEPTH;
        let radius = 0.05 + 1.45 * 0.30;
        let attenuation = radius * radius / (radius * radius + distance * distance);
        let p = params(vec![light]);
        let expected = 0.5 + 4.0 * attenuation;
        assert!(
            (one_pixel(&p, &map) - expected).abs() < 1e-3,
            "expected {expected}, got {}",
            one_pixel(&p, &map)
        );
    }

    #[test]
    fn depth_puts_the_lamp_where_upstream_does() {
        // Depth 0: a quarter in front. Depth 50: 0.375 behind. Depth 100: one
        // behind. Upstream `depth / 100 * 1.25 - 0.25`, sign turned.
        let map = flat_map(0.5);
        let light_at = |depth: f32| Light {
            kind: LightKind::Point,
            intensity: 100.0,
            position: [0.5, 0.5],
            depth,
            falloff: 30.0,
            ..Light::default()
        };
        let radius = 0.05 + 1.45 * 0.30;
        let attenuation = radius * radius / (radius * radius + 0.25 * 0.25);
        // Depth 0 is a quarter in front, fully lit. Past Depth 20 the lamp is
        // behind the plane, so a camera-facing surface gets ambient only, as
        // upstream's negative N·L does.
        for (depth, expected) in [(0.0, 0.5 + 4.0 * attenuation), (50.0, 0.5), (100.0, 0.5)] {
            let gain = one_pixel(&params(vec![light_at(depth)]), &map);
            assert!(
                (gain - expected).abs() < 1e-3,
                "depth {depth}: {gain} vs {expected}"
            );
        }
    }

    #[test]
    fn a_spot_cone_cuts_the_light_off_outside_it() {
        let map = Map::new(16, 16, vec![[0.0, 0.0, 1.0]; 256], vec![0.5; 256]).unwrap();
        let light = Light {
            kind: LightKind::Spot,
            intensity: 100.0,
            position: [0.5, 0.5],
            aim: [0.5, 0.5],
            // 25° beam: at the lamp's quarter-frame distance the narrowest cone
            // (5°) covers only a couple of pixels, too few for 16 cells.
            cone: 25.0,
            feather: 0.0,
            ..Light::default()
        };
        // Aimed at middle from above: centre still gets light.
        let p = params(vec![light.clone()]);
        let centre = one_pixel(&p, &map);
        assert!(centre > 0.5, "the aimed spot must light the centre: {centre}");
        // Pixel far from aim is outside beam.
        let gain = Gain::compute(&p, &map, 16);
        let middle = gain.at(0.5, 0.5);
        let edge = gain.at(0.02, 0.5);
        assert!(
            lum(edge) < lum(middle),
            "outside the cone must be darker: {edge:?} vs {middle:?}"
        );
    }

    #[test]
    fn light_colour_changes_hue_not_brightness() {
        let map = flat_map(0.5);
        let white = params(vec![facing_light(100.0)]);
        let mut warm_light = facing_light(100.0);
        warm_light.color = [1.0, 0.62, 0.32];
        let warm = params(vec![warm_light]);
        let white_gain = Gain::compute(&white, &map, 1).at(0.5, 0.5);
        let warm_gain = Gain::compute(&warm, &map, 1).at(0.5, 0.5);
        assert!(
            (lum(white_gain) - lum(warm_gain)).abs() < 1e-3,
            "colour must not change brightness: {white_gain:?} vs {warm_gain:?}"
        );
        assert!(warm_gain[0] > warm_gain[2], "warm light must stay warmer");
    }

    #[test]
    fn an_occluder_casts_a_shadow() {
        // Left half near camera, right half far: light on left cannot reach
        // far half.
        let normals = vec![[0.0, 0.0, 1.0]; 16];
        let mut depth = vec![0.6f32; 16];
        for x in 0..2 {
            for y in 0..4 {
                depth[y * 4 + x] = 0.55;
            }
        }
        let map = Map::new(4, 4, normals, depth).unwrap();
        let light = Light {
            kind: LightKind::Directional,
            intensity: 100.0,
            angle: 180.0,
            elevation: 30.0,
            ..Light::default()
        };
        let mut p = params(vec![light]);
        p.shadows = false;
        let unshadowed = lum(Gain::compute(&p, &map, 16).at(0.9, 0.5));
        p.shadows = true;
        let shadowed = lum(Gain::compute(&p, &map, 16).at(0.9, 0.5));
        assert!(shadowed < unshadowed, "{shadowed} should be darker than {unshadowed}");
    }

    #[test]
    fn rgba_maps_decode_to_unit_normals_and_depth() {
        // Normal pointing right, depth a quarter out.
        let bytes: Vec<u8> = [255u8, 127, 127, 64].repeat(4);
        let map = Map::decode_rgba8(&bytes, 2, 2).unwrap();
        let (normal, depth) = map.sample(0.5, 0.5);
        assert!(normal[0] > 0.99 && normal[1].abs() < 0.02);
        assert!((depth - 64.0 / 255.0).abs() < 1e-3);
        assert!((length(normal) - 1.0).abs() < 1e-4);
    }

    fn length(v: [f32; 3]) -> f32 {
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }

    #[test]
    fn identity_cases_leave_the_scene_alone() {
        assert!(Params::default().is_identity());
        assert!(params(Vec::new()).is_identity());
        let mut off = params(vec![facing_light(100.0)]);
        off.enabled = false;
        assert!(off.is_identity());
    }

    #[test]
    fn out_of_range_settings_are_rejected() {
        let mut p = params(vec![facing_light(40.0)]);
        p.ambient = 400.0;
        assert!(p.validate().is_err());
        let mut p = params(vec![facing_light(40.0)]);
        p.lights[0].intensity = -1.0;
        assert!(p.validate().is_err());
        let mut p = params(vec![facing_light(40.0)]);
        p.lights[0].position = [f32::NAN, 0.5];
        assert!(p.validate().is_err());
    }

    /// Lamp near frame centre must brighten it: default light must be visible,
    /// not uniform dimming.
    #[test]
    fn the_default_point_light_lifts_the_frame_centre_above_the_edges() {
        let map = flat_map(0.5);
        let light = Light {
            kind: LightKind::Point,
            intensity: 40.0,
            position: [0.5, 0.5],
            falloff: 30.0,
            ..Light::default()
        };
        let p = Params {
            enabled: true,
            lights: vec![light],
            ..Params::default()
        };
        let gain = Gain::compute(&p, &map, 16);
        let centre = lum(gain.at(0.5, 0.5));
        let corner = lum(gain.at(0.0, 0.0));
        assert!(
            centre > 1.0,
            "the light must raise the centre above the unlit frame: {centre}"
        );
        assert!(
            centre > corner * 1.5,
            "the centre must read as lit and the corner as not: {centre} vs {corner}"
        );
    }

    #[test]
    fn a_disable_to_enable_switch_changes_the_digest() {
        let mut p = params(vec![facing_light(40.0)]);
        let before = p.digest();
        p.lights[0].intensity = 41.0;
        assert_ne!(before, p.digest());
    }
}
