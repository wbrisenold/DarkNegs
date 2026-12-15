# Competitive audit: DarkNegs against RapidOne, RapidRAW and the mainstream editors

Date: 2026-12-12, updated 2026-12-13. Product: Linux GPUI app in `app/`, binary
`app/target/release/Negs`.

## Method and limits

- The DarkNegs column is source-derived from this checkout: `README.md`,
  `STATUS.md`, the crates and the GPUI app. No build ran for the audit and the
  app was not driven or screenshotted.
- The RapidRAW column comes from its published documentation and release notes
  in December 2026, chiefly the
  [feature page](https://www.getrapidraw.com/), the
  [editor view](https://www.getrapidraw.com/docs/interface/editor-view), the
  [AI and masks page](https://www.getrapidraw.com/docs/technical/ai-and-masks),
  the [file formats page](https://www.getrapidraw.com/docs/file-formats), the
  [pipeline page](https://getrapidraw.com/docs/technical/pipeline), the
  [panel overview](https://www.getrapidraw.com/docs/interface/panels-overview),
  the [Details page](https://www.getrapidraw.com/docs/adjustments/detail),
  the [1.7.2 changelog](https://www.getrapidraw.com/changelog/v1.7.2) and the
  [1.7.3 changelog](https://www.getrapidraw.com/changelog/v1.7.3).
- The Lightroom Classic and darktable columns use their documented behaviour,
  not a benchmark run here.
- RapidOne 1.3.2 (2026-12-05) is the closest peer: its local checkout
  (`.work/RapidOne`), README and release notes. It shares the Linux-first,
  local-only, cull/edit/retouch shape. It is not run here either.
- Every "behind" verdict is a missing surface or a stated limit in this
  checkout. It is not a measured quality difference.
- Findings describe the tree before the specs. F1 and F2 are implemented in
  the working tree, and so are the white-balance picker (F3), object erase
  (F13) and the new Sky mask. People is not a second control: the installed
  segmentation model makes the same mask as Subject. The retouch studio spec
  covers them: [retouch studio](../specs/retouch-studio.md). The other
  findings stand.

## What the app is for

DarkNegs is a film-first editor. It develops a camera RAW through FlashRaw, then
renders it through a spectral film, print and scan model, and finishes it as a
print or a social frame. Its closest competitor is not Lightroom's tone panel.
It is RapidOne, the Linux-first local editor that puts cull, edit and retouch
in one app, and RapidRAW, the fast local RAW editor. The film, print, scan and
social-frame surfaces have no direct competitor in that group.

## Scorecard against RapidRAW

| Area | DarkNegs | RapidRAW | Verdict |
| --- | --- | --- | --- |
| Film, print and scan model | Spectral film → print → scan, stocks, papers, scan controls, print-on-sheet | Film emulations and LUTs, no print/scan stage | **Ahead** on film craft; parity on LUTs |
| Social and carousel export | Nine named sizes plus Custom, social frame, carousel slides, captions; carousel export lacks progress, cancel and preflight | Watermark and export presets; no carousel | **Ahead** on the social frame; behind on export controls |
| Library catalog | Albums, folders, sets, search, review, statistics, gear/date facets, sidecar marks | Folders, albums, tags, colour labels, Immich, smart filters | Behind on tags and combined filters |
| Culling | OpenPhotoCull parity, grouping, verdicts, chips, Pick Best | Auto Cull, similar groups, closed-eye detection | Parity, behind on face AI |
| Develop: tone and colour | Film pipeline, print, AgX output looks, colour wheels, HSL, curves, presets | 32-bit GPU pipeline, Basic/Curves/Color/Details/Effects, lens blur, fog, relight | Behind on interactive speed and spatial effects |
| White balance | Kelvin/tint pad, As shot, Daylight, Tungsten, Custom, camera presets, RAW neutral picker | Eyedropper plus temperature/tint | **Even**: the picker is implemented in the working tree |
| Masks | Subject, background, paint, depth near/middle/far, per-mask corrections | AI subject, sky, foreground, depth, text, face parts, parametric, Match Brush, rectangle, pen | **Behind** |
| Detail and noise | Film grain and a scan unsharp mask; no RAW denoise, capture sharpening or shake reduction | AI Denoise, luma/chroma NR, capture sharpening, Shake Reduction, RapidRes 2× | **Behind** — biggest gap |
| Retouch | Optional RapidRetouch Python sidecar; clone/heal; preview-only stray hair | Native clone, heal, retouch, liquify, generative remove on GPU | **Behind** on speed and integration |
| Geometry and lens | Crop, straighten, rotation, decode-driven lens correction | Lensfun correction, perspective, warp, lens blur | Behind on manual correction |
| Export breadth | JPEG, PNG, TIFF; size, depth, colour space, quality; batch journal | JPEG, PNG, TIFF, WebP, JPEG XL, AVIF, CUBE LUT, HDR gain map, watermark, presets | Behind on formats and presets |
| Edit history | Undo and redo with names; History list with jump to any step | Named History list, jump to any of the last 50 steps, 20 photos of history | **Parity** on the list; RapidRAW caps it at 50 |
| Merges and video | None | HDR, panorama, long exposure, burst denoise, video timeline | Behind, out of niche |
| Performance | WGSL GPU preview, f32 iteration, capped at 38% of source; f64 CPU reference export | 32-bit GPU pipeline; dynamic preview resolution | Behind on interactive resolution and spatial effects; unmeasured here |
| Data ownership | Local only, `.negs` sidecars beside photos, no account | Local, optional Immich; AI models download | **Mixed**: no catalog; XMP is more portable |

## The bigger gap: RapidOne

The first pass compared RapidRAW and the mainstream editors. It missed the
closest peer in this checkout: **RapidOne 1.3.2** (`.work/RapidOne`, AGPL,
`crispin81/RapidOne`). RapidOne started on Linux and now runs on Linux, Windows
and macOS, with cull, edit and retouch in one local app.

| Capability | DarkNegs | RapidOne 1.3.2 |
| --- | --- | --- |
| Platform | Linux only | Linux, Windows, macOS |
| Noise reduction | None in the RAW pipeline | AI Denoise, Denoise all above an ISO |
| Object removal | None; no LaMa repair | Erase with LaMa, find by name, GPU fill |
| Masks | Subject, background, depth, paint; no refine | Subject, brush, linear, radial; combine, invert; people mask |
| Creative depth effects | None | Bokeh, Fog, Relight |
| Portrait retouch | Optional Python sidecar | Built in (RapidRetouch) |
| Learned style | Presets | Learns white balance, exposure and look from edited photos |
| Edit interchange | `.negs` sidecars; export rating only | Reads Lightroom and Aftershoot XMP |
| Lens and geometry | Decode-driven correction | Lensfun, auto level, keystone |
| Remote editing | None | Browser streaming to a tablet |
| Export | JPEG, PNG, TIFF; sizes, depth, colour | JPEG, 16-bit TIFF; presets |
| Film, print and scan | Spectral film, print, scan | No spectral film/print/scan; looks and grain |
| Social frames and carousel | Yes | None |

DarkNegs still leads on film craft and social frames. It is behind on the rest
of a working photographer's day:

1. **Detail and noise (F5) — the biggest gap.** No RAW noise reduction, capture
   sharpening or shake reduction. The only sharpening is a scan unsharp mask
   after the print stage. RapidRAW 1.7.3 and RapidOne 1.3.2 both ship AI
   denoise; Lightroom and darktable ship noise reduction and sharpening.
2. **Masks and erase (F4, F13).** No refine brush or sky mask; no object
   erase; a People button would duplicate Subject. RapidOne has all four.
   **Sky, erase and the one-Subject-control decision are implemented in the
   working tree.**
3. **White-balance picker (F3).** All four peers have an eyedropper; DarkNegs
   had none. **Implemented in the working tree.**
4. **Integrated retouch (F6).** RapidOne builds the same RapidRetouch engine in
   as a tab. DarkNegs runs it as an optional Python sidecar and estimates 45 s
   per retouched export.
5. **Platform reach.** RapidOne, Lightroom and darktable run on Windows and
   macOS; DarkNegs is Linux only. This is a scope choice, not a missing panel.

The RapidRAW column already has ten of fifteen areas behind. RapidOne does not
narrow that count; it widens it with the AI edit stack and a second platform.

## Findings

Severity: P1 blocks a daily workflow or a competitor's headline feature; P2
costs time or output quality; P3 is polish.

| ID | Severity | Finding | Evidence |
| --- | --- | --- | --- |
| F1 | P1 | No visible edit history. Undo and redo work and carry action names, but there is no list of steps, no current marker and no jump to an earlier state. RapidRAW, Lightroom Classic and darktable all expose one. **Fixed in this cycle** (`Model::history`, `app/src/history.rs`). | `Model::undo_title`, `Model::redo_title`; no history view in `app/src` then |
| F2 | P1 | Camera, lens and capture-date narrowing exists in the Library model and on the Statistics page, but not as sidebar facets in Photos. A photographer must leave the grid for Statistics to narrow by gear or day. Lightroom and darktable keep these facets beside the grid. **Fixed in this cycle** (`Browse::facets`, the GEAR and DATE sections). | `README.md` known gaps then; `Browse::apply_scope`, `stats_gear_rows` in `app/src/library_shell.rs` |
| F3 | P1 | No white-balance neutral picker. The RAW white-balance pad sets Kelvin and tint, but the photographer cannot click a neutral patch to solve them. RapidOne 1.2.0 added an eyedropper with an RGB readout. **Implemented in the working tree.** | [Retouch studio](../specs/retouch-studio.md); `STATUS.md` |
| F4 | P1 | Mask surface is partial: no refine brush, no depth range, no depth preview, no text or face masks. Models are installed by hand. RapidOne adds people masks; here Subject finds the main person or object, and a second People button would make the same mask. **Sky is implemented in the working tree; the rest stands.** | `STATUS.md`; `docs/specs/linux-feature-parity.md` slices 5–6 |
| F5 | P1 | The biggest capability gap: no RAW noise reduction, capture sharpening or shake reduction. The only sharpening is a scan unsharp mask after the print stage. RapidRAW 1.7.3 and RapidOne 1.3.2 both ship AI denoise; Lightroom and darktable ship noise reduction and sharpening. | `state.rs` "Sharpening" under `Section::Scan`; no denoise row in the inspector |
| F6 | P2 | Retouch depends on an optional Python sidecar and is estimated at 45 s per retouched export. Interactive clone and heal are absent. RapidOne builds the same retouch engine in as a tab. | `app/src/export_card/photos.rs` (`RETOUCH_SECONDS`); `docs/retouch.md` |
| F7 | P2 | Export writes JPEG, PNG and TIFF only. No WebP, JPEG XL, AVIF, CUBE LUT, HDR gain map or watermark. Export presets are absent. | `README.md`; `docs/codebase/negs-app.md#exports` |
| F8 | P2 | Library search matches file name and folder only. Sidecars already carry tags, but the Library has no tag editor or tag facet. | `Browse::shown_indices`; `docs/sidecar-format.md` tags row |
| F9 | P2 | Interactive preview runs on the GPU but is deliberately capped at 38% of source; RapidRAW renders its 32-bit pipeline at screen resolution. The reference export is f64 on the CPU. No timing was measured for this audit. | `AGENTS.md` preview contract; `docs/development.md` |
| F10 | P3 | Lens correction follows the RAW decode; there is no manual Lensfun profile choice or perspective tool. | `When::LensCorrection` in the inspector schema |
| F11 | P3 | No HDR, panorama, long-exposure or burst merge, and no video. RapidRAW ships all five; 1.7.2 adds video, long exposure and burst denoise. | `docs/specs`; no merge surface in the app |
| F12 | P3 | Culling has no face model, so the Closed Eyes and Back Focus chips stay empty. RapidRAW's Auto Cull learns closed eyes. | `docs/codebase/negs-cull.md` (Linux deviations) |
| F13 | P2 | No object erase or inpainting. Mask repair is Heal and Clone; the LaMa repair in the retouch engine is not wired to masks. RapidOne erases objects with LaMa and a GPU fill. **Implemented in the working tree, with the fill rerun at export size.** | [Retouch studio](../specs/retouch-studio.md); `README.md` known gaps |
| F14 | P3 | No Lightroom or Aftershoot XMP edit import. Export embeds `xmp:Rating` only; edits stay in `.negs` sidecars. RapidOne reads XMP. | `crates/negs-library/src/xmp.rs`; `docs/sidecar-format.md` |

## What DarkNegs should not copy

- **A second catalog.** RapidRAW's tags and Immich sync are useful, but this
  app keeps photo facts in `.negs` sidecars. Tags belong in the sidecar and a
  Library facet, not in a new store.
- **A GPU rewrite race.** The film model is the product. Interactive speed
  matters (F9), but a new renderer is a programme, not a ticket.
- **AI for its own sake.** Generative remove, upscaling and learned styles are
  expensive and pull in model downloads. Detail and noise come first; those can
  follow.

## The two specs chosen for this cycle

The audit ranks F1 and F2 as the largest gaps that fit one cycle without a new
engine path or a model download. They were not the largest gaps overall; the
RapidOne comparison puts detail and noise first:

1. **Edit history** (`docs/specs/edit-history.md`) closes F1. It turns the
   existing undo stack into a named, inspectable list with jump-to-step, which
   is how RapidRAW, Lightroom and darktable let a photographer experiment
   safely.
2. **Library facets** (`docs/specs/library-facets.md`) closes F2. It puts
   camera, lens and capture-year rows in the Photos sidebar, using the filters
   and counts the model already has.

The remaining P1s are named, not silently dropped:

- F3 white-balance picker needs a documented RAW sample path and a solve that
  matches the film pipeline; it is its own spec.
- F4 masks need the ONNX model lifecycle and a refine brush; it is its own
  spec.
- F5 detail tools are the biggest gap and the first programme: a RAW denoise
  and capture-sharpening stage with cached, non-destructive results. It needs
  fast kernels and a model licence review, so it is not a ticket.

They stay as audit findings until a later cycle picks them.

## Sources

- RapidRAW feature page: https://www.getrapidraw.com/
- RapidRAW editor view (History): https://www.getrapidraw.com/docs/interface/editor-view
- RapidRAW library view: https://getrapidraw.com/docs/interface/library-view
- RapidRAW AI and masks: https://www.getrapidraw.com/docs/technical/ai-and-masks
- RapidRAW file formats: https://www.getrapidraw.com/docs/file-formats
- RapidRAW pipeline: https://getrapidraw.com/docs/technical/pipeline
- RapidRAW Details panel: https://www.getrapidraw.com/docs/adjustments/detail
- RapidRAW 1.7.2 changelog: https://www.getrapidraw.com/changelog/v1.7.2
- RapidRAW 1.7.3 changelog: https://www.getrapidraw.com/changelog/v1.7.3
- RapidOne 1.3.2 README: https://github.com/crispin81/RapidOne
- Lightroom Classic History panel: https://jkost.com/blog/2024/08/the-history-panel-and-before-after-view-in-lightroom-classic.html
- DarkNegs state: `STATUS.md`, `README.md`, `docs/specs/linux-feature-parity.md`
