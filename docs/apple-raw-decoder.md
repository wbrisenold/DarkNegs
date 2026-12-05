# RAW decoding on macOS and other platforms

`spektrafilm-io::raw::RawDecoder` is the platform-neutral development boundary.
A backend receives a file and `RawDecodeOptions` (white balance and orientation)
and returns a full-resolution, top-row-first, linear-sRGB `ImageBuf`. It must
not return a camera JPEG preview. The film engine, preview sizing and export
writers do not depend on native framework types.

The decoder is a saved part of the edit (`io.raw_decoder`): `auto` (the
default), `apple`, `flashraw` or `rawler`. Choosing one keeps previews and
exports on the same developer for that photograph, and the Inspector's
Auto corrections section exposes the choice for RAW files. `FlashRaw` is the
portable Rust developer (its own demosaic and camera colour, reconstructed
highlights, no noise reduction); it is never part of `Auto`. The dependency is
the upstream repository on `main`, not a vendored copy or a frozen release:
`cargo update -p flashraw` advances the lockfile's commit, and no demosaic,
colour or orientation maths is re-implemented in `flashraw_decoder.rs`. `rawler` and
FlashRaw ignore `decode_scale` and develop the whole sensor, so a FlashRaw
preview is downsampled after the fact rather than read small.

`RawDecoderPreference::Auto` tries Apple RAW 9, Apple RAW 8, then rawler on
macOS, and rawler elsewhere. Each Apple attempt creates a fresh filter, checks
the file's `supportedDecoderVersions` (including the separate DNG identifiers),
sets that version explicitly, and requires a completed render with finite
pixels. An unsupported version, missing output or failed render advances to
the next decoder; file I/O, excessive dimensions and allocation failures stay
fatal. There is no camera-model or extension allowlist.

The returned `DecodedRaw` records the actual backend and Apple's exact
`decoder_version`. Explicit `Apple` tries 9 then 8 without rawler; `Apple9`,
`Apple8` and `Rawler` force one decoder for compatibility diagnostics.
Additional platform/vendor implementations can implement `RawDecoder` and be
registered in this routing module without altering film processing.

The existing `load_image_with_wb`, `load_raw`, `load_raw_with_wb`, and
`load_raw_unoriented` APIs use Auto. The native helper, cross-platform GUI, CLI
and f64 exporter therefore share the same policy and white-balance processing.
There is no external conversion subprocess, and previews and exports share this
policy: an interactive frame (`decode_scale < 1`) is read by the same decoder as
the export, so the frame being judged is the frame being exported. Apple honours
the scale with `CIRAWFilter.scaleFactor`; rawler ignores it and decodes the whole
sensor, which now happens only for files Apple refuses, and those export through
rawler as well. The previous preview-only rawler path rested on an unmeasured
claim that Apple's reduced read stays expensive. Measured on three `web/sample`
DNGs (Intel `x86_64-apple-darwin`, release, warm, median of three): Apple's 38 %
read takes 110 / 109 / 108 ms against 143 / 91 / 109 ms for the rawler full read
it replaced, and 203 / 201 / 196 ms for a full Apple export. A preview and an
export therefore no longer differ in demosaic, highlight handling or camera
matrix; [`preview_export_decoder.rs`](../crates/spektrafilm-io/tests/preview_export_decoder.rs)
fails if they ever disagree again. The rest of the ingest path is reviewed in
[`raw-ingest-review.md`](raw-ingest-review.md).

## Apple development and quality contract

The macOS-only Objective-C bridge is statically linked into each Rust executable
and links system frameworks. No Swift runtime or separate decoder installation
is needed. The `apple-raw` Cargo feature is on by default but only builds native
code on macOS. `--no-default-features` builds a portable rawler-only IO crate.

Apple runs at native size with draft mode off. Baseline exposure, exposure,
shadow bias, global/local tone boosts, gamut mapping, noise reduction,
sharpening, contrast, detail and moire adjustments are explicitly disabled
where supported. Lens correction follows `RawDecodeOptions::lens_correction`
(`io.lens_correction` in params; off unless set) where Apple supports the file.
Where it does not, the decoder applies the corrections Negs reads itself
(`crate::lens`, as on the rawler path) to Apple's unoriented image and then
orients it, provided rawler develops the same frame. It reports support
either way; see
[the lens corrections plan](lens-corrections-plan.md). Apple's highlight colour recovery remains enabled:
it reconstructs clipped sensor channels and prevented a pink saturated sky in
the D750 comparison. It is part of the RAW development, not a tone boost.
Product policy: keep highlight reconstruction enabled where supported, with no
user-facing option. The rawler and LibRaw paths reconstruct clipped camera
channels from the unclipped channels' local ratios before the colour matrix
(`reconstruct_clipped_channels` in `crates/spektrafilm-io/src/lib.rs`), and keep
the near-white neutral blend only for pixels with no recoverable ratio. The
algorithms differ — Apple's implementation is opaque — so this is shared intent,
not pixel parity.
This preserves a linear input for film simulation rather than applying Apple's
default photographic look. Noise is intentionally retained.

