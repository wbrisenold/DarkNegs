# Developing DarkNegs on Linux

Build instructions, the CLI, numerical parity with the Python reference, performance notes and the source layout. For what Negs is and how to install it, see the [README](../README.md).

## Engine overview

The same spectral integration the original Python project does (RGB → film dye density → enlarger illuminant → print paper → scanner RGB), reimplemented in Rust with a GPU preview and a CPU export targeting numerical parity with a pinned Python reference at f64 precision.

- **Spectral pipeline.** Hanatos2025 RGB→raw spectral upsampling, full 81-wavelength film/print/scanner spectral integration, density-curve interpolation, halation, DIR couplers, grain (bit-exact numpy `MT19937` port), glare, output CCTF encoding.
- **Live interactive preview** on the GPU through wgpu — slider drags update on a reduced-area working image.
- **Reference-quality export** on the CPU at f64 — deterministic print-chain comparisons against Python main pass within `1e-6`; see [scope and measured results](upstream-sync.md).
- **Decoupled preview + export.** The GUI uses the f32 GPU path for iteration and offers Fast or Reference export. Exports run in a worker with cancellation.
- **Profiles bundled.** 30+ film and paper profiles in `data/profiles/` — Kodak Gold/Portra/Ektar, Fuji Velvia/Provia, Kodak Endura papers, Fuji Crystal Archive papers.
- **B&W stocks.** Updated upstream Double-X 5222, Tri-X Reversal 7266, and Kodak 2302 print-film calibrations, including development-time families. See [usage, provenance, and parity scope](handoff-bw-stocks.md).

## Build

Build the Linux GPUI app locally with `./bin/tpl build`. This builds the
`dev-fast` production-verification binaries. Run the structural
repository checks with `./bin/tpl check`; the Linux CI workflow runs the build
and regression gates.

```sh
./bin/tpl build
./bin/tpl run
```

`./bin/tpl build` is the supported local build command. The `dev-fast` binary is
the production-verification binary. Platform-specific
packaging from older ports is no longer part of this repository.

## UI checks (local only)

