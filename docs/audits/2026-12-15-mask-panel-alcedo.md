# Mask panel audit against Alcedo Studio

Date: 2026-12-15. Reference: Alcedo Studio 0.3.8, `zidage/AlcedoStudio`,
`docs/features.md` sections **AI Masks** and **Range Masks**, and
`alcedo_studio/src/ui/alcedo_main/qml/EditorAiMaskPanel.qml`,
`EditorMaskRangeSection.qml`, `RangeSelectorBar.qml`,
`EditorMasksContextPanel.qml`. Scope: the Negs Masks tab only.

## What Alcedo does

- **AI Mask panel:** separate tool for a new or stored mask. Tasks: Subject,
  Background, Sky, People (with a person list to include or exclude).
- **Any object:** Point, Box or Path tools with Add/Subtract. A click level
  picks small, medium or large region. Prompts show on the viewport.
- **Feather and Expand:** sliders in pixels. Feather 0–50 px, step 0.5,
  one decimal; Expand -50 to 50 px, whole pixels.
- **Mask undo/redo:** temporary inside the tool; Confirm commits one history
  step; Close cancels.
- **Progress:** stage text and progress bar; working border; model-missing
  state links to Settings › AI Models.
- **Range section (same for every mask kind, fixed above the mask controls):**
  collapsible "Luminance/Hue Range": Luminance Range and Hue Range bars,
  typed value fields (luminance 0–100 shown with one decimal; hue 0–360),
  Softness slider for each range, Saturation Threshold slider, and a
  "Show selection" checkbox.
- **Range bar (RangeSelectorBar.qml):** filled gradient track (luminance or
  hue gradient), selected interval framed, outside dimmed by the actual
  softness curve, two handles, drag body to move both, Shift for 1/10 speed,
  double-click to reset to full range, arrow keys and wheel over a handle,
  hue range can wrap across 0°/360°.
- **Mask list column:** name field, Enabled, Invert, Opacity, Edit AI Mask,
  and geometry controls for gradient/radial masks (position nudge, radii,
  rotation, feather/transition) plus Confirm.
- **Saved masks** stay in the project and render without running the models.
- **Models:** download in Settings › AI Models with license, size and
  progress. (Alcedo notes AI features are unavailable on Linux for now.)

## What Negs does now

- **Sources:** New brush, Subject, Background, Sky, People, Depth near,
  Depth mid, Depth far. People maps to the existing BEN3 matte (no person
  list yet); Mac sidecars keep loading their stored layers.
- **Models:** BEN3 matte first for Subject/Background/People (then
  MobileSAM, u2net); optional depth model; Sky estimated in the app from
  colour and position.
- **Select object (SAM 2.1):** `mask-select-object` toggle, Point/Path/Box
  mode buttons, Add/Subtract, click-level buttons (Small/Medium/Large),
  tool Undo/Redo, Clear and Confirm. Point places a marker per click; Path
  drags a polyline of points; Box drags one rectangle. Markers draw on the
  canvas through the source-to-shown mapping, green for add and red for
  subtract. Releasing a point, path or box runs SAM 2.1 automatically; a
  prompt changed while SAM runs queues one rerun. A click-level Point adds a
  synthetic box around the last positive click. The decoder gets box labels
  2/3 before point labels 1/0 and stores the best candidate as a red
  candidate overlay until **Confirm** adds it as one mask undo step.
  Cancel-style clearing and tool Undo/Redo keep prompt state snapshots.
- **Feather and Expand:** sliders on every mask layer in pixel units.
  Feather 0–50 px (step 0.5), Expand −50 to 50 px (step 1). Stored in the
  existing sidecar `feather`/`expand` fields; engine shapes mask pixels by
  blur radius and dilation/erosion radius, capped at 50 px.
- **Range:** separate Range section with Luminance Range and Hue Range
  bars. Each bar has typed low/high fields (luminance shown 0–100 with one
  decimal, hue 0–360), a 128-step luminance or hue gradient track, selected
  interval framed (two frames when hue wraps), outside dimmed by the
  softness curve, two handles, body drag to move the interval, Shift for
  1/10 speed, double-click to reset to the full range, arrow keys on the
  focused bar and wheel over the nearest handle. Hue can wrap across
  0°/360°. Sliders below add Luminance Softness, Hue Softness and Saturation
  Threshold. Sidecar keys: `luminance_range`, `hue_range`,
  `luminance_softness`, `hue_softness`, `hue_min_chroma`. Engine gates by
  encoded luma and HSL hue with smoothstep edges, wrapped hue distance and
  a chroma gate; full default ranges mean no limit. Canvas overlay applies
  the same gate.
