//! dHash for duplicate detection, using Negs culling hash rules:
//! `image_hasher` `DoubleGradient`, 16×16.

use image::DynamicImage;
use image_hasher::{HashAlg, HasherConfig};

/// One analysis frame's dHash.
pub fn dhash(image: &DynamicImage) -> Vec<u8> {
    let hasher = HasherConfig::new()
        .hash_alg(HashAlg::DoubleGradient)
        .hash_size(16, 16)
        .to_hasher();
    hasher.hash_image(image).as_bytes().to_vec()
}

/// Lowercase hex, the catalog's storage form.
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

/// Inverse of [`to_hex`]; `None` for odd length or non-hex text.
pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// Bits that differ between two equal-length hashes.
pub fn hamming_distance(a: &[u8], b: &[u8]) -> u32 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x ^ y).count_ones())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    fn checker(size: u32, scale: u32) -> DynamicImage {
        let mut img = RgbImage::new(size, size);
        for y in 0..size {
            for x in 0..size {
                let value = if ((x / scale) ^ (y / scale)) & 1 == 0 {
                    0
                } else {
                    255
                };
                img.put_pixel(x, y, image::Rgb([value, value, value]));
            }
        }
        DynamicImage::ImageRgb8(img)
    }

    #[test]
    fn hash_is_stable() {
        let image = checker(256, 8);
        let a = dhash(&image);
        let b = dhash(&image);
        assert_eq!(a, b);
        assert_ne!(a.len(), 0);
        assert_eq!(a.len(), b.len());
    }

    #[test]
    fn different_images_differ() {
        let a = dhash(&checker(256, 8));
        let b = dhash(&checker(256, 32));
        assert!(hamming_distance(&a, &b) > 10);
    }

    #[test]
    fn hex_round_trips() {
        let bytes = dhash(&checker(128, 4));
        assert_eq!(from_hex(&to_hex(&bytes)).unwrap(), bytes);
        assert!(from_hex("abc").is_none());
        assert!(from_hex("").is_none());
        assert!(from_hex("zz").is_none());
    }
}