GitHub CI builds, tests and packages the app. It does not run UI checks. Test
app changes locally in an isolated headless Sway session with
[`tidynest/headless-wayland-harness`](https://github.com/tidynest/headless-wayland-harness)
and its persistent virtual pointer and keyboard input. Never use the host
desktop for UI tests.

Build the harness once:

```sh
git clone --depth 1 https://github.com/tidynest/headless-wayland-harness.git /tmp/headless-wayland-harness
(
  cd /tmp/headless-wayland-harness
  mkdir -p build
  wayland-scanner client-header protocol/wlr-virtual-pointer-unstable-v1.xml build/vp-client.h
  wayland-scanner private-code protocol/wlr-virtual-pointer-unstable-v1.xml build/vp-code.c
  gcc src/vp.c build/vp-code.c -Ibuild -o build/vp $(pkg-config --cflags --libs wayland-client)
)
```

Use a temporary runtime directory for each session, run these commands from
the checkout root, and set `WLR_RENDERER=gles2` so the GPUI window renders on
headless Sway:

Use `./bin/negs` without a photo argument for normal launch. It restores
`$NEGS_PROFILE_DIR/session.json` when session source still exists; if no valid
session exists, launcher opens first RAW under `$HOME/Pictures/PIC Imports`.
Passing photo path keeps explicit-open behavior and bypasses session restore.

```sh
session=/tmp/negs-ui-session
mkdir -p "$session"/{run,home,profile,config,cache,data,state,out}
export XDG_RUNTIME_DIR="$session/run"
export HOME="$session/home"
export NEGS_PROFILE_DIR="$session/profile"
export XDG_CONFIG_HOME="$session/config"
export XDG_CACHE_HOME="$session/cache"
export XDG_DATA_HOME="$session/data"
export XDG_STATE_HOME="$session/state"
app="$PWD/app/target/dev-fast/Negs"
WLR_RENDERER=gles2 /tmp/headless-wayland-harness/hgui start -r 1600x1000 -- "$app" /path/to/photo.jpg
```

Keep the same `XDG_RUNTIME_DIR` for every `hgui` command. Use `hgui shot`,
`hgui click`, `hgui drag`, `hgui key`, `hgui type` and `hgui move` for screenshots
and input. For keyboard shortcuts with modifiers, use `wtype` in the sandbox
display:

```sh
WAYLAND_DISPLAY=$(cut -d'|' -f1 "$session/run/hgui/env")
WAYLAND_DISPLAY="$WAYLAND_DISPLAY" wtype -M ctrl -M shift -k e -m shift -m ctrl
/tmp/headless-wayland-harness/hgui shot "$session/out/export.png"
/tmp/headless-wayland-harness/hgui stop
```

Record the harness revision, commands, screenshots and results in the ticket or
audit. Delete the temporary session directory when done.

WGSL is the default GPU backend and can be selected explicitly with `SPEKTRAFILM_BACKEND=wgpu`. An experimental native CUDA backend can be built with `--features spektrafilm-gpu/cuda-backend` and selected with `SPEKTRAFILM_BACKEND=cuda`. It uses CUDA 12 driver/NVRTC bindings through dynamic loading, so the NVIDIA driver and NVRTC runtime DLLs must be available. Set `SPEKTRAFILM_CUDA_DEVICE=1` (or another zero-based index) to pick a non-default CUDA device. Both GPU paths have a resident preview implementation: front pass, highlight boost, camera diffusion, camera lens blur, halation, DIR couplers, grain, density curves, enlarger diffusion, print/scan spectral reductions, glare, output gamut compression, scanner lens blur, unsharp, and one readback.

## Build storage

Each worktree has its own Rust build outputs. Development and test
builds use limited debug information (`debug = 1`) to keep source locations and
backtraces without full variable/type information for every dependency. Use
`CARGO_PROFILE_DEV_DEBUG=2 CARGO_PROFILE_TEST_DEBUG=2` for a debugging session
that needs to inspect local variables.

With builds stopped, preview or remove disposable outputs in the current checkout:

```bash
python3 scripts/cleanup_storage.py                 # dry run
python3 scripts/cleanup_storage.py --apply         # every incremental cache, old study TIFFs, packaging scratch
python3 scripts/cleanup_storage.py --debug --apply # also remove the complete development build
```

The cleanup keeps RAW inputs, source snapshots, scripts, logs, measurement JSON,
release packages, and all other worktrees. It does not delete the whole `target/`
directory: that also contains experiment inputs and handoff material.

A full golden matrix retains roughly 6 GiB of dumps. Use
[`run --hashes-only`](../scripts/golden/README.md) for repeat runs checked with
`compare --exact`; retain dumps for numeric tolerance and GPU quality checks.
Reuse output labels instead of keeping a new directory for every run. Once a
worktree is finished, review its status and merge ancestry, then retire it with
`git worktree remove <path>` rather than leaving its build products indefinitely.

## Usage

### GUI

The Linux desktop UI is the GPUI application in `app/`. It hosts the photo
canvas, editing inspector, Library, crop tools and export controls. Use the
keyboard shortcuts shown in the app's menus; `Ctrl+O` opens a photograph and
`Ctrl+Q` quits. The app stores edits in sidecars and leaves source photographs
unchanged.

### CLI

```bash
# f32 GPU (fast)
./target/release/spektrafilm process input.ORF -o out.png \
    --film kodak_gold_200 --paper kodak_portra_endura --data-dir data

# f32 native CUDA, when built with spektrafilm-gpu/cuda-backend
SPEKTRAFILM_BACKEND=cuda \
    ./target/release/spektrafilm process input.ORF -o out.png \
    --film kodak_gold_200 --paper kodak_portra_endura --data-dir data

# f64 CPU (reference)
SPEKTRAFILM_BACKEND=cpu \
    ./target/release/spektrafilm-f64 process input.ORF -o out.png \
    --film kodak_gold_200 --paper kodak_portra_endura --data-dir data

# Override any params via JSON (matches RuntimeParams struct)
... --params my_params.json

# Image Size: develop the film so the cropped photograph is 9000 px on its
# longest side. The source is resized before the film (grain and halation form
# at that size), the crop still applies after it, and --long-edge/--short-edge
# still only reduce the finished, bordered file. See docs/image-size.md.
echo '{"io": {"photo_long_side_px": 9000}}' > size.json
./target/release/spektrafilm process input.NEF -o out.tiff \
    --film kodak_portra_400 --params size.json --crop 0.25,0.25,0.5,0.5 --data-dir data

# RAW input WB (also available via io.raw_white_balance in --params)
./target/release/spektrafilm process input.ORF -o out.png \
    --film kodak_gold_200 --raw-wb custom --raw-temperature 3200 --raw-tint 0.85

# Input colour: JPEG/PNG/TIFF are read with their ICC profile or tags by
# default. Assume a space (optionally linear), or pass values through to
# io.input_color_space / io.input_cctf_decoding as Negs 0.8 did. Params files
# that set those fields and no io.input_interpretation keep that meaning.
./target/release/spektrafilm process untagged.tif -o out.png --input-colour "Display P3"
./target/release/spektrafilm process scan.tif -o out.png --input-colour manual --params old.json

# List available film + paper profiles
./target/release/spektrafilm list-profiles --data-dir data
```

## Parity

The gamut defaults are experimental `28bf883`'s: the smooth input boundary,
the D65 compression center and the OkLCh output compressor
([gamut handoff](handoff-experimental-gamut.md)). All 24 tested B&W cases
pass against pinned Python `28bf883`, including saturated inputs, with
maximum final RGB error `5.313e-10`; colour-profile normalization remains a
separate port.

Colour management (input profiles, the spectral boundary guard, output
adaptation, the preview space) is described in [colour management](colour-management.md).
Two of its defaults deliberately differ from upstream for colours upstream
handles badly: `settings.spectral_boundary: "guard"` (input with a negative
X, Y or Z) and `settings.output_adaptation: "via_d65"` (non-D65 output
whites). Neither changes input with non-negative XYZ or D65 outputs, so the
standard parity cases pass at the defaults. The parity runner gives Rust upstream's arithmetic for
both; `--negs-colour-defaults` measures Negs' own.

The [repeatable parity runner](../scripts/parity/README.md) checks intermediate f64 arrays and final RGB against an explicitly selected Python checkout. The [October 2026 audit](upstream-sync.md) passes all 12 tested cases against upstream main `3bb2c2d`, with maximum final linear RGB error `3.631e-9`. The sibling Python checkout is on experimental `28bf883`, which changes the model and fails all six tested Portra/Endura cases. Version `0.3.4` alone does not identify a stable reference.

Historical measurements from the initial port against Python v0.3.2 (bare chain, no stochastic FX) follow. They are numerical comparisons, not byte identity, and were not reproduced on the original image in the current audit:

| Stage | Max diff | Mean diff | Identical pixels |
|---|---|---|---|
| `log_raw` (post-Hanatos + log10) | **8.9 × 10⁻¹⁵** | 3.4 × 10⁻¹⁶ | — |
| Film density CMY | **1.1 × 10⁻¹⁵** | 1.7 × 10⁻¹⁶ | — |
| Print density CMY | **3.1 × 10⁻¹⁵** | 3.0 × 10⁻¹⁶ | — |
| Final PNG (8-bit) | **1 / 255** | 0.00004 / 255 | **99.9962 %** |

With grain on, the binomial sampler's rejection step is sensitive to upstream ULP shifts and the rendered grain texture diverges per pixel — this is by design (matches numpy's behaviour) and produces the same average tone with a different grain pattern.

