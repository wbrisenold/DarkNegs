//! Colour maths shared by histogram and scope rasters.
//!
//! Integer weights keep the luma code exactly reproducible; the chroma
//! rotation is the one the reference panel plots.

use crate::num::clamped_u8;

/// Luma weights out of 1024: 218 red, 732 green, 74 blue.
const LUMA_RED: u32 = 218;
const LUMA_GREEN: u32 = 732;
const LUMA_BLUE: u32 = 74;

/// Luma code of encoded RGB: `(r*218 + g*732 + b*74) >> 10`.
///
/// White maps to 255, black to 0, so the result always fits a byte.
pub(crate) fn luma_code(r: u8, g: u8, b: u8) -> u8 {
    let weighted = u32::from(r) * LUMA_RED + u32::from(g) * LUMA_GREEN + u32::from(b) * LUMA_BLUE;
    u8::try_from(weighted >> 10).unwrap_or(u8::MAX)
}

/// Gain after chroma rotation, keeps primaries inside the outer ring so
/// saturated corners stay on the wheel.
const VECTOR_GAIN: f32 = 0.836;

/// Rec.601 Cb/Cr of encoded RGB, in code units (0–255 scale).
pub(crate) fn chroma([r, g, b]: [u8; 3]) -> [f32; 2] {
    let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
    [
        (-0.1146 * r - 0.3854 * g + 0.5 * b) * VECTOR_GAIN,
        (0.5 * r - 0.4542 * g - 0.0458 * b) * VECTOR_GAIN,
    ]
}

/// Colour a plotted chroma offset represents at mid luma.
///
/// `dx`, `dy` are offsets from wheel centre in code units, `dy` positive up;
/// the Cb/Cr rotation is inverted at mid grey.
pub(crate) fn colour_at_chroma(dx: f32, dy: f32) -> [u8; 3] {
    let mid = 128.0;
    let cb = dx / VECTOR_GAIN;
    let cr = dy / VECTOR_GAIN;
    [
        clamped_u8(f64::from(mid + 1.402 * cr)),
        clamped_u8(f64::from(mid - 0.344_136 * cb - 0.714_136 * cr)),
        clamped_u8(f64::from(mid + 1.772 * cb)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_weights_match_the_documented_integers() {
        assert_eq!(luma_code(0, 0, 0), 0);
        assert_eq!(luma_code(255, 255, 255), 255);
        assert_eq!(luma_code(255, 0, 0), 54);
        assert_eq!(luma_code(0, 255, 0), 182);
        assert_eq!(luma_code(0, 0, 255), 18);
    }

    #[test]
    fn neutral_chroma_is_the_centre() {
        let [cb, cr] = chroma([0, 0, 0]);
        assert!(cb.abs() < f32::EPSILON && cr.abs() < f32::EPSILON);
        for grey in [1u8, 64, 128, 200, 255] {
            let [cb, cr] = chroma([grey, grey, grey]);
            assert!(
                cb.abs() < 1e-3 && cr.abs() < 1e-3,
                "grey {grey} -> {cb}, {cr}"
            );
        }
    }

    #[test]
    fn chroma_round_trips_through_the_inverse() {
        // Red sits high in Cr, slightly low in Cb: its colour must come back
        // reddish at mid luma.
        let [cb, cr] = chroma([255, 0, 0]);
        let [r, g, b] = colour_at_chroma(cb, cr);
        assert!(r > 200 && g < b, "red came back as {r},{g},{b}");
    }
}
