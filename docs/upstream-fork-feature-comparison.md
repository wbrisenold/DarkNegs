# Upstream and fork feature comparison

Comparison baseline: upstream `noahhaasis/negs` at `7127deb3`, the current merge parent. The fork worktree contains staged and unstaged changes. Feature descriptions are source-based; the linked screenshots are visual evidence from the running Intel macOS app, with per-feature limits called out below. Screenshots do not establish successful processing on every photo, installed optional models, export quality, or release readiness.

Upstream already documents the spectral film-development engine, stocks and papers, RAW/JPEG/TIFF/PNG input, crop and borders, presets, LUT export, photo export, browser/macOS/Windows/Linux/Android targets, basic Mac and Windows folder Gallery, ratings, Lightroom sending, and batch export. These shared features are excluded below. The README's only textual delta from the merge parent is an HNCS attribution addition.

The screenshots below are actual captures from the canonical macOS app and use repository sample images. Captures avoid the user's personal project. The selected portrait is `DSC_2498.dng`.

## Fork-only macOS features

### Project Library

Project and group organization with a dedicated Library workspace; project-scoped browsing, filtering, detail inspection, selection, marking/rating, development handoff, and batch export actions. This extends upstream's folder Gallery rather than introducing the basic concept of a photo library.

UI: Library workspace showing the sample group, project photo count, review filters, and batch actions. Sources: `macos/Sources/NegsApp/LibraryWorkspaceView.swift`, `LibraryWorkflow.swift`, `PhotoLibrary.swift`, `EditorWindowController.swift`, `TitleBar.swift`.

![Live Library showing the sample project, group photo count, review filters and batch actions](readme/library-projects.webp)

### AI culling suggestions

Library analysis combines local Vision signals and deterministic image signals to show culling scores and Top Picks/review filters. These are suggestions, not automatic keep/delete decisions. The aesthetic model requires macOS 15 or later; other available signals may differ by system version.

UI: Library grid and selected-photo culling detail, with analysis/filter controls. Sources: `macos/Sources/NegsApp/CullAnalyzer.swift`, `PhotoLibrary.swift`, `LibraryWorkspaceView.swift`.

![Live sample Library after AI culling, with per-photo scores and Top Picks](readme/ai-culling.webp)

### Editable subject and background masks

Apple Vision selection options include subject, background, foreground object, other foreground objects, and people. Users can paint and erase on the photograph, refine a selection, toggle its overlay, and adjust exposure, temperature, tint, and saturation through a mask.

UI: Inspector **Masks** tab with selection, brush and per-mask controls. In this capture, Vision failed to create a mask for the repository sample, so no active mask is shown. Sources: `macos/Sources/NegsApp/BackgroundMask.swift`, `MaskPainting.swift`, `Inspector.swift`, `EditorModel.swift`; mask application in `crates/spektrafilm-core/src/post.rs`.

![Live Masks panel with selection, brush and per-mask controls; Vision did not create a sample mask](readme/editable-masks.webp)

### Depth masks

Local Depth Anything inference creates editable near, middle, or far masks. Users can preview the depth map and adjust the range; the depth model downloads on first use. The packaged depth runtime must also be present for inference.

UI: Inspector **Masks** tab with near/middle/far depth choices. A completed inference is not shown in this capture. Sources: `macos/Sources/NegsApp/DepthMask.swift`, `Inspector.swift`, `scripts/build_depth_runtime.sh`.

![Live depth menu with near, middle and far selection options](readme/depth-masks.webp)

### Masked object removal

Repair a masked area with local LaMa or GPT Image. LaMa's pinned Core ML package downloads on first use (the model weights are about 216 MB). GPT Image sends the selected image area to OpenAI and requires a user API key; API usage is billed separately.

UI: Repair provider controls depend on an active mask. Vision failed on the sample used for this capture, so those controls and an object-removal result could not be shown; the linked image documents the mask entry point, not a successful repair. Sources: `macos/Sources/NegsApp/LaMaInpainting.swift`, `OpenAIImageInpainting.swift`, `Settings.swift`, `Inspector.swift`.

![Live Masks panel used as the mask entry point needed before the conditional repair controls become available; the same capture as the editable-mask section](readme/editable-masks.webp)

### RAW white-balance sampling and camera presets

For RAW files, users can click a neutral patch to sample a local RAW area. Camera preset choices and fine tuning are available when matching camera data exists. A custom wheel sets temperature horizontally, from cool to warm, and tint vertically, from magenta to green, and **Link tint to temperature** follows the camera's preview. The feature does not imply support for every camera. The source also contains an ITCWB estimation action, but no connected user-facing control was found in this review, so that action is not advertised here.

UI: Color tab, **RAW White Balance** section; capture the neutral-area picker and a supported camera preset state. Sources: `macos/Sources/NegsApp/Inspector.swift`, `EditorModel.swift`, `crates/spektrafilm-io/src/darktable_wb_presets.json`, `crates/spektrafilm-io/src/white_balance.rs`.

![Live Color panel showing the RAW neutral-area picker, temperature and tint, and the custom white-balance wheel](readme/raw-white-balance.webp)

### ME deSatch

ME deSatch adds global and hue-family color-density controls; zero is identity and the controls reduce color density. The implementation adapts inferred controls because the original DCTL is opaque. Behavior and source licensing are documented in `docs/me-desatch-notice.md`.

UI: Color tab, **Color Density · ME deSatch** section. Sources: `macos/Sources/NegsApp/Inspector.swift`, `crates/spektrafilm-core/src/post.rs`.

![Live Color panel with the global and hue-family ME deSatch controls](readme/me-desatch.webp)

### Skin Shaper

