//! Fast f32 CPU fallback uses spectral LUTs; Reference f64 stays direct.
use std::path::Path;

use spektrafilm_core::{params::RuntimeParams, pipeline::Pipeline, profile};
use spektrafilm_gpu::cpu_backend::CpuBackend;
use spektrafilm_math::{image::ImageBuf, precision::from_f64};

fn render(
    data: &Path,
    build: RuntimeParams,
    runtime: RuntimeParams,
) -> Vec<spektrafilm_math::precision::Scalar> {
    let film = profile::load_profile_by_name(data, "kodak_portra_400").unwrap();
    let paper = profile::load_profile_by_name(data, "kodak_portra_endura").unwrap();
    let image = ImageBuf::from_data(
        16,
        16,
        (0..256)
            .flat_map(|i| {
                [
                    f64::from(i) / 320.0,
                    0.2 + f64::from(i) / 512.0,
                    0.6 - f64::from(i) / 640.0,
                ]
            })
            .map(from_f64)
            .collect(),
    );
    Pipeline::new_with_spectral(film, paper, build, data)
        .unwrap()
        .with_params(runtime)
        .process(image, &CpuBackend)
        .data
}

fn params(fast_render: bool) -> RuntimeParams {
    let mut params = RuntimeParams::default();
    params.settings.fast_render = fast_render;
    params.film_render.grain.active = false;
    params.film_render.halation.active = false;
    params.film_render.dir_couplers.active = false;
    params.film_render.glare.active = false;
    params.print_render.glare.active = false;
    params
}

#[test]
fn fast_cpu_fallback_survives_with_params() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let base = params(false);
    let automatic = render(&data, base.clone(), params(true));
    let direct = render(&data, base.clone(), params(false));
    #[cfg(not(feature = "precision-f64"))]
    {
        let mut explicit = params(false);
        explicit.settings.use_enlarger_lut = true;
        explicit.settings.use_scanner_lut = true;
        assert_ne!(automatic, direct);
        assert_eq!(automatic, render(&data, base, explicit));
    }
    #[cfg(feature = "precision-f64")]
    assert_eq!(automatic, direct);
}
