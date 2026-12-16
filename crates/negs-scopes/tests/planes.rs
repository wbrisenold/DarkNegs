//! The raster contract: waveform rows, parade panels, vectorscope geometry,
//! and frozen goldens for the whole port.

use negs_scopes::{Frame, Mode, PLANE_BYTES, Planes, SCOPE_H, SCOPE_W, planes};

fn solid(width: usize, height: usize, [r, g, b]: [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity(width * height * 4);
    for _ in 0..width * height {
        data.extend_from_slice(&[r, g, b, 255]);
    }
    data
}

fn at(plane: &[u8], x: usize, y: usize) -> [u8; 4] {
    let offset = (y * SCOPE_W + x) * 4;
    [
        plane[offset],
        plane[offset + 1],
        plane[offset + 2],
        plane[offset + 3],
    ]
}

fn analyze(width: usize, height: usize, rgb: [u8; 3]) -> Planes {
    let data = solid(width, height, rgb);
    planes(&Frame::new(&data, width, height).expect("solid buffer fits frame"))
}

#[test]
fn every_raster_is_a_full_256_square() {
    let planes = analyze(16, 16, [128, 128, 128]);
    assert_eq!(PLANE_BYTES, 256 * 256 * 4);
    for plane in [&planes.rgb, &planes.luma, &planes.parade, &planes.vector] {
        assert_eq!(plane.len(), PLANE_BYTES);
    }
    assert_eq!(planes.plane(Mode::Histogram), None);
    assert_eq!(planes.plane(Mode::Luma), Some(planes.luma.as_slice()));
    assert_eq!(planes.plane(Mode::Vector), Some(planes.vector.as_slice()));
}

#[test]
fn a_flat_frame_lights_one_waveform_row_per_channel() {
    const WIDTH: usize = 32;
    let planes = analyze(WIDTH, 32, [10, 20, 30]);

    // 32 source columns map onto 256 raster columns in steps of 8.
    for x in (0..SCOPE_W).step_by(SCOPE_W / WIDTH) {
        assert_eq!(at(&planes.rgb, x, 255 - 10), [255, 0, 0, 255], "column {x}");
        assert_eq!(at(&planes.rgb, x, 255 - 20), [0, 255, 0, 255], "column {x}");
        assert_eq!(at(&planes.rgb, x, 255 - 30), [0, 0, 255, 255], "column {x}");
        assert_eq!(at(&planes.rgb, x, 120), [0, 0, 0, 0], "column {x}");
    }
    // The gaps between source columns stay empty.
    assert_eq!(at(&planes.rgb, 1, 255 - 10), [0, 0, 0, 0]);
}

#[test]
fn a_ramp_draws_the_waveform_diagonal() {
    const WIDTH: usize = SCOPE_W;
    let mut data = Vec::with_capacity(WIDTH * 4);
    for x in 0..WIDTH {
        let value = u8::try_from(x).expect("ramp index fits u8");
        data.extend_from_slice(&[value, value, value, 255]);
    }

    let planes = planes(&Frame::new(&data, WIDTH, 1).unwrap());
    for x in (0..WIDTH).step_by(32) {
        let pixel = at(&planes.luma, x, SCOPE_H - 1 - x);
        assert_eq!(pixel[..3], [255, 255, 255], "column {x}");
        assert!(pixel[3] > 0, "column {x} has no trace");
    }
    // A cell away from the diagonal stays transparent.
    assert_eq!(at(&planes.luma, 200, 10), [0, 0, 0, 0]);
}

#[test]
fn the_parade_keeps_its_channels_in_their_panels() {
    // 82 source columns so every panel column is reachable.
    let planes = analyze(82, 4, [10, 20, 30]);

    for x in 0..82 {
        assert_eq!(
            at(&planes.parade, x, 255 - 10),
            [255, 0, 0, 255],
            "red at {x}"
        );
        assert_eq!(
            at(&planes.parade, x, 255 - 20),
            [0, 0, 0, 0],
            "green at {x}"
        );
    }
    for x in 87..169 {
        assert_eq!(at(&planes.parade, x, 255 - 20), [0, 255, 0, 255], "{x}");
        assert_eq!(at(&planes.parade, x, 255 - 10), [0, 0, 0, 0], "{x}");
    }
    for x in 174..SCOPE_W {
        assert_eq!(at(&planes.parade, x, 255 - 30), [0, 0, 255, 255], "{x}");
        assert_eq!(at(&planes.parade, x, 255 - 20), [0, 0, 0, 0], "{x}");
    }
    for x in (82..87).chain(169..174) {
        for y in 0..SCOPE_H {
            assert_eq!(at(&planes.parade, x, y), [0, 0, 0, 0], "gutter {x},{y}");
        }
    }
}

#[test]
fn the_vectorscope_puts_neutral_grey_at_the_centre() {
    let planes = analyze(16, 16, [128, 128, 128]);
    assert_eq!(at(&planes.vector, 128, 128), [128, 128, 128, 255]);
}

#[test]
fn the_vectorscope_puts_red_on_the_chroma_side_of_the_centre() {
    let planes = analyze(16, 16, [255, 0, 0]);
    // Cb -24.4, Cr +106.6 in code units, rounded onto the raster.
    let cell = at(&planes.vector, 104, 21);
    assert_eq!(cell[3], 255, "the densest cell must reach full alpha");
    assert_eq!(cell[0], 255);
    assert!(cell[1] < 80 && cell[2] < 100, "red came back as {cell:?}");

    let dx: f32 = 104.0 - 128.0;
    let dy: f32 = 128.0 - 21.0;
    let radius = (dx * dx + dy * dy).sqrt();
    assert!((radius - 109.0).abs() < 2.0, "radius {radius}");
}

#[test]
fn an_empty_frame_gives_four_transparent_rasters() {
    let planes = planes(&Frame::new(&[], 0, 0).unwrap());
    for plane in [&planes.rgb, &planes.luma, &planes.parade, &planes.vector] {
        assert_eq!(plane.len(), PLANE_BYTES);
        assert!(plane.iter().all(|byte| *byte == 0));
    }
}

// -- Golden rasters ---------------------------------------------------------
//
// The fixture is synthetic and deterministic, so the hashes are stable across
// platforms: every value is integer arithmetic, and the only float in the
// alpha path is `ln` of an integer count, whose rounding cannot reach a byte
// boundary. Regenerate with:
//
//     cargo test -p negs-scopes golden -- --nocapture
//
// and copy the printed hashes into the constants below.

const FIX_W: usize = 192;
const FIX_H: usize = 128;

fn fixture() -> Vec<u8> {
    let mut data = vec![0u8; FIX_W * FIX_H * 4];
    for y in 0..FIX_H {
        for x in 0..FIX_W {
            let base: [u8; 3] = match x / 24 {
                0 => {
                    let value = u8::try_from(x).expect("first band fits u8");
                    [value, value, value]
                }
                1 => [128, 128, 128],
                2 => [255, 0, 0],
                3 => [0, 255, 0],
                4 => [0, 0, 255],
                5 => [64, 96, 160],
                6 => [224, 172, 140],
                _ => [255, 255, 255],
            };
            // Four bands of rising exposure keep every plot populated.
            let scale = (u32::try_from(y / 32).expect("band fits u32") + 1) * 63;
            let offset = (y * FIX_W + x) * 4;
            for (channel, value) in base.iter().enumerate() {
                data[offset + channel] = u8::try_from(u32::from(*value) * scale / 255)
                    .expect("scaled channel <= 255");
            }
        }
    }
    data
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

const GOLDEN_RGB: u64 = 14_706_096_865_920_231_953;
const GOLDEN_LUMA: u64 = 4_386_141_736_076_823_765;
const GOLDEN_PARADE: u64 = 8_681_387_446_318_004_592;
const GOLDEN_VECTOR: u64 = 124_483_217_988_116_798;

#[test]
fn golden_rasters_are_frozen() {
    let data = fixture();
    let planes = planes(&Frame::new(&data, FIX_W, FIX_H).unwrap());
    let got = [
        hash(&planes.rgb),
        hash(&planes.luma),
        hash(&planes.parade),
        hash(&planes.vector),
    ];
    let want = [GOLDEN_RGB, GOLDEN_LUMA, GOLDEN_PARADE, GOLDEN_VECTOR];
    assert_eq!(got, want, "regenerate with: {got:?}");
}
