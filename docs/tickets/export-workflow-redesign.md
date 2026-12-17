# Export workflow redesign: one flow for single and batch photo exports

**Status:** in-progress

## What to build

Replace the export workspace with one shared, preview-first flow for exporting
single photographs and batches as separate files. Remove Carousel from the
export workflow and user-facing app surfaces. Keep the one shared photo crop,
including its social-media aspect ratios and frame presets.

The export flow is the same feature wherever it is opened: Library, Develop,
and Export. It never owns a second crop, a second preview, a second selection
model, or a second Library.

## Owner requirements

- Remove Carousel completely from export. No Carousel option, project library,
  editor, slide rail, or Carousel export step in the export UI.
- Keep separate single-photo exports and batch exports.
- Make batch selection easy: select photographs in the Library, open Export,
  and export the selection in shown order. Add, remove, and reorder photos
  inside Export without losing the selection.
- Show a live preview everywhere in Export. Every step shows the exact frame
  that will be written: current crop, rotation, flip, border, social frame, and
  output shape. No gray matte or UI-only boxes around the picture.
- Keep social-media cropping: the same crop tool with social aspect presets
  works in Library, Develop, and Export.
- Crop is inline in Export. Done or Cancel returns to the exact Export step,
  photo, selection, destination, and choices that were open before cropping.
- Merge redundant linear steps. The flow has three steps: **Photos**, **Format
  and crop**, **Export**. Output choice lives in Photos; destination, file
  plan, preview, and the final Export action live together on Export.
- Redesign the surface from the top: persistent preview stage, clear hierarchy,
  restrained darkroom palette, strong typography, generous spacing, readable
  controls, obvious next action, empty/loading/error states, and no generic
  card-heavy AI layout.

## External crop/export research

- **RapidRAW** (CyberTimon/RapidRAW): crop is one adjustment object; the crop
  panel works in the editor and Enter/Escape return to the previous panel;
  Export stays in the editor and uses the same edit crop by default
  (`Apply crop` on). Preview and crop overlays stay sharp at screen resolution.
  https://www.getrapidraw.com/docs/other-panels/crop
  https://getrapidraw.com/docs/other-panels/export
  https://github.com/CyberTimon/RapidRAW/blob/main/src/hooks/useEditorActions.ts
- **darktable**: non-destructive crop module shows the full image with crop
  handles; every edit including crop runs through the export pipeline.
  https://docs.darktable.org/usermanual/5.6/en/module-reference/processing-modules/crop/
- **RawTherapee**: crop frame hides the cropped-off area from the saved image;
  the outer mask is preview-only. https://rawpedia.pixls.us/crop
- **digiKam**: removed crop area is greyed out as a preview overlay only; the
  saved file contains the crop. https://docs.digikam.org/en/image_editor/transform_tools.html
- **Immich**: one stored edit action list (crop/rotation/mirror); thumbnails,
  previews, and downloaded edited assets all derive from the same edits.
  https://immich.app/blog/immich-editor
  https://docs.immich.app/features/editing
- **LibrePhotos**: one saved edit per photo; viewer, library, thumbnails,
  downloads, and shares show the edited picture. https://docs.librephotos.com/docs/user-guide/editing-photos

Common pattern: one persisted crop/edit state, a live preview of the final
output, crop is reachable without abandoning export, and helper overlays are
never part of the exported file.

## Implementation plan

- [ ] Replace the five-step export flow with three steps: Photos, Format,
      Export. Remove Output and Review as separate steps.
- [ ] Remove Carousel choice, project picker, editor, and queue integration
      from the export UI and flow. Keep one-photo-per-file and batch exports.
- [ ] Build a persistent exact-frame preview for the open photo and every batch
      item; preview updates with crop, social frame, format, and size; no gray
      letterbox matte.
- [ ] Add the shared Crop action inside the export flow, using the same
      `CropSession`/`.negs` crop as Develop; Done and Cancel return to the exact
      step and state; social ratio presets remain available.
- [ ] Make batch selection clear: start from Library selection, show selected
      count and order, add/remove/reorder inside Export, and open with an
      obvious empty state.
- [ ] Redesign the export surface with a preview stage and a focused control
      column using the existing darkroom theme; verify at 1440×900.
- [ ] Update focused tests and documentation; run `./bin/tpl build`,
      `./bin/tpl check`, and isolated headless Sway screen verification.

## Acceptance criteria

- [ ] Opening Export from Develop shows the open photograph with its exact
      current crop and social frame in the preview; exported bytes match the
      preview framing.
- [ ] Opening Export from Library uses the Library selection as the batch in
      shown order; single-photo and multi-photo exports both work; adding and
      removing photos is obvious.
- [ ] No Carousel option, project picker, slide editor, or slide output appears
      in the export workspace.
- [ ] Crop from Export uses the same crop as Develop and Library; Done and
      Cancel return to the same Export step without losing choices, destination,
      selected photos, or scroll/selection state.
- [ ] Preview shows exact exported pixels at display resolution everywhere,
      including Separate photos, with no gray boxes/matte around the image.
- [ ] Social crop ratios and named social frames still work.
- [ ] Focused Rust tests pass, `./bin/tpl build` and `./bin/tpl check` pass, and
      Isolated headless Sway verifies the redesigned flow on the built app.

## Blocked by

None.
