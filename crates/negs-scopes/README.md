# negs-scopes

The Develop panel's scopes, as pure Rust: a four-channel histogram and four
256×256 RGBA rasters — RGB waveform, luma waveform, RGB parade and
vectorscope.

```rust
use negs_scopes::{histogram, planes, Frame, Mode};

let preview: Vec<u8> = /* encoded RGBA8 from the developed preview */ vec![0; 4 * 512 * 512];
let frame = Frame::new(&preview, 512, 512).expect("RGBA8 preview");

let histogram = histogram(&frame);
let rasters = planes(&frame);
let shown = rasters.plane(Mode::Vector).expect("a raster for every mode but H");
```

The crate depends on nothing, has no I/O and no platform types, so the same
seam is callable from the macOS app, the CLI and the web build, and upstream
can take it unchanged.

## Contract

| Item | Shape |
| --- | --- |
| Input | encoded display RGB, RGBA8, row-major, explicit byte stride |
| `Histogram` | `red`, `green`, `blue`, `luma`, each `[f32; 256]` in `0.0..=1.0` |
| `Planes` | `rgb`, `luma`, `parade`, `vector`, each exactly 262 144 bytes |
| Trace | `ln(1 + count)` scaled so the densest cell reaches alpha 255 |
| Empty cell | alpha 0, fully transparent |

`Mode::Histogram` has no raster: the UI draws the RGB histogram from the
`Histogram` arrays, as the reference panel does.

## The look in numbers

- **Histogram.** 256 bins, luma `(r*218 + g*732 + b*74) >> 10`, every other
  pixel with a per-row staggered phase, a sigma-2 Gaussian, then a
  normalisation against the 99th-percentile bin.
- **Waveform.** 256 columns × 256 rows; a pixel's column is its x scaled to
  256 and its row is `255 - code`. RGB mode writes each channel's density into
  that channel's RGB component and takes the maximum as alpha.
- **Parade.** Panels at `x < 82`, `87..169` and `x >= 174`; the five-column
  gutters stay transparent. One shared scale keeps the channels comparable.
- **Vectorscope.** Rec.601 Cb/Cr with the 0.836 chroma gain and the radius
  clamped to 127, coloured by inverting the rotation at mid luma. The
  graticule is part of the raster: axes, rings at 64 and 127, and the skin
  line in warm `(255, 200, 150)`.

## Provenance

A behavioural port of RapidRAW's analytics panel, not a source port. See
[`NOTICE`](NOTICE).

```sh
cargo test -p negs-scopes
```
