//! `io.raw_decoder` is saved with the edit. This proves the value the
//! inspector writes survives the params JSON and reaches `decode_raw`.

use std::path::PathBuf;

use serde_json::json;
use spektrafilm_core::params::RuntimeParams;
use spektrafilm_io::raw::{RawDecodeOptions, decode_raw};

fn sample() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/sample/IMG_0316.dng")
}

#[test]
fn flashraw_selection_reaches_decode_raw() {
    let params: RuntimeParams = serde_json::from_value(json!({
        "io": { "raw_decoder": "flashraw" }
    }))
    .expect("params JSON");
    assert_eq!(
        params.io.raw_decoder,
        spektrafilm_io::RawDecoderPreference::FlashRaw
    );

    let decoded = decode_raw(
        &sample(),
        RawDecodeOptions::default(),
        params.io.raw_decoder,
    )
    .expect("native FlashRaw decode");
    assert_eq!(decoded.decoder, "flashraw");
    assert!(decoded.image.width > 0 && decoded.image.height > 0);
    assert!(decoded.image.data.iter().all(|v| v.is_finite()));
}