Controls shape hue, saturation, density and luminance over a selected range in the developed image. This is a color adjustment control, not an automatic skin retouch or skin selection tool.

UI: Color tab, **Skin Shaper** section. Sources: `macos/Sources/NegsApp/Inspector.swift`, `crates/spektrafilm-core/src/post.rs`.

![Live Color panel showing Skin Shaper controls](readme/skin-shaper.webp)

### Added output looks

Output Transform includes two AgX states, Blender's AgX contrast looks, Khronos PBR Neutral, and two HNCS options. **AgX · Negs Fit** is a compact approximation adapted from the published Filament fit; it is not a one-to-one Blender transform. **AgX · Blender Base** is Blender 4.5's reference `AgX` view: the ACES2065-1 → E-Gamut → lg2 allocation → 57³ formation LUT → Rec.1886 chain from Blender's official OCIO configuration. Its sRGB output is compared pixel-for-pixel against Blender's PyOpenColorIO processor in the core tests; parity is claimed for sRGB, and other output spaces map that image into their primaries. The selectable **AgX Look** applies Blender's Punchy, Greyscale or Very High through Very Low Contrast looks through 45³ composite tables, 65³ for the two strongest contrast looks (within about 0.003 in sRGB). **Khronos PBR Neutral** reproduces Blender's neutral-preserving highlight roll-off and is tested against a PyOpenColorIO fixture. HNCS is explicitly an approximation, not Hasselblad's proprietary rendering.

UI: **Scan & Color → Output Transform**, selector. Sources: `macos/Sources/NegsApp/Inspector.swift`, `crates/spektrafilm-core/src/agx.rs`, `agx_blender.rs`, `pbr_neutral.rs`, `hncs.rs`; HNCS attribution in `macos/ThirdPartyLicenses/Hncs-MIT.txt`, Blender AgX attribution in `macos/ThirdPartyLicenses/Blender-AgX-GPL.txt`.

![Live Output Transform control with AgX Negs Fit selected](readme/output-looks.webp)

### Auto straighten

The Light panel offers Auto straighten. On the portrait sample, the app reported that it found no reliable straight lines and left the image unchanged; this capture documents the real no-change result.

UI: Light tab, **Auto Corrections**. Source: `macos/Sources/NegsApp/Inspector.swift`.

![Live Auto straighten result on a sample without reliable straight lines](readme/auto-straighten.webp)

### Film Expand

Film-stage Expand controls expose black point, white point and color mode. Film compression parameters exist in the engine, but this review did not confirm a corresponding user-facing compression control, so compression is not listed as a UI feature.

UI: Film tab, **Expand** section. Sources: `macos/Sources/NegsApp/Inspector.swift`, `crates/spektrafilm-core/src/post.rs`.

![Live Light panel showing Auto straighten and Film Expand controls](readme/film-expand.webp)

### Saved edit versions

Save two versions of one photograph, compare them with wipe or three-up views, select either version for more edits, and export a saved version. Upstream photo-to-photo comparison is separate and already exists there.

UI: editor preview's **Preview** selector and version actions. Sources: `macos/Sources/NegsApp/NegsApp.swift`, `EditorModel.swift`, `PreviewCanvas.swift`.

![Live wipe comparing saved Version 1 and Version 2 of the same sample photograph](readme/edit-versions.webp)

### Crop composition guides

Crop overlays include thirds, golden ratio, fifths, diagonals and center guides. A crop preset can describe the finished canvas including a supported border. Guides are not part of the export.

UI: Crop screen, **Composition Guides** and crop-ratio controls. Sources: `macos/Sources/NegsApp/Crop.swift`, `Inspector.swift`.

![Live crop screen with rule-of-thirds guide and aspect-ratio choices](readme/crop-guides.webp)

### Global reset defaults

Choose parameter groups to preserve during reset and save current values as a global reset baseline.

UI: Inspector **Reset** popover, **Global Reset Defaults**. Sources: `macos/Sources/NegsApp/Inspector.swift`, `EditorModel.swift`.

![Live Global Reset Defaults popover with parameter-group checkboxes](readme/reset-defaults.webp)

## Other source changes

The 407-path worktree delta also contains broad engine, GPU, RAW/I/O, color-management, cache, preview-lifecycle, export, and platform-specific maintenance changes, plus test/benchmark tools, build and release workflows, dependency/license records, and documentation. These are not standalone README feature claims without runtime, visual, or benchmark evidence. Linux, web, and Windows paths change, but no new platform is added. Android is already present upstream. No film-stock or border asset additions appear in this diff. Forty-three deleted paths are BW-expansion review diagnostic/render/validation log files; no product source files are deleted. One documentation license file is renamed without content change.

## Screenshot photo credit

Screenshots use repository samples only. `DSC_2498.dng` is credited to **Skrypchenko / Signature Edits**, matching the source's original Artist metadata. See [sample provenance](web/sample/README.md) and the [Signature Edits license review](web/sample/LICENSE-signature-edits.txt). The license review covers that resized derivative and records the applicable source terms; it also notes that separate rights for recognizable people, trademarks, and artwork were not independently verified. Do not use personal library photos. Credit any different sample image at the screenshots where it appears.

## Evidence limits

- This is a source comparison against merge parent `7127deb3`, not a claim about the committed fork release or published artifacts.
- Screenshots verify visible macOS UI on the displayed sample inputs. The mask screenshot does not show a successfully created mask; depth inference and object removal were not completed in this capture session.
- Source presence and screenshots do not establish output quality on other images, optional model installation, cross-platform parity, or performance. No build, tests, benchmark, or export was run specifically for this documentation pass.
- Upstream capabilities are based on its README at the comparison baseline. Existing shared features should remain described as Negs capabilities, not unique fork additions.
