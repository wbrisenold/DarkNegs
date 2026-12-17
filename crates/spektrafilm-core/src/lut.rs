//! Compact binary LUTs for the Blender-derived output looks.
//!
//! `data/agx/*.bin` holds little-endian f32 tables converted from Blender
//! v4.5.0's colour-management data and from look tables baked with its
//! configuration. A file starts with an 8-byte magic, a `u32` table size, and
//! then RGB triples with red varying fastest, exactly the `.cube` ordering.
//! See `scripts/generate_blender_agx_reference.py` for the generator and
//! `macos/ThirdPartyLicenses/Blender-AgX-GPL.txt` for provenance.

pub(crate) const MAGIC_3D: &[u8; 8] = b"NEGSLUT3";
const HEADER: usize = 12;

/// A 3D table sampled with tetrahedral interpolation, the interpolation
/// Blender's OCIO configuration requests.
pub(crate) struct Lut3d {
    size: usize,
    data: Vec<f32>,
}

impl Lut3d {
    pub(crate) fn from_bytes(bytes: &[u8]) -> Self {
        assert!(
            bytes.len() >= HEADER && &bytes[..8] == MAGIC_3D,
            "not a 3D Negs LUT"
        );
        let size = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        assert!(size >= 2, "3D LUT size must be at least 2");
        let expected = HEADER + size * size * size * 3 * 4;
        assert_eq!(bytes.len(), expected, "3D LUT has the wrong length");
        Self {
            size,
            data: decode(bytes),
        }
    }

    /// Build a table from RGB triples in the format's red-fastest order.
    pub(crate) fn from_triplets(size: usize, data: Vec<f32>) -> Self {
        assert!(size >= 2, "3D LUT size must be at least 2");
        assert_eq!(data.len(), size * size * size * 3, "3D LUT data length");
        Self { size, data }
    }

    pub(crate) fn sample(&self, t: [f64; 3]) -> [f64; 3] {
        let last = (self.size - 1) as f64;
        let positions = [
            t[0].clamp(0.0, 1.0) * last,
            t[1].clamp(0.0, 1.0) * last,
            t[2].clamp(0.0, 1.0) * last,
        ];
        // Keep the upper corner inside the table when a channel reaches 1.
        let index = positions.map(|p| (p.floor() as usize).min(self.size - 2));
        let fraction = [
            positions[0] - index[0] as f64,
            positions[1] - index[1] as f64,
            positions[2] - index[2] as f64,
        ];
        let [r, g, b] = index;
        let [fr, fg, fb] = fraction;
        let corner = |r: usize, g: usize, b: usize| {
            let offset = ((b * self.size + g) * self.size + r) * 3;
            [
                f64::from(self.data[offset]),
                f64::from(self.data[offset + 1]),
                f64::from(self.data[offset + 2]),
            ]
        };
        let c000 = corner(r, g, b);
        let c111 = corner(r + 1, g + 1, b + 1);

        let (c1, c2, w1, w2, w3) = if fr >= fg && fg >= fb {
            (corner(r + 1, g, b), corner(r + 1, g + 1, b), fr, fg, fb)
        } else if fr >= fb && fb >= fg {
            (corner(r + 1, g, b), corner(r + 1, g, b + 1), fr, fb, fg)
        } else if fb >= fr && fr >= fg {
            (corner(r, g, b + 1), corner(r + 1, g, b + 1), fb, fr, fg)
        } else if fb >= fg && fg >= fr {
            (corner(r, g, b + 1), corner(r, g + 1, b + 1), fb, fg, fr)
        } else if fg >= fr && fr >= fb {
            (corner(r, g + 1, b), corner(r + 1, g + 1, b), fg, fr, fb)
        } else {
            (corner(r, g + 1, b), corner(r, g + 1, b + 1), fg, fb, fr)
        };

        [
            c000[0] + (c1[0] - c000[0]) * w1 + (c2[0] - c1[0]) * w2 + (c111[0] - c2[0]) * w3,
            c000[1] + (c1[1] - c000[1]) * w1 + (c2[1] - c1[1]) * w2 + (c111[1] - c2[1]) * w3,
            c000[2] + (c1[2] - c000[2]) * w1 + (c2[2] - c1[2]) * w2 + (c111[2] - c2[2]) * w3,
        ]
    }
}

fn decode(bytes: &[u8]) -> Vec<f32> {
    bytes[HEADER..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect()
}
