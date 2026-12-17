//! JPEG/TIFF load, upright, area resize and preview JPEG encode.

#![expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "preview resampling clamps values and casts bounded image dimensions"
)]

use base64::Engine as _;
use image::{
    ColorType, DynamicImage, ExtendedColorType, ImageDecoder, ImageReader, Rgb, Rgb32FImage,
};

pub(crate) const PREVIEW_EDGE: u32 = 2048;

pub(crate) struct Loaded {
    pub rgb: Rgb32FImage,
    pub bit_depth: u8,
    pub icc: Option<Vec<u8>>,
}

pub(crate) fn load(path: &str, turns: i64) -> Result<Loaded, String> {
    let path = std::path::Path::new(path);
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "jpg" | "jpeg" | "tif" | "tiff") {
        return Err("native sidecar opens JPEG and TIFF files".into());
    }
    let (mut image, bit_depth, icc) = if matches!(extension.as_str(), "jpg" | "jpeg") {
        load_jpeg(path)?
    } else {
        load_tiff(path)?
    };
    for _ in 0..turns.rem_euclid(4) {
        image = image.rotate90();
    }
    let mut rgb = image.to_rgb32f();
    for pixel in rgb.pixels_mut() {
        for channel in &mut pixel.0 {
            *channel = channel.clamp(0.0, 1.0);
        }
    }
    Ok(Loaded {
        rgb,
        bit_depth,
        icc,
    })
}

fn load_jpeg(path: &std::path::Path) -> Result<(DynamicImage, u8, Option<Vec<u8>>), String> {
    let reader = ImageReader::open(path)
        .map_err(|error| error.to_string())?
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|error| error.to_string())?;
    let orientation = decoder.orientation().map_err(|error| error.to_string())?;
    let icc = decoder.icc_profile().ok().flatten();
    drop(decoder);
    let decompress = mozjpeg::Decompress::new_path(path).map_err(|error| error.to_string())?;
    let width = decompress.width();
    let height = decompress.height();
    let cmyk = matches!(
        decompress.color_space(),
        mozjpeg::ColorSpace::JCS_CMYK | mozjpeg::ColorSpace::JCS_YCCK
    );
    let mut started = if cmyk {
        decompress
            .to_colorspace(mozjpeg::ColorSpace::JCS_CMYK)
            .map_err(|error| error.to_string())?
    } else {
        decompress.rgb().map_err(|error| error.to_string())?
    };
    let mut pixels = Vec::new();
    if cmyk {
        let scanlines: Vec<[u8; 4]> = started
            .read_scanlines()
            .map_err(|error| error.to_string())?;
        for [c, m, y, k] in scanlines {
            pixels.extend(cmyk_to_rgb([c, m, y, k]));
        }
    } else {
        pixels = started
            .read_scanlines()
            .map_err(|error| error.to_string())?;
    }
    started.finish().map_err(|error| error.to_string())?;
    let image = image::RgbImage::from_raw(width as u32, height as u32, pixels)
        .ok_or("jpeg size mismatch")?;
    let mut image = DynamicImage::ImageRgb8(image);
    image.apply_orientation(orientation);
    Ok((image, 8, icc))
}

fn cmyk_to_rgb([c, m, y, k]: [u8; 4]) -> [u8; 3] {
    // libjpeg returns Adobe's inverted CMYK; Pillow's RGB conversion takes normal CMYK.
    let [c, m, y, k] = [255 - c, 255 - m, 255 - y, 255 - k];
    let k = u16::from(255 - k);
    let channel = |value: u8| (((255 - u16::from(value)) * k + 127) / 255) as u8;
    [channel(c), channel(m), channel(y)]
}

fn load_tiff(path: &std::path::Path) -> Result<(DynamicImage, u8, Option<Vec<u8>>), String> {
    let reader = ImageReader::open(path)
        .map_err(|error| error.to_string())?
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|error| error.to_string())?;
    let orientation = decoder.orientation().map_err(|error| error.to_string())?;
    if matches!(
        decoder.original_color_type(),
        ExtendedColorType::Cmyk8 | ExtendedColorType::Cmyk16
    ) {
        return Err("native sidecar does not open CMYK TIFF yet".into());
    }
    let icc = decoder.icc_profile().ok().flatten();
    let bit_depth = match decoder.color_type() {
        ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16 => 16,
        ColorType::Rgb32F | ColorType::Rgba32F => 32,
        _ => 8,
    };
    let mut image = DynamicImage::from_decoder(decoder).map_err(|error| error.to_string())?;
    image.apply_orientation(orientation);
    Ok((image, bit_depth, icc))
}