Core Image works and renders in extended linear sRGB at float32 RGBA precision;
the bridge drops alpha into float RGB without an 8/16-bit image roundtrip.
Rendering is checked through `CIRenderTask` completion. Rust rejects non-finite
pixels and retains signed values outside the sRGB gamut. There is no upper
clamp in the bridge or Rust conversion. The f64
export widens these same decoded f32 values; it does not invent additional RAW
precision. Apple's internal camera processing remains Apple's implementation.

As Shot retains Apple's camera white balance. The other modes request a D65
neutral and share the established CAT02/ACES adaptation/tint implementation.
Apple's orientation is applied once (or explicitly disabled); its active-area
crop can differ from rawler. Do not infer a loss of resolution from a comparison
between stored sensor borders and the active photograph.

Apple and rawler use different demosaicing and camera calibration, so their RGB
outputs need not match. Numerical differences are not a quality ranking. Camera
JPEGs also contain a separate look. Quality assessment should cover orientation,
detail, shadow colour, high-contrast edges and highlight range at actual size,
with the exact input and rendering settings recorded. Camera/profile support
is determined at runtime and depends on macOS; this implementation does not
claim universal HE★ support on every supported macOS release.

The bridge bounds dimensions before allocating its output (maximum 200 MP).
Apple's internal allocations and decoding are controlled by the OS framework.

## Reproducing comparisons

```bash
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --release -p spektrafilm-io --example raw_decoder_probe
target/release/examples/raw_decoder_probe --decoder apple --iterations 6 /path/photo.NEF
target/release/examples/raw_decoder_probe --decoder apple9 /path/photo.ORF
target/release/examples/raw_decoder_probe --decoder apple8 /path/photo.ORF
target/release/examples/raw_decoder_probe --decoder auto /path/photo.ORF
target/release/examples/raw_decoder_probe --decoder rawler --iterations 6 /path/photo.NEF
python3 scripts/parity/compare_raw_decoders.py --output-dir /tmp/raw-study \
  --input 'he_star=/path/HE.NEF' --input 'lossless=/path/lossless.NEF' --artifacts
```

The probe measures the complete shared RAW loading path, excluding statistics,
artifact writing and film rendering. First-call latency is separate from the
median of later iterations. Fresh process does not mean a purged disk or shader
cache. The macOS script also measures process peak resident memory; that includes
probe statistics buffers and may omit GPU allocations. Failed HE★ decoding with
stock rawler is recorded as unsupported, not represented as a speed comparison.

`--output DIR` stores private float32 linear-RGB data, a display preview and a
JSON report for closer inspection. `--no-orient`, `--lens-correction`, `--wb`,
`--temperature` and `--tint` exercise development options. Do not publish personal photographs or
their absolute paths when sharing reports.

Tests include ordered fallback/early-stop behavior, fatal-error classification,
explicit generation parsing, malformed WB, existing generated DNG
preview/export parity, portable builds, and an explicitly opt-in real-file test:

```bash
SPEKTRAFILM_RAW_TEST_FILE=/path/photo.NEF MACOSX_DEPLOYMENT_TARGET=14.0 \
  cargo test -p spektrafilm-io apple_raw_orientation_white_balance_and_highlights -- --ignored
```

The real-file test verifies upright/unoriented consistency, exact Daylight /
Custom 6504 K identity, changed custom WB and finite output. Missing input fails
that requested test. Normal CI intentionally marks it ignored rather than
pretending that proprietary camera fixtures were tested.

Primary references:
- [CIRAWFilter](https://developer.apple.com/documentation/coreimage/cirawfilter)
- [Baseline exposure and linear response](https://developer.apple.com/documentation/coreimage/cirawfilter/baselineexposure)
- [CIRenderDestination](https://developer.apple.com/documentation/coreimage/cirenderdestination)

Public support/performance research comparing Apple with LibRaw is recorded in
[the LibRaw comparison](libraw-apple-public-comparison-2026-10.md).
