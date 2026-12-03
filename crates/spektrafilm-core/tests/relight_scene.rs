//! Relight shades the linear scene before Prep and the film stages: off it
//! must leave every bit of the frame alone, on it must brighten what the light
//! reaches, and it must refuse to run without the surface it shades.

use negs_relight::{Light, LightKind, Map, Params};
use spektrafilm_core::{params::RuntimeParams, prep::apply_relight};
use spektrafilm_math::{image::ImageBuf, precision::from_f64};
use std::sync::Arc;

/// A flat mid-grey scene, so any change is the light's.
fn scene(width: u32, height: u32) -> ImageBuf {
    ImageBuf::from_data(width, height, vec![from_f64(0.18); (width * height * 3) as usize])
}

/// A surface facing the camera everywhere: shading differences come from the
/// light, not from the shape.
fn flat_surface(width: usize, height: usize) -> Arc<Map> {
    Arc::new(
        Map::new(
            width,
            height,
            vec![[0.0, 0.0, 1.0]; width * height],
            vec![0.5; width * height],
        )
        .unwrap(),
    )
}

fn lit(params: &mut RuntimeParams) {
    params.relight = Params {
        enabled: true,
        ambient: 0.0,
        lights: vec![Light {
            kind: LightKind::Directional,
            angle: 0.0,
            elevation: 90.0,
            ..Light::default()
        }],
        ..Params::default()
    };
}

#[test]
fn relight_off_leaves_the_scene_untouched() {
    let mut image = scene(16, 12);
    let before = image.data.clone();
    apply_relight(&mut image, &RuntimeParams::default()).unwrap();
    assert_eq!(image.data, before, "an off Relight must not touch a pixel");
}

#[test]
fn relight_needs_its_surface() {
    let mut params = RuntimeParams::default();
    lit(&mut params);
    let mut image = scene(16, 12);
    let before = image.data.clone();
    let error = apply_relight(&mut image, &params).unwrap_err();
    assert!(error.contains("surface map"), "{error}");
    assert_eq!(image.data, before, "a failed Relight leaves the scene alone");
}

#[test]
fn relight_brightens_the_surface_the_light_reaches() {
    let mut params = RuntimeParams::default();
    lit(&mut params);
    params.relight_map = Some(flat_surface(32, 32));
    let mut image = scene(32, 32);
    let before = image.data.clone();
    apply_relight(&mut image, &params).unwrap();
    assert!(
        image.data.iter().all(|v| v.is_finite() && *v >= 0.0),
        "shading stays a finite, non-negative gain"
    );
    assert!(
        image.data[0] > before[0],
        "a facing surface under a direct light gains exposure"
    );
}

#[test]
fn a_tinted_light_tints_the_frame() {
    let mut params = RuntimeParams::default();
    lit(&mut params);
    params.relight.lights[0].color = [1.0, 0.25, 0.25];
    params.relight_map = Some(flat_surface(8, 8));
    let mut image = scene(8, 8);
    apply_relight(&mut image, &params).unwrap();
    assert!(
        image.data[0] > image.data[1] && image.data[1] == image.data[2],
        "a red light lifts red more than green and blue"
    );
}
