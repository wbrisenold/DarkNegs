# Upstream upgrades available to Negs — engines, decoders, models

Research date: **3 December 2026**. Scope: which outside projects could be adopted
the way FlashRaw was — a second implementation behind one setting — and in which
other parts of the pipeline a newer upstream already beats what we run.
Read against this checkout (`main`; unrelated work is uncommitted), the rules in
`AGENTS.md`, and the existing reviews linked below.

Nothing here is implemented. Every claim is either read from this repository or
from the project that owns it; the source is named next to it.

## Short answer

- **A second film engine is possible and cheap to license, but expensive to
  own.** Fotufilm's engine is Apache-2.0, Swift + Halide, and exposes a SwiftPM
  library (`FotufilmCore` + `FotufilmMetal`) with a documented backend
  protocol. Its *profiles* are already in Negs: 29 of its 47 stocks were ported
  into the Spektrafilm model at commit `96623ba`. The gap that remains is 17
  profiles, not an engine.
- **The highest-value non-film upgrade is not a new engine**: a modern Bayer
  demosaic beyond DCB (RCD/AMaZE), highlight reconstruction (our own open issue
  #72), and lensfun-rs for the lenses DNG/Sony/Fuji metadata cannot correct.
- **One genuinely new capability** is worth considering: neural denoise as an
  *optional* per-photo step (NAFNet/NIND ONNX models), because the app currently
  has only a chroma filter and no luminance denoise. Everything else on the
  model side (masks, culling) already uses Apple Vision and does not need SAM.

## 1. The Fotufilm engine as a second engine

### What we already have

Fotufilm is a real, independent project (Swift engine, Halide kernels, 47
profiles, CLI, Mac app, Resolve/FCP plugins, WebGPU demo), not a branch of
Spektrafilm — its author says so explicitly
([PIXLS announcement](https://discuss.pixls.us/t/fotufilm-an-open-source-film-simulation-engine/60539),
[repo](https://github.com/DhaliwalX/fotufilm-engine)).

Negs already imports it as **data**:

| Thing | Where | State |
| --- | --- | --- |
| 29 converted profiles | `data/profiles/`, licence in `data/FOTUFILM_LICENSE.txt` | ported at upstream `96623ba` (CC BY-SA 4.0) |
| Provenance in the UI | `catalog.rs` (`"fotufilm"`, `"manufacturer_data"`), Settings › Fotufilm films (`all`/`datasheets`/`off`) | shipped |
| Converter + comparisons | `tools/fotufilm_port/`, `research/fotufilm/` | shipped |
| Per-stock grain | `data/presets/grain.toml` Negs-only blocks, `docs/handoff-fotufilm-grain.md` | shipped |

So the app can already *switch Fotufilm films on and off* — as films inside our
engine. That is the cheap form of the feature the request describes.

### What the 17 missing profiles are

From the upstream manifest (`licenses/FILM-PROFILES.txt`) minus the 29 ported:
`c200`, `ektachromee100`, `ektar100`, `gold200`, `instaxmini`, `instaxwide`,
`kodachrome64`, `lomochromepurple`, `portra400`, `pro400h`, `superia400`,
`ultramax400`, `verita200d`, `vision250d`, `vision500t`, plus `trix400` and
`doublex5222`, which the owner deliberately keeps as Negs' own versions
(`docs/handoff-fotufilm-bw.md`).

That list is the popular half of the catalogue — Portra 400 and Gold 200 are the
two stocks users ask for first.

### What embedding the actual engine costs

Upstream documents the contract in
[`docs/rendering-integration.md`](https://github.com/DhaliwalX/fotufilm-engine/blob/main/docs/rendering-integration.md):
`FotufilmCore` + `FotufilmMetal` are SwiftPM products; the host implements
`FilmRenderBackend` (`develop`, `developRegion`, `spatialSupport`,
`detailMeasurements`), must support **concurrent requests**, observe
**cancellation**, and use `exactMath` for reference renders. Grain is a separate
asset system (`FilmGrainAsset`, `installAssetProvider`).

Translated to this repository:

| Cost | Why |
| --- | --- |
| A second edit model | Fotufilm's `EditState` (film, paper, printer lights, negative view, HDR, histograms) is not our params tree; either we map ours onto theirs (lossy) or we store a parallel state |
| A second renderer path | `macos/Package.swift` has one executable target and one dependency (Sparkle); adding `FotufilmCore`/`FotufilmMetal` pulls Halide at build and runtime (MIT notice travels with the binary — [third-party notices](https://fotufilm.com/third-party.html)) |
| Three platforms become one | The Rust core serves macOS, Windows, Linux, CLI and the web; a Swift engine serves macOS only, so previews and exports stop agreeing across targets |
| Preview/export parity | The whole `raw-ingest-review.md` F2 lesson (one decoder for preview and export) would have to be re-earned per engine |
| Golden/CI cost | 496 golden renders and the parity harness assume one model; a second engine needs its own corpus and its own ceilings |
| Per-photo switching | Needs a params field (e.g. `io.film_engine`), `presets::KEPT`, routing through preview, export, thumbnail, Original and tiled export — exactly the shape of `io.raw_decoder`, which took a full pass through every one of those call sites |

Halide JIT does run on Intel macOS, so the workstation target is not a blocker;
the blocker is surface area, not architecture.

### Recommendation

1. **Finish the profile port first** (15 films). It is days, not weeks, reuses
   `tools/fotufilm_port/`, and delivers the visible result — Portra 400, Gold
   200, Ektar 100, Ektachrome E100, Provia 100F, Vision3 — without a second
   engine.
2. **Only if a stock cannot look right in our model** (as the B&W handoff put
   it) consider the embedded engine, and then behind `io.film_engine` with
   macOS-only support stated in the UI, a loud fallback on other targets, and
   separate goldens.
3. **Prior art that this is feasible**: SpektraLab-Android ships *both* engines
   in one app — a C++/Metal port of Spektrafilm and a C++ host around Fotufilm's
   kernels — and reports 72 films across the two
   ([repo](https://github.com/SAINTTaiYi/SpektraLab-Android)). It is a
   community port under GPL-3, not upstream, but it is a working shape.

Licence note: the engine is Apache-2.0 and the repo profiles are CC BY-SA 4.0,
but the *Mac app's* Starter pack (Gold 200, Tri-X 400, Provia 100F) is
CC BY-ND 4.0 ([fotufilm.com/licence](https://fotufilm.com/license.html)). Port
only from the GitHub repository, which is what `data/FOTUFILM_LICENSE.txt`
already records.

## 2. RAW ingest — what changed upstream

| Project | Current | What it adds | Fit here |
| --- | --- | --- | --- |
| **rawler** (dnglab) | 0.8.0, 30 Aug 2026 | X-Trans bilinear, PPG artefact fix (#722), CR3 lens resolver from aperture/focal length, new bodies (X-T30 III, A7 V, S5 II, OM-5 II), `process-raw` command ([release](https://github.com/dnglab/dnglab/releases/tag/v0.8.0)) | We vendor 0.8.0 already, plus DCB; nothing to rebase today. Our vendor patch is still the only modern Bayer demosaic in that crate |
| **FlashRaw** | git `main` @ `144b28ea` (0.5.3), MIT/Apache-2.0 | Already integrated as `io.raw_decoder = flashraw` | Done |
| **LibRaw** | 0.22.x | Unpacking fallback we already use | No change |
| **lensfun-rs** | 0.7.0, pure Rust, LGPL-3.0-or-later | Port of LensFun 0.3.4 verified against the C++ original (1,640 A/B cases, max 4.9e-4 px), bundled ~5 MB database, no C toolchain ([crates.io](https://crates.io/crates/lensfun), [repo](https://github.com/vdavid/lensfun-rs)) | **Fits Phase 3** of [`lens-corrections-plan.md`](lens-corrections-plan.md) exactly (Nikon, Canon, everything without embedded metadata) |

Note on FlashRaw's own benchmark page: it compares against rawler 0.8's **PPG**
path. Negs runs DCB, so our decode-plus-demosaic comparison is not the one that
page measures.

## 3. Demosaic and highlights — the two remaining quality gaps

These are already written down in [`raw-ingest-review.md`](raw-ingest-review.md)
as F1/F3/F4 and issue [#72](https://github.com/wbrisenold/DarkNegs/issues/72);
the 2026-12 news is that the licences line up for a direct port.

- **RCD or AMaZE for Bayer.** rawler has bilinear, PPG and superpixel only; we
  added DCB. RawTherapee (GPL-3) and darktable (GPL-3) both ship RCD/AMaZE, and
  this repo is GPL-3, so a port is licence-clean with attribution — the same
  arrangement DCB already has (BSD-3 notice kept in
  `vendor/rawler/src/imgop/sensor/bayer/dcb.rs`). Measurable with the existing
  develop-time probe (`crates/spektrafilm-io/tests/dcb_demosaic.rs`) plus a
  high-frequency fixture.
- **Highlight reconstruction.** Today: Apple recovers where it can, our rawler
  path only desaturates near white, LibRaw inherits that — three policies for
  one look (F4). Candidates: RawTherapee's colour propagation and darktable's
  guided-laplacians, both GPL-3. This closes an issue we opened ourselves and
  removes a preview/export divergence class rather than adding a feature.
- **X-Trans 3-pass** is already implemented (`XTransDemosaic::Markesteijn3` by
  `decode_scale`), so nothing to import there.

## 4. Denoise — the one genuinely new capability

Today the engine has a chroma filter (`crates/spektrafilm-core/tests/chroma_denoise.rs`)
and no luminance denoise. The candidates, with what they actually are:

| Option | Licence | Shape | Verdict |
| --- | --- | --- | --- |
| **NAFNet** (megvii) | MIT checkpoints, parts Apache-2.0 | 512×512 ONNX graphs, tiled inference; used by Almaz through ONNX Runtime with the CoreML EP ([repo](https://github.com/yogthos/almaz)) | Best fit for a per-photo "Denoise" toggle |
| **RawNIND UtNet2** | GPL-3 (darktable-ai) | Pre-demosaic 4-channel Bayer model that also demosaics at 2×, plus a linear 3→3 variant ([model card](https://github.com/darktable-org/darktable-ai/blob/master/models/rawdenoise-nind/README.md)) | Highest quality ceiling, but it replaces our demosaic choice — conflicts with `io.raw_decoder` and DCB |
| **OIDN 2.5.1** | Apache-2.0, `oidn` crate MIT, bundled x86_64 macOS | Ray-tracing denoiser expecting albedo/normal aux buffers | Wrong tool for photographs; do not adopt |
| **SonyResearch / LED / PNNP** | MIT | Research pipelines, Python + dark-frame calibration | Not product-shaped |

Runtime: `ort` (Apache-2.0/MIT, ONNX Runtime 1.31, CoreML EP) is the practical
choice; `ort-tract` is the pure-Rust fallback without CoreML. Two caveats to
verify before committing: the CoreML EP's official packaging is arm64-first
(macOS x86_64 needs its own build or the CPU EP), and model weights add tens of
MB to the bundle, which the current packaging gate does not budget for.

Keep it **off by default and never in the film path**: the film model is the
product's identity, and a learned denoiser changes grain statistics that
`grain.toml` and the statistics tests pin.

## 5. Upscaling — attractive, but against the current contract

Real-ESRGAN is BSD-3 with an MIT ncnn/Vulkan implementation and a portable
macOS binary for Intel/AMD/NVIDIA GPUs
([repo](https://github.com/xinntao/Real-ESRGAN)). The blocker is product, not
licence: [`upscale-plan.md`](upscale-plan.md) deliberately made Image Size a
**deterministic** early resize (Catmull–Rom, 128 MP ceiling, CI-checked), and the
same document defers "AI upscaling". A learned resampler breaks bit-reproducibility
and adds a GPU runtime to a path that currently runs everywhere including WASM.

If it is ever wanted, it belongs as an explicit **Enhance copy** action with its
own provenance line, not as a resize mode.

## 6. Colour, export, HDR

- **moxcms** is at 0.9.2 (BSD-3/Apache-2.0), but
  [`colour-management.md`](colour-management.md) records why 0.7 was removed:
  no A2B1→A2B0 fallback and LUT resampling to 33³, up to 11 % off LittleCMS in
  the shadows. Do not re-adopt on version numbers alone; re-test only against a
  profile that currently fails, and keep our own path if it passes.
- **JPEG XL**: `jxl-rs` 0.8 is a pure-Rust decoder (BSD-3, used by Chrome and
  Firefox); `jpegxl-rs` wraps libjxl for **encoding** u8/u16/f16/f32
  (GPL-3.0-or-later, compatible here). This is the cheapest real export upgrade:
  16-bit, wide-gamut and lossless, from the float render we already keep.
- **Ultra HDR gain maps**: `libultrahdr` 2.0.1 (MIT/Apache-2.0) writes gain-map
  JPEG and ISO 21496-1 HEIF/AVIF, macOS supported; we already *read* gain maps
  (`crates/spektrafilm-io/src/gain_map.rs`). Export needs a tonal-intent
  decision (what is "HDR" in a film scan?), so treat it as a later, product-led
  step rather than a code graft.

## 7. Masks and culling — already ahead

`macos/Sources/NegsApp` already runs `VNGenerateForegroundInstanceMaskRequest`
and `VNGeneratePersonSegmentationRequest` (`BackgroundMask.swift`), plus face
capture quality, attention saliency, aesthetics scores and feature prints
(`CullAnalyzer.swift`). Those are the jobs that other editors import SAM 2.1
(GPL-3 ONNX, in darktable-ai) to do. There is no gap worth a model here.

## 8. Open-source lens effects

Whoever wants optics rather than film grain, four projects are usable and one is a
close fit:

| Project | Licence | What it is | Fit |
| --- | --- | --- | --- |
| [shitsukan-diffusion-kit](https://github.com/50asa/shitsukan-diffusion-kit) | MIT | Multi-tap optical diffusion (Black Pro-Mist, Glimmerglass): four blur taps at geometric radii plus a veil pass, tested on macOS Metal | **Best fit.** Our diffusion stage already has `RefBlur`, so this is a parameter set over existing passes, not a renderer |
| [HexagonalBokehBlur](https://github.com/YuAo/HexagonalBokehBlur) | CC BY 4.0 | Metal implementation note for aperture-shaped bokeh (two-pass hexagonal blur with CoC mask) | Good if a defocus/blade-shape control is wanted |
| [FlareSim OFX](https://github.com/ken-eizo/flaresim_ofx) | MIT | Physically based ghosts by tracing real lens prescriptions; OpenFX, Windows/CUDA first | Interesting, but needs bright-source detection and HDR headroom; heavy |
| [LensFlareFramework](https://github.com/bodonyiandi94/LensFlareFramework) | BSD-2 | C++ reference for tile-based ghost rendering from two papers | Reference only |

Not usable here: [realflare](https://github.com/beatreichenbach/realflare) needs OpenGL 4.3
compute, which macOS does not provide.

Recommendation: a **diffusion filter** (Pro-Mist family) as one more scanning-stage
control, borrowing the MIT multi-tap structure with attribution. Skip ray-traced
flare: it is a compositor effect, and the film model's halation already covers the
in-emulsion glow that matters to a negative.

## 9. The export solution that was wired in

JPEG XL was considered and dropped by the owner's decision, so the export work went
into the failure modes instead of a new container:

- **Atomic replace** (`crates/spektrafilm-io/src/save.rs`): every writer goes
  through a dot-prefixed temporary file in the target directory and `rename`s it
  into place, removing the temporary on any error. A failed, cancelled or killed
  export can no longer truncate the file it was replacing — previously
  `File::create(path)` truncated the destination before a single byte was encoded.
- **Deflated TIFF strips** via `flate2` (MIT/Apache, pure Rust): TIFF compression
  tag 8, applied when `SaveOptions::tiff_deflate` is set **or** the uncompressed
  strip set passes 512 MiB. The automatic threshold keeps ordinary exports
  byte-identical while large 16-bit exports stop heading for the classic TIFF 4 GiB
  offset limit and the disk. Existing readers (rawler, `image`, libtiff, Preview)
  decode tag 8; the round-trip test covers EXIF, ICC and sample values.

Evaluated and not adopted:

- **libvips** (LGPL-2.1) is the strongest large-image engine, and the Rust binding
  (`vips`/`vips-sys`, MIT wrappers) is current. Rejected for now because it needs a
  system libvips and its dependency tree shipped beside the app; that breaks the
  reproducible, credential-free build rule. Revisit only if exports have to stream
  frames larger than memory.
- **`tiff` crate** (MIT, image-rs) writes BigTIFF and Deflate, but cannot write the
  Exif sub-IFD this app preserves (`image`'s writer cannot either, which is why the
  rawler writer is used). Swapping it would trade metadata for offsets the app's
  128 MP working limit does not reach.
- **mozjpeg**: a candidate for smaller JPEGs at the same quality, not for robustness.

## 10. A better screenshot workflow

The README capture rule stands: the owner takes the capture, the agent does not
drive the app. What can improve is the tooling around it:

| Tool | Licence | Why |
| --- | --- | --- |
| [Clip](https://github.com/chengffei/clip) | GPL-3.0 | Window-pixel selection, annotations, scroll stitching, OCR; macOS 14+ |
| [Capso](https://github.com/lzhgus/Capso) | MIT | CleanShot-style HUD, window capture, inline annotation; macOS 15+ |
| [QuickShot](https://github.com/cclank/quickshot) | GPL-3.0 | Hover-to-capture a window, then “beautify” with a background and padding; macOS 12+ |
| [Shotate](https://github.com/baney75/shotate) | MIT | Lightweight annotation, macOS 13+ |

Deterministic fallback with no app: `screencapture -o -l <window-id> shot.png`
(window only, no shadow), then `sips --resampleWidth 1200` and `cwebp -q 82` to WebP.
The repo already validates size, anchors and provenance with
`python3 scripts/check_readme_screenshots.py`; the tool only changes how the pixels
are framed, not the manifest rule.

## Ranked next steps

| # | Change | Why now | Cost | Risk |
| --- | --- | --- | --- | --- |
| 1 | Port the 15 remaining Fotufilm profiles | Biggest visible win per day; reuses shipped tooling; no new engine | 3–5 days | Low (data + provenance + grain presets) |
| 2 | RCD Bayer demosaic (port, keep DCB selectable) | Only modern-demosaic gap left; licence-clean; measurable | 4–6 days | Medium (new algorithm, artifact tests) |
| 3 | One highlight-reconstruction policy across Apple/rawler/LibRaw (issue #72) | Removes a preview≠export class of bug | 5–8 days | Medium-high (touch all three paths) |
| 4 | lensfun-rs behind the existing lens toggle | Completes Nikon/Canon, already planned as Phase 3 | 1–2 weeks | Medium (DB size, coordinate mapping) |
| 5 | Optional NAFNet denoise | New capability nobody else here has | 1–2 weeks incl. licensing/packaging | Medium-high (bundle size, CI, model provenance) |
| 6 | JPEG XL export | Cheap, modern, uses the float render | 2–4 days | Low |
| 7 | Embedded Fotufilm engine behind `io.film_engine` | Only if 1 proves insufficient | 4–6 weeks, macOS-only | High (second renderer, parity, packaging) |
| 8 | AI upscale / Ultra HDR export | Product decisions pending | — | High (breaks determinism / needs tonal intent) |

## What this review did not do

No profile was converted, no crate added, no render compared. Effort figures are
judgement, not measurements. The Fotufilm engine was read, not built; the claim
that Halide JITs on Intel macOS comes from Halide's own support matrix, not from
a build on this workstation. The NAFNet/CoreML path is inferred from Almaz's
published architecture and ONNX Runtime's documentation, not tested here.

## Sources

Repository (primary):

- `crates/spektrafilm-io/Cargo.toml`, `src/raw/`, `src/gain_map.rs`,
  `crates/spektrafilm-core/src/{catalog,params,presets,grain}.rs`
- `docs/raw-ingest-review.md`, `docs/colour-management.md`,
  `docs/lens-corrections-plan.md`, `docs/upscale-plan.md`,
  `docs/handoff-fotufilm-bw.md`, `docs/handoff-fotufilm-grain.md`
- `data/FOTUFILM_LICENSE.txt`, `macos/Package.swift`,
  `macos/Sources/NegsApp/{BackgroundMask,CullAnalyzer}.swift`

External:

- Fotufilm: [repo](https://github.com/DhaliwalX/fotufilm-engine),
  [rendering integration](https://github.com/DhaliwalX/fotufilm-engine/blob/main/docs/rendering-integration.md),
  [profiles licence](https://github.com/DhaliwalX/fotufilm-engine/blob/main/licenses/FILM-PROFILES.txt),
  [software licence](https://fotufilm.com/license.html),
  [PIXLS thread](https://discuss.pixls.us/t/fotufilm-an-open-source-film-simulation-engine/60539)
- dnglab/rawler: [v0.8.0 release](https://github.com/dnglab/dnglab/releases/tag/v0.8.0)
- FlashRaw: [repo](https://github.com/ybouane/flashraw), [benchmarks](https://github.com/ybouane/flashraw/blob/main/docs/benchmarks.md)
- lensfun-rs: [repo](https://github.com/vdavid/lensfun-rs), [crates.io](https://crates.io/crates/lensfun); upstream [lensfun](https://github.com/lensfun/lensfun)
- Denoise: [darktable-ai models](https://github.com/darktable-org/darktable-ai), [RawNIND card](https://github.com/darktable-org/darktable-ai/blob/master/models/rawdenoise-nind/README.md), [Almaz](https://github.com/yogthos/almaz), [OIDN](https://www.openimagedenoise.org/), [oidn-rs](https://github.com/Twinklebear/oidn-rs), [ort](https://github.com/pykeio/ort)
- Upscale: [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN), [ncnn-vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan)
- Colour/export: [moxcms](https://github.com/awxkee/moxcms), [jxl-rs](https://github.com/libjxl/jxl-rs), [jpegxl-rs](https://crates.io/crates/jpegxl-rs), [libjxl](https://github.com/libjxl/libjxl), [libultrahdr](https://github.com/google/libultrahdr)
- Prior art: [SpektraLab-Android](https://github.com/SAINTTaiYi/SpektraLab-Android)
