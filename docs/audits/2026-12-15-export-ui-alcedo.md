# Export UI audit against Alcedo Studio

Date: 2026-12-15. Reference: Alcedo Studio 0.3.8, `zidage/AlcedoStudio`,
`docs/features.md` section **Export** and
`alcedo_studio/src/ui/alcedo_main/qml/ExportInspectorPanel.qml`,
`ExportPresetPicker.qml`, `ExportNamingEditor.qml`. Scope: the Negs export
surface only.

## What Alcedo does

- **Placement:** Export is a page in the right-side inspector, not a dialog
  or a wizard. Settings scroll in one column; the Export button stays pinned
  at the bottom.
- **Sections:** collapsible groups, all visible in one scroll: Preset,
  Destination, File Naming, Metadata & Color, SDR Export, HDR Export, Export
  Queue, Export Progress.
- **Presets:** seven built-in presets (Standard, Web, Social Media, Email,
  Maximum Quality JPEG, 16-bit TIFF, EXR Archive) plus save and delete of
  custom presets. A preset sets every choice except the destination.
- **Formats:** JPEG, PNG, TIFF, EXR (Ultra HDR JPEG is a separate HDR export
  mode). 8, 16 or 32 bits where the format allows.
- **Format controls:** segmented switches for format and bit depth, JPEG
  quality slider, PNG level slider, TIFF compression switch.
- **Sizing:** segmented switch for longest edge, width × height bounds, or
  print size (width, height, unit, DPI).
- **Destination:** folder text, Browse, "Put in Subfolder" toggle and name.
- **Metadata & Color:** EXIF, ICC profile and GPS toggles.
- **HDR Export:** Ultra HDR quality, max edge, dithering.
- **Queue:** add selected, clear, scrollable list with per-row status and
  progress, Export Progress bar.

## What Negs does now

- **Placement:** a centered card over the workspace, max 940 × 820 px, with a
  header, the step body and a footer. The photograph and side panels stay
  visible around the card.
- **Shape:** five linear steps: **Photos**, **Output**, **Format**, **Review**,
  **Export**. One step is on screen at a time. The header names all five,
  marks the current one, and opens earlier ones. Back and Continue stay in
  the footer; Continue is disabled with a reason when the set is empty.
- **Photos:** ordered queue with add selection, remove, move up/down,
  estimated or measured time per file and a total.
- **Output:** Separate photos or Carousel, with the current count.
- **Format:** for Separate photos, the existing choices (JPEG, PNG, TIFF;
  8/16 bits for PNG and TIFF; size by full, long or short edge with pixels;
  sRGB, Adobe RGB, ProPhoto RGB (16-bit only); JPEG quality; naming
  `Name_Film`, `Name` or custom `{name}`/`{film}`; existing-file policy).
  For Carousel, the rewritten three-column editor: slide rail, preview stage,
  grouped inspector (SLIDE, ADD, ORDER, LAYERS, CAPTION, and EXPORT hidden in
  the flow).
- **Review:** destination folder, every planned file with size, format and
  blocking preflight reason.
- **Export:** summary card (files, format, size, folder) and one Export
  button. The existing batch journal, progress, cancel and retry are
  unchanged.
- **Saved sets…:** existing carousel project list as a picker.
- **Title:** header reads "EXPORT Studio" with small-caps step labels and
  radio-style output rows.

## Gaps against Alcedo

| Area | Alcedo | Negs | Effect |
|---|---|---|---|
| Placement | Right inspector page, always-visible sections | Centered card with a 5-step wizard | Export is modal-like and hides non-current choices; user navigates back to compare. Deliberate response to "not a full page". |
| Section layout | Collapsible Preset, Destination, Naming, Metadata, SDR, HDR, Queue, Progress | Step wizard; no collapsibles | Different mental model; settings are split across steps, not one scroll. |
| OpenEXR | Yes, EXR format | No | No scene-linear archive output. |
| Ultra HDR JPEG | Yes, HDR section with quality, max edge, dithering | No | No HDR stills. |
| 32-bit output | Yes | No | 16-bit is the deepest file. |
| PNG level / TIFF compression | Sliders/switches | Not exposed | Fixed encoder defaults. |
| Exact dimensions | Width and height | One edge plus pixels | Cannot hit a fixed pixel box. |
| Print size | Width, height, unit, DPI | No | No DPI-based sizing. |
| Subfolder | "Put in Subfolder" toggle and name | No | Files always go straight into the chosen folder. |
| ICC embed toggle | Yes | Always embedded | No way to write a bare file. |
| Metadata toggles | EXIF, ICC, GPS | Not exposed | GPS and EXIF always follow the source. |
| Presets | Seven built-in, plus save/delete custom | None | Every export repeats the same choices. |
| Filename tokens | Flexible pattern editor | `{name}`, `{film}` | Fewer naming patterns. |
| Destination placement | Its own section with Browse, above format | In Review step only | Destination is not visible while choosing format. |
| Carousel | None | Three-pane slide editor, named social frames, batch queue, journal | Negs-only. Inside the card the editor is cramped at 940 px max width. |

The Request "the export page does not look like Alcedo Studio" conflict:
Alcedo's export is a right inspector page, not a centered card. Negs keeps the
centered card because of the earlier "not a full page" rule. This audit does
not change that choice.

## What this change did (all uncommitted)

- Bounded card overlay in `app/src/export_card/shell.rs` instead of a
  full-window page.
- Linear flow model in `crates/negs-app/src/export_flow.rs`; step screens in
  `app/src/export_card/flow.rs`.
- Header with small-caps labels, numbered step tabs, "EXPORT Studio" title.
- Output presets as radio-style rows with count.
- Carousel editor rewritten in `app/src/export_card/carousel_editor.rs`
  (150 px rail, 420 px stage, 270 px grouped inspector).
- Review and Export steps own the plan and the single Export action.

## Not done

- No new format, bit depth, sizing mode, subfolder, metadata toggle or
  preset. No change to export bytes, naming, preflight or the journal.
- No inspector-page placement; no collapsible sections; no export preview.

## Verification

- `./bin/tpl build` and `./bin/tpl check` passed (27 checks, 0 failed) on
  the working tree. This proves compilation and repository structure only.
- The owner has not opened the export card or the carousel editor. The screen
  is unverified. Focused tests are unrun because `scripts/warm_build_gate.py`
  blocks `cargo test`.
- Alcedo reference facts come from the upstream `docs/features.md` and QML
  files read on 2026-12-15.
