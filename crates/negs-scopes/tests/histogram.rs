//! The histogram's external contract: encoded pixels in, normalised bins out.

use negs_scopes::{Frame, histogram};

fn solid(width: usize, height: usize, [r, g, b]: [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity(width * height * 4);
    for _ in 0..width * height {
        data.extend_from_slice(&[r, g, b, 255]);
    }
    data
}

#[test]
fn a_flat_frame_lands_in_one_bin_per_channel() {
    let data = solid(8, 8, [10, 20, 30]);
    let h = histogram(&Frame::new(&data, 8, 8).unwrap());

    // The source bin saturates at 1 and the smoothing spills either side.
    assert_eq!(h.red[10], 1.0);
    assert!(h.red[9] > 0.0 && h.red[11] > 0.0);
    assert!(h.red[..4].iter().all(|value| *value == 0.0));
    assert!(h.red[17..].iter().all(|value| *value == 0.0));
    assert_eq!(h.green[20], 1.0);
    assert_eq!(h.blue[30], 1.0);

    let luma = usize::try_from((10 * 218 + 20 * 732 + 30 * 74) >> 10)
        .expect("luma code fits usize");
    assert_eq!(h.luma[luma], 1.0);
}

#[test]
fn a_ramp_fills_every_bin() {
    // 511 pixels wide, so row sampling walks even columns and the ramp lands
    // exactly one sample in each of the 256 bins.
    const WIDTH: usize = 511;
    let mut data = Vec::with_capacity(WIDTH * 4);
    for x in 0..WIDTH {
        let value = u8::try_from(x * 255 / (WIDTH - 1)).expect("ramp value fits u8");
        data.extend_from_slice(&[value, value, value, 255]);
    }

    let h = histogram(&Frame::new(&data, WIDTH, 1).unwrap());
    for (bin, value) in h.red.iter().enumerate() {
        assert!(*value > 0.99, "bin {bin} was {value}");
    }
}

#[test]
fn luma_uses_the_documented_integer_weights() {
    let white = solid(4, 4, [255, 255, 255]);
    let h = histogram(&Frame::new(&white, 4, 4).unwrap());
    assert_eq!(h.luma[255], 1.0);

    let red = solid(4, 4, [255, 0, 0]);
    let h = histogram(&Frame::new(&red, 4, 4).unwrap());
    assert_eq!(h.luma[54], 1.0);
    assert_eq!(h.red[255], 1.0);
    // Green is zero across the frame, so the whole channel sits in bin 0.
    assert_eq!(h.green[0], 1.0);
    // Only the kernel's spill from bin 0 is allowed to be non-zero.
    assert!(h.green[7..].iter().all(|value| *value == 0.0));
}

#[test]
fn one_spike_does_not_flatten_the_broad_part_of_the_distribution() {
    // Three-quarters of the frame spread over every shadow bin, one quarter
    // blown to 255. Max-normalisation would bury the shadow bins at ~0.024 of
    // full scale; the percentile clip must lift them by an order of magnitude.
    const WIDTH: usize = 511;
    const HEIGHT: usize = 512;
    let mut data = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for _ in 0..HEIGHT {
        for x in 0..WIDTH {
            let value = if x < 384 {
                u8::try_from(x % 128).expect("remainder < 128")
            } else {
                255
            };
            data.extend_from_slice(&[value, value, value, 255]);
        }
    }

    let h = histogram(&Frame::new(&data, WIDTH, HEIGHT).unwrap());
    assert_eq!(h.red[255], 1.0);
    assert!(
        h.red[10] > 0.1,
        "the broad part was flattened to {}; max-normalisation gives ~0.024",
        h.red[10]
    );
}

#[test]
fn an_empty_frame_returns_zeros_rather_than_dividing_by_zero() {
    let h = histogram(&Frame::new(&[], 0, 0).unwrap());
    for channel in [&h.red, &h.green, &h.blue, &h.luma] {
        assert!(channel.iter().all(|value| *value == 0.0));
        assert!(channel.iter().all(|value| value.is_finite()));
    }
}

#[test]
fn a_padded_stride_is_respected() {
    // Two 3-pixel rows with four bytes of padding between them: the padding
    // must never be read as pixels.
    let mut data = Vec::new();
    data.extend_from_slice(&[10, 10, 10, 255, 10, 10, 10, 255, 10, 10, 10, 255]);
    data.extend_from_slice(&[0xEE; 4]);
    data.extend_from_slice(&[20, 20, 20, 255, 20, 20, 20, 255, 20, 20, 20, 255]);

    let frame = Frame::with_stride(&data, 3, 2, 16).unwrap();
    let h = histogram(&frame);
    assert!(h.red[10] > 0.0);
    assert!(h.red[20] > 0.0);
    assert_eq!(h.red[0xEE], 0.0, "padding leaked into the histogram");
}
