//! DCB is the Bayer demosaic for previews and exports: it reconstructs a
//! smooth image, keeps a flat field flat, and is not PPG (the old default).

use rawler::{
    cfa::{CFA, PlaneColor},
    imgop::{
        Dim2, Point, Rect,
        develop::BayerDemosaic,
        sensor::{Demosaic, bayer::dcb::DcbDemosaic, bayer::ppg::PPGDemosaic},
    },
    pixarray::{Color2D, PixF32},
};

fn mosaic(w: usize, h: usize, f: impl Fn(usize, usize) -> [f32; 3]) -> (PixF32, CFA) {
    let cfa = CFA::new("RGGB");
    let mut data = vec![0.0f32; w * h];
    for row in 0..h {
        for col in 0..w {
            data[row * w + col] = f(row, col)[cfa.color_at(row, col)];
        }
    }
    (PixF32::new_with(data, w, h), cfa)
}

fn roi(w: usize, h: usize) -> Rect {
    Rect::new(Point::new(0, 0), Dim2::new(w, h))
}

fn dcb(data: &PixF32, cfa: &CFA) -> Color2D<f32, 3> {
    DcbDemosaic::new().demosaic(data, cfa, &PlaneColor::new("RGB"), roi(data.width, data.height))
}

fn ppg(data: &PixF32, cfa: &CFA) -> Color2D<f32, 3> {
    PPGDemosaic::new().demosaic(data, cfa, &PlaneColor::new("RGB"), roi(data.width, data.height))
}

#[test]
fn bayer_demosaic_defaults_to_dcb() {
    assert_eq!(BayerDemosaic::default(), BayerDemosaic::Dcb);
}

#[test]
fn smooth_gradient_is_reconstructed() {
    let (w, h) = (64, 48);
    let truth = |row: usize, col: usize| {
        [
            0.15 + 0.7 * col as f32 / w as f32,
            0.2 + 0.7 * row as f32 / h as f32,
            0.1 + 0.5 * (col + row) as f32 / (w + h) as f32,
        ]
    };
    let (data, cfa) = mosaic(w, h, truth);
    let rgb = dcb(&data, &cfa);
    for row in 8..h - 8 {
        for col in 8..w - 8 {
            let want = truth(row, col);
            let got = rgb.at(row, col);
            for c in 0..3 {
                assert!(
                    (want[c] - got[c]).abs() < 0.02,
                    "({row},{col}) channel {c}: want {}, got {}",
                    want[c],
                    got[c]
                );
            }
        }
    }
}

#[test]
fn flat_field_stays_flat() {
    let (w, h) = (48, 40);
    let (data, cfa) = mosaic(w, h, |_, _| [0.5, 0.5, 0.5]);
    let rgb = dcb(&data, &cfa);
    for row in 8..h - 8 {
        for col in 8..w - 8 {
            for c in 0..3 {
                let got = rgb.at(row, col)[c];
                assert!((got - 0.5).abs() < 0.01, "({row},{col}) channel {c}: {got}");
            }
        }
    }
}

/// A fine colour checker: DCB and PPG must not agree pixel for pixel, or the
/// default would be running the old algorithm.
#[test]
fn dcb_is_not_ppg_on_fine_detail() {
    let (w, h) = (64, 48);
    let (data, cfa) = mosaic(w, h, |row, col| {
        if (row / 2 + col / 2) % 2 == 0 {
            [0.8, 0.25, 0.2]
        } else {
            [0.2, 0.25, 0.8]
        }
    });
    let from_dcb = dcb(&data, &cfa);
    let from_ppg = ppg(&data, &cfa);
    assert_ne!(from_dcb.data, from_ppg.data);
    assert!(from_dcb.data.iter().flatten().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
}

/// Engine-only timing of both Bayer demosaics on a real RAW, straight through
/// `RawDevelop` with Negs' steps (no `SRgb`, no `Calibrate`).
#[test]
#[ignore = "timing probe: cargo test --test dcb_demosaic -- --ignored --nocapture"]
fn dcb_and_ppg_timing_on_a_real_raw() {
    use rawler::imgop::develop::{ProcessingStep, RawDevelop};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/sample/DSC_6426.dng");
    let src = rawler::rawsource::RawSource::new(&path).unwrap();
    let raw = rawler::decode(&src, &Default::default()).unwrap();
    for (name, bayer) in [("dcb", BayerDemosaic::Dcb), ("ppg", BayerDemosaic::Ppg)] {
        let mut dev = RawDevelop { bayer, ..Default::default() };
        dev.steps.retain(|s| !matches!(s, ProcessingStep::SRgb | ProcessingStep::Calibrate));
        let started = std::time::Instant::now();
        let rgb = dev.develop_intermediate(&raw).unwrap();
        println!("{name}: {:?} for {}x{}", started.elapsed(), rgb.dim().w, rgb.dim().h);
    }
}

#[test]
fn tiny_images_fall_back_without_panicking() {
    let (w, h) = (12, 12);
    let (data, cfa) = mosaic(w, h, |row, col| {
        [col as f32 / 12.0, 0.5, row as f32 / 12.0]
    });
    let rgb = dcb(&data, &cfa);
    assert_eq!((rgb.width, rgb.height), (w, h));
    assert!(rgb.data.iter().flatten().all(|v| v.is_finite()));
}