The LUT path (`use_enlarger_lut` + `use_scanner_lut`, the typical export config) uses a bit-exact port of Python's PCHIP 3D interpolation (`crates/spektrafilm-math/src/pchip3d.rs` ↔ `spektrafilm/utils/fast_interp_lut.py`). Parity numbers above hold for both the LUT and non-LUT paths.

## Performance

The [Leica Q3 memory investigation](memory-study-q3.md) measures the current
memory reductions and optional serial grain. The [memory optimization handoff](handoff-memory.md)
records the agreed next steps: GPU scratch reuse, then CPU buffer ownership/reuse,
while retaining full-resolution previews.

[Benchmarks](benchmarks.md) compare export time and peak memory against
spektrafilm-rs and Python spektrafilm at 24 and 60 MP, for the CPU reference
(with and without *Use less memory*) and the GPU; `scripts/benchmark/` reproduces them.

What makes the CPU path fast:

- **PCHIP LUTs** for the spectral integrations (enlarger + scanner) — same approximation Python uses, same accuracy budget. Optional: the app's Reference export leaves them off.
- **Vectorized power operations** for `10^x` on the spectral chain, with the
  numerical behavior checked against the reference path.
- **BLAS matrix products** for spectral reductions. Each contraction stays in
  one call to the configured provider.
- **Parallelised hot per-pixel loops** in the printing and scanning post-stages.

GPU preview path uses wgpu compute shaders (`crates/spektrafilm-shaders/wgsl/`). WGSL shaders use f32; the Reference export runs the f64 CPU path. Performance depends on the Linux graphics stack and hardware.

## Layout

For an interactive, source-linked walkthrough of RAW decoding, stock simulation, printing, scanning, and export, open [the Anatomy explainer](anatomy/index.html) in a browser. Its charts use samples from the bundled profile JSON; regenerate it with `node docs/anatomy/build.mjs` after profile changes.

```
crates/
  spektrafilm-math/    f64 reference math (spectral, interp, PCHIP, RNG, vForce bindings)
  spektrafilm-model/   stochastic + physical models (grain, halation, DIR couplers, glare)
  spektrafilm-core/    pipeline orchestration, profiles, stage definitions
  spektrafilm-gpu/     ComputeBackend trait + CPU (rayon + BLAS) and wgpu backends
  spektrafilm-shaders/ WGSL and optional CUDA compute shaders
  spektrafilm-io/      image + camera RAW loading (FlashRaw; rawler metadata) and PNG/JPEG/TIFF saving
                       with the source's camera EXIF, shared by the CLI and GUI
  spektrafilm-cli/     `spektrafilm` (process, list-profiles, gen-lut) + `decode_raw_gui`
  spektrafilm-native/  persistent image-engine helper used by the GPUI app
app/                  Linux GPUI desktop interface
data/
  profiles/            film + paper JSON profiles (spectral sensitivities, density curves, etc.)
  luts/                Hanatos2025 spectral basis + standard observer CMFs (.npy)
  filters/             neutral-print enlarger filter database
scripts/parity/        Python ↔ Rust comparison harness (spektra_compare.py, etc.)
docs/upstream-sync.md  verified Python references, parity results, porting backlog
```

