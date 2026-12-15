# RAW ingest review: decoding, demosaic and colour before the film engine

> **Historical review.** This records the pre-FlashRaw ingest path. FlashRaw now
> develops every RAW; rawler is metadata-only.

Question: before a photograph reaches the Spektrafilm engine, is the ingest path
the best available — decoder, demosaic, white balance, colour conversion — or is
quality being lost before the film model ever runs?

Short answer: **the colour and metadata handling is better than most RAW
software; the Bayer demosaic was two generations behind and is now DCB, ported
from LibRaw; and on macOS the preview and the export still do not use the same
decoder.** The remaining fix is inside `spektrafilm-io` and does not touch the
engine.

The engine receives **linear light, sRGB primaries, D65, unclamped** (negative
and >1 values survive), documented in [`colour-management.md`](colour-management.md).
Every finding below is about how that image is produced.

## The pre-FlashRaw path

| Stage | What runs | Where |
| --- | --- | --- |
| Decoder choice | macOS `Auto`: Apple RAW 9 → Apple RAW 8 → rawler, per file. Other platforms: rawler, with LibRaw unpacking the files rawler cannot parse | `crates/spektrafilm-io/src/raw/mod.rs:224-280`, `crates/spektrafilm-io/src/lib.rs:505-520` |
| Preview decode | The same decoder as the export; Apple reads at `decode_scale` through `scaleFactor`, rawler reads the whole sensor and ignores the scale (only for files Apple refuses) | `crates/spektrafilm-io/src/lib.rs:199-240` |
| Apple settings | Native size, draft off, baseline exposure 0, boost/boost-shadow 0, extended dynamic range 0, highlight recovery **on** where supported, neutral chromaticity D65 unless "as shot", extended linear sRGB working space | `crates/spektrafilm-io/src/raw/apple_raw.m:134-217` |
| rawler develop | `Rescale → Demosaic → FujiRotate → CropActiveArea → WhiteBalance → CropDefault`, with rawler's `Calibrate` and `SRgb` steps removed and replaced below | `crates/spektrafilm-io/src/lib.rs:598-650` |
| Bayer demosaic | **DCB**, ported from LibRaw (`user_qual` 4); PPG stays selectable as `BayerDemosaic::Ppg` | `vendor/rawler/src/imgop/sensor/bayer/dcb.rs` |
| X-Trans demosaic | **Markesteijn, one pass** by default; bilinear for speed | `vendor/rawler/src/imgop/develop.rs:128-133`, `:250-251` |
| Camera → working space | Pseudo-inverse of `xyz2cam · sRGB→XYZ(D65)`, Bradford-adapted from whichever illuminant the file carries (D65, A, B, C, D50, D55, D75, daylight, flash — first match) | `crates/spektrafilm-io/src/lib.rs:741-810` |
| Highlight handling | No reconstruction; above 85 % of the white level each pixel is blended toward the neutral of the same luminance, fully at the white level | `crates/spektrafilm-io/src/lib.rs:729-810` |
| White balance | As shot, daylight, tungsten, custom temperature/tint, Darktable camera presets (+ fine tune), ITCWB estimator | `crates/spektrafilm-io/src/white_balance.rs` |
| Geometry | DNG opcodes (gain maps pre- and post-demosaic), lens profiles from DNG, Sony and Fujifilm metadata; Apple's own correction where it supports the file | `crates/spektrafilm-io/src/gain_map.rs`, `crates/spektrafilm-io/src/lens/`, `crates/spektrafilm-io/src/lib.rs:541-575` |
| Preview sizing | The developed image is area-downsampled after load | `crates/spektrafilm-native/src/main.rs:920-935` |

## What is already best-in-class

- **Apple RAW with the photographic look turned off.** Baseline exposure,
  boost, shadow boost, extended dynamic range, noise reduction, sharpening,
  contrast and detail are all disabled, rendered through an RGBAf context in
  `kCGColorSpaceExtendedLinearSRGB`. Most apps that "use Apple RAW" accept the
  rendered JPEG-like pipeline and then cannot get linearity back.
