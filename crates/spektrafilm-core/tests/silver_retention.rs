//! Silver retention on a colour negative: absent and 0 render identically,
//! and 0.5 and 1.0 each change the scanned photograph by a real, growing
//! amount (`Inspector.swift`'s 0–80 slider is this 0–1 parameter), while a
//! B&W film, whose slider is disabled, renders the same either way.

use spektrafilm_core::{params::RuntimeParams, pipeline::Pipeline, profile};
use spektrafilm_gpu::cpu_backend::CpuBackend;
use spektrafilm_math::{
    image::ImageBuf,
    precision::{Scalar, from_f64, to_f64},
};
use std::path::Path;

fn pipeline_with(film: &str, params: RuntimeParams) -> Pipeline {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    Pipeline::new_with_spectral(
        profile::load_profile_by_name(&data, film).unwrap(),
        profile::load_profile_by_name(&data, "kodak_portra_endura").unwrap(),
        params,
        &data,
    )
    .unwrap()
}

fn pipeline(params: RuntimeParams) -> Pipeline {
    pipeline_with("kodak_portra_400", params)
}

/// A scene with shadows, mid-tones and highlights, so the operator's luma
/// overlay spans zero.
fn image() -> ImageBuf {
    let (w, h) = (160u32, 96u32);
    let data = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            let t = (f64::from(x) / f64::from(w)) * 0.8 + (f64::from(y) / f64::from(h)) * 0.2;
            [0.02 + 0.5 * t, 0.03 + 0.45 * t, 0.05 + 0.35 * t]
        })
        .map(from_f64)
        .collect();
    ImageBuf::from_data(w, h, data)
}

/// `strength` None leaves the parameter at its default, as an older
/// document does.
fn params(strength: Option<f32>) -> RuntimeParams {
    let mut params = RuntimeParams::default();
    params.camera.auto_exposure = false;
    params.film_render.grain.active = false;
    params.film_render.glare.active = false;
    params.print_render.glare.active = false;
    params.io.output_cctf_encoding = false;
    if let Some(strength) = strength {
        params.film_render.silver_retention = strength;
    }
    params
}

/// Mean absolute pixel difference between two renders.
fn mean_delta(a: &[Scalar], b: &[Scalar]) -> f64 {
    let total: f64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| (to_f64(*a) - to_f64(*b)).abs())
        .sum();
    total / a.len() as f64
}

fn worst_delta(a: &[Scalar], b: &[Scalar]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (to_f64(*a) - to_f64(*b)).abs())
        .fold(0.0, f64::max)
}

/// Mean luma, and mean per-pixel chroma (max minus min channel).
fn tone(image: &[Scalar]) -> (f64, f64) {
    let px = image.as_chunks::<3>().0;
    let (mut luma, mut chroma) = (0.0, 0.0);
    for p in px {
        let v = [to_f64(p[0]), to_f64(p[1]), to_f64(p[2])];
        luma += 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
        let (low, high) = v
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(*v), high.max(*v))
            });
        chroma += high - low;
    }
    (luma / px.len() as f64, chroma / px.len() as f64)
}

#[test]
fn the_scanned_photograph_keeps_more_silver_as_the_slider_rises() {
    let absent = pipeline(params(None)).process(image(), &CpuBackend);
    let zero = pipeline(params(Some(0.0))).process(image(), &CpuBackend);
    // Absent is the default, and 0 is the effect's own off switch.
    assert_eq!(
        absent.data, zero.data,
        "the parameter's default moved the render"
    );

    let half = pipeline(params(Some(0.5))).process(image(), &CpuBackend);
    let full = pipeline(params(Some(1.0))).process(image(), &CpuBackend);
    let (d_half, d_full) = (
        mean_delta(&zero.data, &half.data),
        mean_delta(&zero.data, &full.data),
    );
    let apart = mean_delta(&half.data, &full.data);
    let (t0, t_half, t_full) = (tone(&zero.data), tone(&half.data), tone(&full.data));
    eprintln!(
        "mean |Δ|: 0→40 {d_half:.5}, 0→80 {d_full:.5}, 40→80 {apart:.5}; worst 0→40 {:.5}, 0→80 {:.5}; luma/chroma {t0:?} {t_half:?} {t_full:?}",
        worst_delta(&zero.data, &half.data),
        worst_delta(&zero.data, &full.data),
    );
    // A real change, far above float noise: the slider's 40 and 80 are the
    // pipeline's 0.5 and 1.0, and its amount is 0.8 of that.
    assert!(d_half > 0.02, "40 barely moved the render: {d_half}");
    assert!(d_full > 0.05, "80 barely moved the render: {d_full}");
    assert!(
        d_full > 1.8 * d_half,
        "the effect is not growing with the slider: {d_half} → {d_full}"
    );
    assert!(apart > 0.02, "40 and 80 render alike: {apart}");
    // The direction is Keystone's: desaturate toward luma, then screen the
    // bright areas back, so the frame reads lighter and less coloured.
    assert!(
        t_half.0 > t0.0 + 0.02 && t_full.0 > t_half.0 + 0.02,
        "luma did not rise: {t0:?} → {t_half:?} → {t_full:?}"
    );
    assert!(
        t_half.1 < t0.1 - 0.005 && t_full.1 < t_half.1 - 0.005,
        "chroma did not fall: {t0:?} → {t_half:?} → {t_full:?}"
    );
}

/// B&W film's slider is disabled (`Inspector.swift:1474`), and its render
/// ignores the parameter.
#[test]
fn a_bw_film_renders_the_same_at_full_silver() {
    let off = pipeline_with("kodak_trix", params(Some(0.0))).process(image(), &CpuBackend);
    let on = pipeline_with("kodak_trix", params(Some(1.0))).process(image(), &CpuBackend);
    assert_eq!(
        off.data, on.data,
        "silver retention changed a B&W film's render"
    );
}
