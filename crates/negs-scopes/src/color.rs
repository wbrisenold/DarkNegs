//! Colour maths shared by the histogram and the scope rasters.
//!
//! The weights are integer weights so the luma code is exactly reproducible,
//! and the chroma rotation is the one the reference panel plots.

/// Luma weights out of 1024: 218 red, 732 green, 74 blue.
const LUMA_RED: u32 = 218;
const LUMA_GREEN: u32 = 732;
const LUMA_BLUE: u32 = 74;

/// Luma code of an encoded RGB triple: `(r*218 + g*732 + b*74) >> 10`.
///
/// White maps to 255 and black to 0, so the result always fits a byte.
pub(crate) fn luma_code(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * LUMA_RED + g as u32 * LUMA_GREEN + b as u32 * LUMA_BLUE) >> 10) as u8
}

/// Gain applied after the chroma rotation, which keeps the primaries inside
/// the outer ring so saturated corners stay on the wheel.
const VECTOR_GAIN: f32 = 0.836;

/// Rec.601 Cb/Cr of an encoded RGB triple, in code units (the 0–255 scale).
pub(crate) fn chroma([r, g, b]: [u8; 3]) -> [f32; 2] {
    let (r, g, b) = (r as f32, g as f32, b as f32);
    [
        (-0.1146 * r - 0.3854 * g + 0.5 * b) * VECTOR_GAIN,
        (0.5 * r - 0.4542 * g - 0.0458 * b) * VECTOR_GAIN,
    ]
}

/// The colour a plotted chroma offset represents at mid luma.
///
/// `dx` and `dy` are the offsets from the wheel centre in code units, with
/// `dy` positive upwards; the Cb/Cr rotation is inverted at mid grey.
pub(crate) fn colour_at_chroma(dx: f32, dy: f32) -> [u8; 3] {
    let mid = 128.0;
    let cb = dx / VECTOR_GAIN;
    let cr = dy / VECTOR_GAIN;
    [
        (mid + 1.402 * cr).clamp(0.0, 255.0) as u8,
        (mid - 0.344_136 * cb - 0.714_136 * cr).clamp(0.0, 255.0) as u8,
        (mid + 1.772 * cb).clamp(0.0, 255.0) as u8,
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
        // Red sits high in Cr and slightly low in Cb, so its colour must come
        // back reddish at mid luma.
        let [cb, cr] = chroma([255, 0, 0]);
        let [r, g, b] = colour_at_chroma(cb, cr);
        assert!(r > 200 && g < b, "red came back as {r},{g},{b}");
    }
}
