# App audit — 2026-12-09

## Pass 1b — core conversion and pipeline: film → print → scan → post → output

Pass 1 (2026-12-04) read `convert.rs` and the convert entry points and filed **#100**
(the lenient calibration parse, fixed in `16bbc87c`). This pass covers the rest of
the shared pipeline: the stage flow in `pipeline.rs`, `stages/filming.rs`,
`stages/printing.rs`, `stages/scanning.rs`, `post.rs`, `gamut_compression.rs`,
`referent.rs`, `agx_blender.rs`, `preview.rs`, `lut_export.rs`, `params.rs` and
`image_size.rs`.

Read with source and Git history; **no Cargo command ran** (the warm-build gate
blocks local Cargo in this checkout) and no app was opened or driven. Every
finding below is source-derived. The acceptance checks are commands or a human
look for the owner or CI, not results this pass obtained.

Line numbers are from this working tree on 2026-12-09. Other agents have
in-flight edits in the same checkout (`pipeline.rs`, `glare.rs`, the app masks
and reset work); if a line moves, the named function or quoted string is the
stable reference.

Findings filed as #105 (Referent LUT missing), #106 (Referent LUT beside the
Linux app), #107 (invalid Prep panics) and #108 (unreadable mask dropped):

### F1 — AgX · Referent Hue renders Blender AgX Base without saying the Referent LUT is missing

**Evidence**

- `crates/spektrafilm-core/src/pipeline.rs:1131-1141` and `:1415-1425`: when
  `referent::apply` fails, the pipeline logs `Referent LUT unavailable; using
  Blender AgX Base`, applies Blender AgX with `AgxLook::None`, encodes, and
  returns the frame as a success. The chosen look is lost.
- `crates/spektrafilm-core/src/referent.rs:58-66`: the only failure path is
  "Referent LUT not found; set NEGS_REFERENT_LUT or install it in …"; nothing
  reaches the caller but the log line.
- The Linux UI offers the look unconditionally: `app/src/library_menu.rs:382-390`
  builds `Original Tone`, `AgX · Blender Base`, `AgX · Referent Hue` and passes
  `enabled = true` for every entry; `crates/negs-app/src/state.rs:951` lists
  `referent_agx` in `RENDER_LOOKS`; `app/src/develop_rail.rs:259` labels it.
- The LUT is not vendored: `find . -iname '*referent*' -not -path './target/*' -not -path './.git/*'`
  finds only `crates/spektrafilm-core/src/referent.rs` and
  `docs/referent-colours-with-agx-tone.md`. `referent.rs:12-14` says the LUT is
  free but not redistributable and is loaded from Resolve or the env var.
- `referent.rs:45-46` only knows Resolve's macOS folder. A Linux user has no
  Resolve folder, no bundled LUT and no in-app reason; the render silently shows
  a different look.

**Why it matters**

A photographer picks "AgX · Referent Hue" for Cullen Kelly's hue response and
gets plain Blender AgX Base, with no message. On Linux this is the default
result, because no LUT exists on the machine. The preview and the export both
change look without the control saying so. The same defect feeds the export
path, where a wrong-looking file is harder to notice than on screen.

**Smallest change**

Expose `referent::resolve_lut_path().is_some()` (or an equivalent availability
helper) to the shared model; disable the menu entry with a stated reason when it
is absent, or refuse the render with that reason instead of substituting Blender
AgX Base. Do not silently fall back. Keep the existing fallback for the macOS
case only if the UI names it.

**Acceptance check**

Human, on Linux with `NEGS_REFERENT_LUT` unset and no Resolve LUT: open the
Develop OUTPUT menu and choose the look. "AgX · Referent Hue" must be disabled
with "Referent LUT not installed; set NEGS_REFERENT_LUT", or the render must
stop and show that reason. It must not render Blender AgX Base as a success.
Core check for CI: a test that the render carries the missing-LUT reason (not
only a `tracing` line), e.g. `cargo test -p spektrafilm-core referent`.

**Behaviour change:** changes behaviour (a silent substitution becomes a stated
refusal). **Priority:** user-visible correctness. **Suggested label:**
`ready-for-human` (the menu state needs eyes; the core reason is testable).

### F2 — The Referent LUT search misses a LUT beside the Linux app

**Evidence**

- `crates/spektrafilm-core/src/referent.rs:100-102`: the bundled candidate is
  `current_exe().parent().parent()/Resources/LUTs/Referent_LogC3_to_Rec709.cube`.
  On macOS `Negs.app/Contents/MacOS/Negs` makes that `Contents/Resources/LUTs`,
  which is correct.