pub(crate) fn encode_preview(rgb: &Rgb32FImage, icc: Option<&[u8]>) -> Result<String, String> {
    let preview = area_resize(rgb, PREVIEW_EDGE);
    let width = preview.width() as usize;
    let height = preview.height() as usize;
    let mut pixels = Vec::with_capacity(width * height * 3);
    for pixel in preview.pixels() {
        for channel in pixel.0 {
            pixels.push((channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    let pixels = to_display(pixels, icc);
    let mut compress = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
    compress.set_size(width, height);
    compress.set_fastest_defaults();
    compress.set_quality(90.0);
    compress.set_chroma_sampling_pixel_sizes((2, 2), (2, 2));
    let mut started = compress
        .start_compress(Vec::new())
        .map_err(|error| error.to_string())?;
    started
        .write_scanlines(&pixels)
        .map_err(|error| error.to_string())?;
    let bytes = started.finish().map_err(|error| error.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn to_display(pixels: Vec<u8>, icc: Option<&[u8]>) -> Vec<u8> {
    let Some(icc) = icc.filter(|profile| !profile.is_empty()) else {
        return pixels;
    };
    let Ok(source) = lcms2::Profile::new_icc(icc) else {
        return pixels;
    };
    let target = lcms2::Profile::new_srgb();
    let Ok(transform) = lcms2::Transform::new(
        &source,
        lcms2::PixelFormat::RGB_8,
        &target,
        lcms2::PixelFormat::RGB_8,
        lcms2::Intent::RelativeColorimetric,
    ) else {
        return pixels;
    };
    let mut output = vec![0; pixels.len()];
    transform.transform_pixels(&pixels, &mut output);
    output
}

/// `OpenCV` `INTER_AREA` equivalent: average source area, fractional edges included.
fn area_resize(source: &Rgb32FImage, edge: u32) -> Rgb32FImage {
    let (width, height) = source.dimensions();
    if width.max(height) <= edge {
        return source.clone();
    }
    let scale = f64::from(edge) / f64::from(width.max(height));
    let out_width = ((f64::from(width) * scale).round() as u32).max(1);
    let out_height = ((f64::from(height) * scale).round() as u32).max(1);
    let x_weights = axis_weights(width, out_width);
    let y_weights = axis_weights(height, out_height);
    let mut rows = vec![[0.0f32; 3]; out_width as usize * height as usize];
    for y in 0..height {
        for x in 0..out_width {
            let mut sum = [0.0f32; 3];
            for &(source_x, weight) in &x_weights[x as usize] {
                let pixel = source.get_pixel(source_x, y);
                for channel in 0..3 {
                    sum[channel] += pixel.0[channel] * weight;
                }
            }
            rows[y as usize * out_width as usize + x as usize] = sum;
        }
    }
    let mut output = Rgb32FImage::new(out_width, out_height);
    for y in 0..out_height {
        for x in 0..out_width {
            let mut sum = [0.0f32; 3];
            for (index, &(source_y, weight)) in y_weights[y as usize].iter().enumerate() {
                let row = rows[source_y as usize * out_width as usize + x as usize];
                if index == 0 {
                    for channel in 0..3 {
                        sum[channel] = weight * row[channel];
                    }
                } else {
                    for channel in 0..3 {
                        sum[channel] += weight * row[channel];
                    }
                }
            }
            output.put_pixel(x, y, Rgb(sum));
        }
    }
    output
}

fn axis_weights(source: u32, target: u32) -> Vec<Vec<(u32, f32)>> {
    let scale = f64::from(source) / f64::from(target);
    (0..target)
        .map(|index| {
            let start = f64::from(index) * scale;
            let end = start + scale;
            let cell = scale.min(f64::from(source) - start);
            let first = start.ceil().min(f64::from(source) - 1.0) as u32;
            let last = end.floor().min(f64::from(source) - 1.0) as u32;
            let first = first.min(last);
            let mut weights = Vec::new();
            if f64::from(first) - start > 1e-3 {
                weights.push((first - 1, ((f64::from(first) - start) / cell) as f32));
            }
            for pixel in first..last {
                weights.push((pixel, (1.0 / cell) as f32));
            }
            if end - f64::from(last) > 1e-3 {
                weights.push((last, ((end - f64::from(last)).min(1.0).min(cell) / cell) as f32));
            }
            weights
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::cmyk_to_rgb;

    #[test]
    fn cmyk_pixel_matches_pillow() {
        assert_eq!(cmyk_to_rgb([156, 171, 168, 255]), [156, 171, 168]);
        assert_eq!(cmyk_to_rgb([0, 0, 0, 255]), [0, 0, 0]);
    }
}