- **Show selection:** checkbox shows the result as a red overlay (otherwise
  amber).
- **Mask undo/redo:** mask-list Undo mask / Redo mask buttons use a
  mask-only history captured before each mask mutation and at the end of a
  drag interaction. Tool undo/redo stays separate for prompts.
- **Brush:** Add/Erase, size, Show mask, opacity.
- **Repair:** Erase (inpainting), Heal, Clone; erase strokes rerun at export
  size.
- **Storage:** each mask is a PNG in the `.negs` sidecar; renders again
  without the model.
- **Settings › AI Models:** fifth tab listing the embedded pinned manifest
  (`app/assets/mask-models.toml`): SAM 2.1 Hiera Tiny encoder and decoder,
  and BEN3. Each card shows title, file, size, license, source, truncated
  SHA-256 and Installed / Not installed state, with a Download button.
  Download runs `curl` on the background executor, verifies the full
  SHA-256 with `sha256sum`, removes a mismatched file and renames the
  verified file into `NEGS_ONNX_MODELS` or `~/.local/share/negs/models`.
  Result text appears under the cards.

## Gaps against Alcedo

| Area | Alcedo | Negs | Effect |
|---|---|---|---|
| People | Select People, include/exclude individuals | People button maps to one BEN3 matte | No per-person include/exclude list. |
| Gradient/radial shapes | Position nudge, radii, rotation, inner/outer feather | Brush and AI masks only | No geometric gradient/radial mask UI. |
| Range layout | Fixed collapsible section above mask controls | Separate Range section below Edge | Minor layout difference. |
| Confirm/Close model | Temporary tool state with Close cancel | Confirm adds a candidate; Clear and prompt undo/redo discard prompts | No explicit Close cancel button over a stored mask. |
| Model-missing flow | Built into panel with Open AI Models | Status/tooltip names folder or model; Settings › AI Models is separate tab | No direct jump from panel to the models tab. |
| Download progress | Progress bar with percentage | "Downloading…" label and result line; no byte progress | No size-based progress display. |
| Masks tab layout | Dedicated AI Mask panel | Inline sections inside the existing Masks tab | Same tab also hosts brush and repair. |

Negs is ahead on repair: Heal, Clone and inpainting Erase are in the same tab,
and the erase strokes rerun at export size.

## What this change did (all uncommitted)

- SAM 2.1 point, path and box prompts, canvas marker/box/path drawing, drag
  gestures, automatic run with pending rerun, click levels, candidate overlay,
  Confirm, and prompt/tool undo-redo: `crates/negs-app/src/masks.rs`,
  `app/src/canvas.rs`, `app/src/inspector.rs`, `app/src/masks_ai.rs`,
  `app/src/masks_onnx.rs`, `app/src/main.rs`, `app/tools/masks_infer.py`.
- Feather and Expand in pixel units: `masks.rs` and
  `spektrafilm-core/src/post.rs`.
- Range numeric fields, softness and saturation-threshold sliders, gradient
  bars with softness dimming, wrap, body drag, Shift fine drag, keyboard and
  wheel steps, double-click reset, hue wrap, and new sidecar softness/chroma
  keys: `masks.rs`, `post.rs`, `model.rs`, `inspector.rs`, `canvas.rs`.
- Mask-only undo/redo history: `crates/negs-app/src/model.rs` and
  `inspector.rs`.
- People source button: `inspector.rs` maps to existing `MaskSource::People`
  / BEN3.
- Settings › AI Models tab, pinned manifest metadata and verified download:
  `app/src/mask_models.rs`, `app/assets/mask-models.toml`,
  `app/src/settings_window.rs`.

## Not done

- No per-person include/exclude list, gradient/radial geometry controls, or
  in-panel link to AI Models.
- No byte-percentage download progress bar; no cancel-download button.
- No highlight reconstruction or DuckDB catalog in this audit's scope
  (implemented separately; unverified).

## Verification

- `./bin/tpl build` passed and `./bin/tpl check` passed (27 checks, 0 failed)
  on the working tree. This proves compilation and repository structure only.
- No prompt drawing, SAM run, mask undo/redo, range bar interaction, model
  download or Settings page was observed in the built app. Those behaviours
  stay unverified until the owner opens the app. The default build has the
  `onnx` feature off, so SAM and matte inference take the Python path
  (`app/tools/masks_infer.py`); the new Python path handling for path points
  and auto boxes is untested.
- Focused Rust tests are unrun because `scripts/warm_build_gate.py` blocks
  `cargo test`.
- Alcedo reference facts come from the upstream `docs/features.md` and QML
  files read on 2026-12-15.