- On Linux the CI bundle puts the binary at `target/gpui-linux/Negs`
  (`.github/workflows/gpui-linux.yml:104-110`), so the lookup becomes
  `target/Resources/LUTs`. The Arch package installs `/usr/bin/negs`
  (`packaging/arch/PKGBUILD:50`), so an installed app looks in
  `/usr/Resources/LUTs`. Neither is beside the binary.
- `docs/referent-colours-with-agx-tone.md:79` promises "Nothing else is picked up
  unless `NEGS_REFERENT_LUT` names a file"; the bundled path is effectively dead
  on Linux, so only the environment variable works.

**Why it matters**

A Linux user who puts the LUT in the place the bundle convention suggests
(`Resources/LUTs` beside the executable) still gets Blender AgX Base. The
documented bundled path only works on macOS.

**Smallest change**

Check `exe.parent()/Resources/LUTs` as well as the macOS
`exe.parent().parent()/Resources/LUTs`; keep `NEGS_REFERENT_LUT` first. Move the
lookup behind a helper that takes the executable path so it can be tested
without `current_exe`.

**Acceptance check**

New core test: given a temporary `…/gpui-linux/Negs` path and
`…/gpui-linux/Resources/LUTs/Referent_LogC3_to_Rec709.cube`, the resolver
returns the file; with only `…/Resources/LUTs` present it returns that instead.
`cargo test -p spektrafilm-core referent`. A human run with the LUT beside the
bundle is the second half.

**Behaviour change:** mechanical for macOS; fixes the Linux lookup.
**Priority:** correctness. **Suggested label:** `ready-for-agent`.

### F3 — An invalid Prep value panics the render instead of naming the field

**Evidence**

- `crates/spektrafilm-core/src/stages/filming.rs:485-489`: the normal render path
  calls `prepare_input(image, params, autoexposure_ev).expect("Invalid Prep
  settings or pixels")`.
- `crates/spektrafilm-core/src/prep.rs:109-166`: `PrepParams::validate` returns
  specific errors for a non-finite or out-of-range value (for example
  `highlights` must be -180…100, `exposure_ev` -6…6).
- `crates/spektrafilm-core/src/params.rs:1155`: `prep` is a plain deserialized
  field; a params file or sidecar can carry any `f32`.
- `Pipeline::new_with_spectral` (`pipeline.rs:542`) never calls
  `params.prep.validate()`, and `Pipeline::process`/`process_with_backend`
  document only an invalid-size panic (`pipeline.rs:849-866`).
- The tiled exporter does validate: `tiled_export.rs:1006`
  `params.prep.validate().map_err(anyhow::Error::msg)?`. So the export path
  returns a clean error for the same params that crash the preview/render path.

**Why it matters**

A saved preset, imported params file or sidecar with one out-of-range Prep value
(for example `highlights: 500`) aborts the render with an opaque panic instead of
saying "Invalid Prep highlights; expected a finite value from -180 to 100". The
tiled export refuses the same edit cleanly, so the two paths disagree on bad
input.

**Smallest change**

Validate `params.prep` once where the pipeline is built
(`Pipeline::new`/`new_with_spectral`, which already returns `Result` on the
spectral path) and keep the existing check in the tiled exporter; or make
`expose_tiled` return the `prepare_input` error and propagate it from
`try_process_with_backend`. Do not keep an `expect` on data that comes from a
file.

**Acceptance check**

New core test: `RuntimeParams` with `prep.highlights = 500.0` (and a valid film
and paper), then `pipeline.try_process_with_backend(image, &CpuBackend)` returns
`Err` carrying the Prep field name. Today the same call panics. Command:
`cargo test -p spektrafilm-core prep`.

**Behaviour change:** changes behaviour (panic becomes an error).
**Priority:** correctness. **Suggested label:** `ready-for-agent`.

### F4 — A mask layer with an unreadable PNG disappears from the render silently

**Evidence**

- `crates/spektrafilm-core/src/post.rs:704-718`: `decode_mask` is
  `.ok()`/`load_from_memory` and returns `None` on any base64 or PNG error.
- `crates/spektrafilm-core/src/post.rs:748-759`: `background_masks` is built with
  `filter_map`, so a layer whose mask cannot be decoded is dropped; its
  exposure/temperature/tint/saturation and its repair patch are dropped with it.
  `decode_patch` (`post.rs:720-726`) also returns `None` via `?` on a bad patch,
  so a readable mask can still lose its repair.
- The model layer is equally tolerant: `crates/negs-app/src/masks.rs:272`
  `MaskLayer::decode -> Option<GrayImage>`.
