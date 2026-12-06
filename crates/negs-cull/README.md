# negs-cull

OpenPhotoCull's culling analysis, translated 1:1 into a pure Rust crate.
No I/O, no platform frameworks: decoded `image` buffers and Vision boxes in,
verdicts and metrics out.

- Tile-grid Laplacian blur with EXIF bokeh/shake intent and a sharp-region
  rescue.
- Exposure verdict from a luminance histogram.
- Subject vs background focus from face or saliency boxes.
- dHash (`image_hasher` DoubleGradient, 16×16).
- Duplicate clusters (5 s window, Hamming ≤ 10) and 60 s scene groups.
- Average-linkage face clustering at cosine 0.65.

Upstream: `zwoodard/OpenPhotoCull@8824c83`. See `UPSTREAM.md` and
`ATTRIBUTION.md`.

```rust
use image::DynamicImage;
use negs_cull::{blur, exposure, hash};

let image: DynamicImage = image::open("frame.jpg").unwrap();
let gray = image.to_luma8();
let blur = blur::compute_blur(&gray, None);
let exp = exposure::compute_exposure(&gray);
let phash = hash::dhash(&image);
```

`cargo test -p negs-cull`