- **Its own calibrate step instead of rawler's.** rawler's `Calibrate` ends with
  `clip_euclidean_norm_avg`, which floors negative channels and rescales pixels
  with a channel above 1 — destroying linearity in bright but unclipped
  highlights. Negs removes that step and desaturates only near the sensor's
  white level (`lib.rs:723-810`). This is a real correctness improvement over
  the library default, and it is why values reach the engine unclamped.
- **Decode coverage by fallback, not by allowlist.** rawler first, LibRaw for
  what rawler cannot parse, Apple 9 then Apple 8 on macOS, with per-file
  fallback and no camera list to rot.
- **DNG gain maps and opcode-based lens correction**, including pre-demosaic
  application where the opcode says so — many editors apply these at the wrong
  stage or not at all.
- **Camera white balance from Darktable's table** plus ITCWB, rather than only
  as-shot or a temperature slider.
- **Panic containment** around rawler's develop path for malformed files
  (`lib.rs:617-650`).

## Findings, by impact

### F1. The Bayer demosaic was PPG, and PPG is no longer the default anywhere serious

`vendor/rawler/src/imgop/develop.rs` used `PPGDemosaic::new()` for every Bayer
sensor. rawler 0.8.0 (the current release) exposes only bilinear, PPG and
superpixel for Bayer — there is no RCD, AMaZE, DCB, LMMSE or VNG in the crate
([rawler API index](https://docs.rs/rawler/latest/rawler/all.html)).

**Fixed:** DCB is ported in `vendor/rawler/src/imgop/sensor/bayer/dcb.rs`
(LibRaw's `dcb_demosaic.cpp`, kept under its BSD-3 notice) and is
`BayerDemosaic::default()`, so previews and exports on every platform demosaic
with it; PPG remains selectable as `BayerDemosaic::Ppg` for comparisons. The
port keeps LibRaw's stage order and arithmetic instead of reimplementing the
algorithm: direction decision from local contrast, direction-map correction,
chroma interpolation, then the enhancement pass. Measured engine-only on a
4.4 MP Bayer DNG (`web/sample/DSC_6426.dng`, Intel, `intel-debug`): the develop
step is 81 ms with DCB against 39 ms with PPG.

That matters because the rest of the field moved on:

- darktable's manual: PPG "used to be darktable's default demosaic algorithm. It
  is fast, but other algorithms generally yield better results… AMaZE and RCD
  offer better reconstruction of high-frequency content (finer details, edges,
  stars)… Since RCD now offers similar performance to PPG, but with better
  results, it is now the default algorithm."
  ([darktable 5.6, demosaic](https://docs.darktable.org/usermanual/5.6/en/module-reference/processing-modules/demosaic/))
- RawTherapee ships AMaZE, RCD, DCB, LMMSE, IGV, AHD and others for Bayer
  ([RawPedia, Demosaicing](https://github.com/RawTherapee/RawPedia/blob/master/content/Demosaicing/index.md)).
- LibRaw's baseline is AHD with DCB available (`user_qual` 3 and 4); AMaZE exists
  only in abandoned GPL demosaic packs, so LibRaw is not the escape hatch
  ([LibRaw API](https://www.libraw.org/docs/API-datastruct-eng.html)).
- RapidRAW, which is built on the same rawler decoder, runs **RCD with residual
  interpolation** for Bayer and **Markesteijn, 3 passes** for X-Trans, with
  rawler's CPU path only for unusual sensors
  ([RapidRAW RAW processing](https://www.getrapidraw.com/docs/technical/raw-processing)).

Where it used to bite: **all previews on every platform**, **every export on
Windows, Linux, the CLI and the web build**, and macOS exports only when Apple
cannot read the file. A macOS full-resolution export goes through Apple, so the
person exporting on this workstation saw Apple's demosaic while the same file
exported from the CLI showed PPG's maze and zipper artefacts at the same
settings. The port closes the rawler half of that; F2 closed the
Apple/rawler split.

### F2. On macOS the preview was not the export

Previews (`decode_scale < 1`) forced rawler; full-resolution exports use Apple
RAW. So the image used to judge a look had PPG's detail and none of Apple's
highlight recovery, while the export had both from a different pipeline. (Noise
reduction and sharpening are disabled on the Apple path, so they were not part
of the difference.) The colour maths differed too: Apple applies its own camera
matrix and highlight recovery, Negs its own pseudo-inverse matrix and
desaturation.

**Fixed:** previews now use the same decoder as the export — `Auto`, i.e. Apple
RAW 9/8 where it reads the file and rawler where it declines, which is also the
export path for that file. The unmeasured premise (Apple's reduced read is too
slow for previews) was wrong: on three `web/sample` DNGs (Intel
`x86_64-apple-darwin`, release, warm, median of three) Apple's 38 % read is
110 / 109 / 108 ms against 143 / 91 / 109 ms for the rawler full read, and its
full export is 203 / 201 / 196 ms. `crates/spektrafilm-io/tests/preview_export_decoder.rs`
fails if a preview and an export ever choose different decoders again.

`docs/apple-raw-decoder.md` carried a stale "no preview-only Apple path"
sentence before this split; it now documents the shared policy and the
measurement.

### F3. X-Trans gets one Markesteijn pass, not three

`XTransDemosaic::Markesteijn` is documented in the vendored source as
"Markesteijn, one pass: sharp, the default" (`develop.rs:128-133`). RawTherapee
offers 1-pass and 3-pass; RapidRAW uses 3-pass. One pass is the right call for
previews; for exports from a Fuji file it is leaving detail and colour accuracy
on the table.

### F4. Highlight behaviour is three different policies

Apple: highlight recovery enabled where supported (`apple_raw.m:163-164`).
rawler path: clipped camera channels are rebuilt from the unclipped channels'
local ratios before the colour matrix (`reconstruct_clipped_channels` in
`lib.rs`). LibRaw fallback: the same pipeline over LibRaw's unpacked data. A
pixel clipped in every channel, or with no unclipped colour around it, still
uses the near-white neutral blend. The policy is shared intent — reconstruct
where the sensor has a signal left, neutralise only where it has none. Apple's
algorithm is opaque, so this does not claim pixel parity.

### F5. Colour is "matrix to sRGB", not "camera profile"

`lib.rs:782` computes `pseudo_inverse(normalize(xyz2cam · SRGB_TO_XYZ_D65))` and
applies it. There is no DCP handling — no `HueSatMap`, no `LookTable`, no
per-illuminant profile interpolation, no Adobe dual-illuminant blend. A single
illuminant is picked from `[D65, A, B, C, D50, D55, D75, Daylight, Flash]` and
Bradford-adapted to D65.

For this application that is defensible: the engine is a physical film model and
should not inherit Adobe's creative look tables. The cost is metameric error for
cameras whose matrices are only good at one illuminant, and slightly wrong hue
for saturated colours — the exact thing a spectral film model then amplifies.
Worth stating explicitly rather than leaving as an accident of the pipeline.

### F6. A "reduced" preview still develops the whole sensor

`decode_scale` is passed to `decode_raw`, but `RawlerDecoder::decode` ignores it
(`raw/mod.rs:130-144`); only Apple's path uses it. The preview therefore does a
full decode, a full-resolution PPG demosaic and a full matrix pass, and only then
area-downsamples (`main.rs:920-935`). That is why the preview path chooses rawler —
Apple's filter initialisation is expensive — but it pays full-resolution
demosaic cost instead of reading a reduced frame.

## Recommendations, in order

| # | Change | Why | Status |
| --- | --- | --- | --- |
| R1 | A modern Bayer demosaic: **DCB (BSD-3 in LibRaw, so the cleanest to port) or AHD (LGPL-2.1/CDDL)**, both already vendored and both licensable into LGPL-2.1 rawler | Closes F1 for every platform but macOS, and for macOS files Apple rejects | **Done**: `DcbDemosaic` in `vendor/rawler/src/imgop/sensor/bayer/dcb.rs`, default `BayerDemosaic` for previews and exports; PPG kept as `BayerDemosaic::Ppg` |
| R2 | One decode path for preview and export on macOS, decided by measurement rather than the current comment | F2: judging a look on a different pipeline than the one that exports | **Done**: previews use `Auto` at `decode_scale`; measured Apple 38 % read 108–110 ms vs rawler full 91–143 ms (Intel, release, warm); regression test `preview_export_decoder.rs` |
| R3 | Markesteijn **3-pass** for X-Trans renders, 1-pass for previews | F3 | **Done**: `XTransDemosaic::Markesteijn3`, chosen by `decode_scale` in `lib.rs`; full-resolution loads get three passes |
| R4 | One highlight policy across the Apple, rawler and LibRaw paths | F4: one look, one behaviour across platforms | **Done**: `reconstruct_clipped_channels` rebuilds clipped camera channels from local unclipped ratios before the matrix on the rawler and LibRaw paths; Apple's recovery stays on, and the near-white blend remains for pixels with no recoverable ratio. Unit-tested in `crates/spektrafilm-io/src/lib.rs`; confirmation on a real clipped file is still the user's |
| R5 | Write down the colour decision: matrix-to-sRGB, no DCP, on purpose | F5: prevents a future "fix" from importing a look table the film model should own | **Done**: "RAW: the camera matrix, not a camera profile" in [`colour-management.md`](colour-management.md) |
| R6 | Fix the stale decoder-policy sentence and link this review from it | F2's navigation hole | **Done**: `docs/apple-raw-decoder.md` now states the preview exception and links here |

## What was not measured

No image comparison was run for this review. The PPG-behind-the-field claim
rests on the published positions of darktable, RawTherapee and RapidRAW and on
the vendored source, not on a measurement of Negs output; the preview/export
divergence is read from the routing code, not measured on a real file. DCB has
unit tests for a smooth gradient, a flat field and its difference from PPG, and
a develop-time probe (`crates/spektrafilm-io/tests/dcb_demosaic.rs`), but no
paired detail/chroma-artefact metric: a same-file PPG-vs-DCB render on a test
chart and a high-frequency photograph is still the way to prove the quality
claim.

## Sources

Repository (primary):

- `crates/spektrafilm-io/src/lib.rs`, `src/raw/mod.rs`, `src/raw/apple_raw.m`,
  `src/white_balance.rs`, `src/gain_map.rs`, `crates/spektrafilm-native/src/main.rs`
- `vendor/rawler/src/imgop/develop.rs` (rawler 0.8.0, vendored)
- [`docs/apple-raw-decoder.md`](apple-raw-decoder.md), [`docs/colour-management.md`](colour-management.md)

External:

- [darktable 5.6 demosaic module](https://docs.darktable.org/usermanual/5.6/en/module-reference/processing-modules/demosaic/)
- [RawTherapee RawPedia: Demosaicing](https://github.com/RawTherapee/RawPedia/blob/master/content/Demosaicing/index.md)
- [LibRaw API: `user_qual`](https://www.libraw.org/docs/API-datastruct-eng.html)
- [rawler 0.8.0 API index](https://docs.rs/rawler/latest/rawler/all.html) and
  [crates.io](https://crates.io/crates/rawler) (0.8.0 is the latest release;
  its notes include a PPG artefact fix, [#722](https://github.com/dnglab/dnglab/releases/tag/v0.8.0))
- [RapidRAW: RAW processing](https://www.getrapidraw.com/docs/technical/raw-processing)
- [Apple CIRAWFilter](https://developer.apple.com/documentation/coreimage/cirawfilter)