- `pipeline.rs:884-897` skips `PostProcess` only when `PostParams::is_identity`;
  a layer with a non-zero adjustment makes the params non-identity, so the
  pipeline believes the mask ran.

**Why it matters**

A sidecar with a truncated mask PNG (or a repair patch) renders and exports
without that local correction, while the Masks tab still lists the layer. There
is no reason on screen and no error in the render result. Preview and export
both show the frame without that local correction; the stored edit still claims
the mask exists. This is silent data loss, not a refusal.

**Smallest change**

Collect the layer ids (or a count) that fail to decode in `PostProcess` and
return them to the caller, which reports "Mask layer N could not be read" (or
refuses the render). Keep the empty-mask case quiet: an empty
`mask_png_base64` is a new, unpainted layer, not an error.

**Acceptance check**

New core test: `PostParams` with one `BackgroundMaskLayer` whose
`mask_png_base64` is `"not a png"` and whose `exposure_ev` is 0.5 reports the
layer as unreadable instead of returning an identity post. `cargo test -p
spektrafilm-core post`. The human half: open a sidecar with a corrupted mask and
see the stated reason in the app, not a plain frame.

**Behaviour change:** changes behaviour (silent drop becomes a report/refusal).
**Priority:** correctness (rare but silent). **Suggested label:**
`ready-for-agent`.

## Checked, no finding

- **Stage order and output encoding.** `process_scan` runs filming → printing →
  scanning, applies a custom `RenderLook` after the scan with the encoding held
  off, then encodes; `apply_post` runs after the scan and clips to the display
  range first. The resident GPU path uses `finish_resident`/`apply_post_scan` for
  the same order and only skips the CPU encode when the shader already did it
  (`pipeline.rs:884-897`, `:1119-1140`, `:2216-2250`).
- **`clip_to_display`.** NaN clips to the low end for pure-gamma outputs, and the
  encoded-range clip matches clipping before encoding for integer writers; the
  unit test at `pipeline.rs:2255` covers the identity.
- **`PostParams::is_identity`.** It includes the legacy mask, every
  `background_masks` adjustment and every repair patch, so a mask-only edit
  cannot be skipped as "identity".
- **`lut_export::per_pixel_params`.** Auto exposure is off, per-image filter
  shifts/preflash/scanner corrections are neutral, and grain/halation/glare/
  diffusion/Prep/Post are disabled; the cube header states the exclusions. This
  matches the "LUT is image-agnostic" claim.
- **Preview sizing.** `preview_cap` never enlarges and caps a limited preview
  at 12 MP; `interactive_dimensions` fits inside the source; `preview_dimensions`
  applies the caller's factor and then the cap, keeping the aspect ratio and at
  least one pixel per axis. `downsample_area` asserts its bounds and its callers
  keep them.
- **Image Size.** `spektrafilm-io::image_size::resolve` rejects a non-finite or
  non-positive factor, a target outside 16…65,535, a target combined with a
  factor other than 1, an invalid crop, an enlargement over 128 MP and an
  unaddressable buffer before allocating. `prepare` clears the request only
  after a successful resolve.
- **Output gamut compression.** Unknown algorithms and `jzazbz` disable
  compression with an error line rather than pretending to run; the doc comment
  says so. This is a documented graceful disable, not a silent result change.
- **`FilmConverter` seed.** `ginv` falling back to the identity is only the
  Newton seed; `invert` still evaluates the forward model and clamps the result.
  The strict calibration parse from #100 is in place
  (`convert.rs:62-77`).
- **Convert route.** `process_convert` deliberately skips Prep, camera exposure
  compensation and the film's grain/halation/couplers because the input already
  has them (`pipeline.rs:1241-1250`); this is stated in the doc comment, not a
  missing stage.

## Not verified

- No Cargo test ran in this pass: the checkout's warm-build gate blocks
  `cargo test`, and CI is the only test host. The source reads above are the
  evidence; the acceptance checks are for the next agent or CI.
- No app was opened, driven or screenshotted. The Referent menu state and the
  mask/Prep messages are for the owner's eyes.
- The tiled-export byte mismatch is **#101** and stays out of this pass; the
  film-edge/tiling area was handled in the 2026-12-04 report.

## Area status (order from #94)

1. Core conversion and pipeline — Pass 1 plus this pass; four proposed findings above.
2. Film edge, tiling and tiled export — Pass 2 in the 2026-12-04 report; #101 open.
3. IO, metadata and CLI — Pass 3 in the 2026-12-04 report; clean.
4. Web workspace and native helper — not audited.
5. SwiftUI library and editor — Pass 4 in the 2026-12-04 report; its findings are drained, and the visual result still needs the owner's look.
6. Docs, guidance, tests and fixtures — not audited.
