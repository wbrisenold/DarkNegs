//! The frame being judged is the frame being exported: on macOS a preview and
//! an export of the same file must come from the same RAW decoder.

use std::path::{Path, PathBuf};

use spektrafilm_io::{
    Formats, InputInterpretation, LensCorrection, RawDecoderPreference, RawWhiteBalance,
    load_image_colour, load_image_colour_scaled,
};

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web/sample")
        .join(name)
}

#[test]
fn preview_and_export_use_the_same_decoder() {
    let path = sample("DSC_6426.dng");
    if !path.exists() {
        eprintln!("skipping: {} is missing", path.display());
        return;
    }
    let wb = RawWhiteBalance::default();
    let lens = LensCorrection::default();
    let interpretation = InputInterpretation::default();
    let preview = load_image_colour_scaled(
        &path,
        Formats::Any,
        wb,
        lens,
        &interpretation,
        0.38,
        RawDecoderPreference::Auto,
    )
    .expect("preview");
    let export = load_image_colour(
        &path,
        Formats::Any,
        wb,
        lens,
        &interpretation,
        RawDecoderPreference::Auto,
    )
    .expect("export");

    assert_eq!(
        preview.colour.summary, export.colour.summary,
        "preview and export must use the same decoder"
    );
    assert_eq!(
        preview.full_size,
        (export.image.width, export.image.height),
        "a reduced preview still reports the whole photograph's size"
    );
    assert_eq!(preview.colour.source, export.colour.source);
}

/// Where Apple reads the file it can honour the requested scale, so the
/// preview is a smaller copy rather than a full decode that is thrown away.
#[cfg(all(target_os = "macos", feature = "apple-raw"))]
#[test]
fn apple_preview_is_actually_reduced() {
    let path = sample("DSC_6426.dng");
    if !path.exists() {
        eprintln!("skipping: {} is missing", path.display());
        return;
    }
    let interpretation = InputInterpretation::default();
    let preview = load_image_colour_scaled(
        &path,
        Formats::Any,
        RawWhiteBalance::default(),
        LensCorrection::default(),
        &interpretation,
        0.38,
        RawDecoderPreference::Auto,
    )
    .expect("preview");
    let export = load_image_colour(
        &path,
        Formats::Any,
        RawWhiteBalance::default(),
        LensCorrection::default(),
        &interpretation,
        RawDecoderPreference::Auto,
    )
    .expect("export");
    assert_eq!(preview.colour.summary, export.colour.summary);
    let long = |width: u32, height: u32| width.max(height);
    let (small, whole) = (
        long(preview.image.width, preview.image.height),
        long(export.image.width, export.image.height),
    );
    assert!(
        small * 100 < whole * 50,
        "preview long side {small} is not about 38% of {whole}"
    );
}
