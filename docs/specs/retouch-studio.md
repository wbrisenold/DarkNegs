# Retouch studio: masks, erase and the white-balance picker

Status: implemented in the working tree. The local isolated Sway screen check
and the CI cargo tests are the remaining acceptance. Tickets:
[`docs/tickets/retouch-studio/`](../tickets/retouch-studio/README.md). Audit
findings: F3 (masks), F5 (detail is separate), F13 (object erase) and the
white-balance gap in
[the competitive audit](../audits/2026-12-12-competitive-audit.md).

## Problem Statement

A photographer moving from RapidOne or RapidRAW expects four things beside the
photograph:

- **A person selection** that needs no painting. No People button: one segmentation model backs both names, so it would make the same mask as Subject. One honest Subject control covers the person on a portrait and the main subject in a group.
- **A sky mask** for the horizon, without hand-painting along branches.
- **Object erase** that rebuilds what was behind a sign, a wire or a stranger.
- **A white-balance eyedropper**: click something grey, and the photograph
  balances on it.

DarkNegs has a Retouch tab that drives the optional RapidRetouch engine, and
Masks has Brush, Subject, Background and three depth bands. But:

- The mask model can store a `people` layer, but no tool should make two names for one model.
- Sky does not exist at all.
- Repair is Heal and Clone, which copy a nearby area. Nothing rebuilds a
  missing background.
- White balance is a pad and two sliders. The engine already has a neutral
  picker command, but no screen calls it.

The gap is not one feature. It is the editing vocabulary a retoucher uses
every day.

## Solution

The Retouch tab stays the portrait surface it is. The tools that belong to a
painted selection go to **Masks**, where the brush already lives:

- **Selection** gains **Sky** beside Subject, Background and the depth
  bands. Subject finds the main person or object with the installed model;
  there is one control, not a second People button that would make the same
  mask. Sky is estimated in the app from colour, texture and position, so it
  needs no download.
- **Repair** gains **Erase**, beside Heal and Clone. Erase sends the painted
  areas to the optional RapidRetouch engine's inpainting model (LaMa), stores
  the preview fill for display, and keeps the brush strokes. Export renders a
  borderless full-size base, replays the strokes through the engine, and cuts
  a full-size patch, so a small erased object stays sharp. Without the engine
  it says how to install it; Heal and Clone still work.
- **White balance** gains **Pick**, an eyedropper in the RAW balance pad. The
  next canvas click reads a 7×7 neutral sample from the RAW through the image
  engine and sets Kelvin and tint so that spot reads grey. The film look and
  the scan never bias the reading.

The Retouch tab keeps its sliders, its own setup and its Export path, and
points to Masks › Erase for object removal so the two surfaces read as one
tool.

## User stories

1. As a photographer, I want Subject to select the person on a portrait or the main object, so that I do not paint around it.
2. As a photographer, I want one Subject control, not two buttons that make the same mask, so that the panel says what it does.
3. As a photographer, I want a `people` layer from an older sidecar to keep its label and corrections, so that a Mac edit reads the same here.
4. As a landscape photographer, I want a Sky button, so that I can darken or warm the sky in one action.
5. As a landscape photographer, I want Sky to work without a model download, so that the first click is immediate.
6. As a landscape photographer, I want a thin wire closed back into the sky selection, so that I do not paint around it by hand.
7. As a landscape photographer, I want a blue object low in the frame to stay out of the sky mask, so that a car or a jacket is not selected.
8. As a photographer, I want Sky added as a normal mask layer, so that Invert, Remove and the four corrections work on it unchanged.
9. As a retoucher, I want an Erase button in Repair, so that I can remove an object rather than clone over it.
10. As a retoucher, I want Erase to fill only the painted area, so that the rest of the photograph is untouched.
11. As a retoucher, I want two painted objects to become two fills, so that the space between them is not erased.
12. As a retoucher, I want the erased result and its strokes stored in the edit, so that they survive closing the photograph.
13. As a retoucher, I want Export to rerun the stored fill at export size, so that a small erased object stays sharp in a large file, and a clear error when the engine is missing at export, so that I know why it cannot rerun.
14. As a retoucher, I want Heal and Clone to stay, so that a small blemish does not need the AI engine.
15. As a retoucher, I want a clear message when the optional engine is not installed, so that I know where Set up Retouch lives.
16. As a retoucher, I want Erase to refuse an empty mask with a plain message, so that nothing appears to happen silently.
17. As a photographer, I want a Pick button in the RAW white-balance pad, so that I can balance on a grey card without guessing Kelvin.
18. As a photographer, I want the picker to read the RAW, not the film-rendered preview, so that the warm film cannot bias the result.
19. As a photographer, I want the average of a small area, so that one noisy pixel does not set the balance.
20. As a photographer, I want the click to land where I clicked after crop, straighten and rotation, so that the sample is the thing I pointed at.
21. As a photographer, I want the picker to set Custom mode, so that the Kelvin and tint it found are visible and editable.
22. As a photographer, I want the picker to be one undo step, so that Undo returns the previous balance.
23. As a photographer, I want a dark, clipped or strongly coloured spot to report a plain reason, so that I can pick another spot.
24. As a photographer, I want the picker to cancel after one click, so that the canvas returns to panning.
25. As a photographer, I want a crosshair while the picker waits, so that I know the next click samples.
26. As a keyboard user, I want the existing Masks brush keys and sliders to keep working, so that the new buttons change nothing else.
27. As a Retouch user, I want a link from Retouch to Masks › Erase, so that I find object removal where the brush is.
28. As a maintainer, I want Sky as pure maths in a crate, so that it is tested in CI without a model or a GPU.
29. As a maintainer, I want the mask stroke conversion tested, so that a change in the brush maths cannot silently move an erase.
30. As a maintainer, I want no new sidecar field, so that an older build reads the same mask layers and patches.
31. As a maintainer, I want the optional engine to stay optional, so that the app builds and edits without it.

## Implementation decisions

- **One mask model.** Sky is a new `MaskSource` with the key `sky`. People
  stays a readable key for a Mac sidecar. Both write the existing
  `post.background_masks` layer shape. The only new key is `erase_strokes`,
  which the Mac ignores; no control makes a new people layer.
- **Sky is local and deterministic, with named limits.** The estimate reads
  blue and overcast skies. A warm sunset (high chroma) or a white wall in the
  top band can miss or over-select; the brush corrects it. A trained sky
  model is a separate download decision. A new pure module estimates the mask at
  a working size of 640 px: a blue cue, a bright low-saturation cue, a
  top-of-frame prior, a texture penalty, a 4-connected region grow from the
  top edge, a short-gap close for a thin wire or twig, a hole close, a speck
  removal and two small blurs. A wide branch stays out. The result is resized
  to the preview. No model, no network.
- **One Subject control, not two.** `MaskSource::People` asked for the same
  segmentation provider as Subject, and that model returns one salient-subject
  mask. A People button would ship the same result under another name, so the
  panel has Subject only. Its tooltip says the model finds a person, an animal
  or an object, and the ONNX page says a group gives the main subject. A true
  multi-person People mask needs a different model; that is a later decision.
- **Erase converts paint to strokes.** The optional engine takes brush
  strokes, not mask PNGs. A new pure function labels the painted areas,
  keeps the largest six above a four-pixel floor, and walks each area in
  horizontal passes with a radius of 2% of the long edge. Points and radius
  are fractions, so the preview and a full-size export take the same stroke.
- **Erase uses the optional engine's removal.** One `remove` call per area
  with a neutral look (`{}`), then the returned preview is cut over the
  mask's bounds. The existing mask patch fields carry the result. The main
  engine composites the patch through the mask on preview and export, so no
  new export path is added.
- **Erase has a plain fallback.** Without the engine, the alert names the
  Retouch setup. Heal and Clone remain the no-install path.
- **Erase stores strokes and reruns them at export.** The preview patch is
  cut from the engine's 2048 px preview for display. The layer also keeps
  `erase_strokes`: points and radius as fractions of the frame. At export the
  app renders a borderless base with the layer's patch and grade removed,
  replays the strokes through the engine, and cuts a full-size patch in the
  export colour space. The final encode then composites it through the mask.
  A small erased object is sharp at any size the engine can render. This needs
  the engine at export: without it the export fails with the setup message,
  because a silent upscale is the soft result this replaces. An erase photograph
  pays one extra full-size render at export. Six painted areas run in one
  press; the status names any left, which need their own mask because a
  second press on the same mask finds the same six. A small dab is still an
  object: the speck floor is four pixels, not a share of the frame.
- **The white-balance picker is an engine command.** The native helper
  already exposes `estimate_neutral_white_balance`: it decodes at 25%, takes a
  7×7 area, rejects dark and clipped pixels, trims the extremes and searches
  mireds and tint with the same colour-adaptation matrix the RAW path uses.
  The app sends the source path and the click fractions; the shared model
  applies Custom mode, Kelvin and tint as one undo step.
- **One click map.** The crop, straighten, rotation and flip inverse that
  masks already use is factored out and reused for the picker. Both read the
  same source fractions.
- **The picker is a modal brush-like wait.** The pad button toggles it, the
  canvas shows a crosshair, one click samples, then it clears. Closing or
  changing the photograph clears it.
- **The Retouch tab is unchanged in behaviour.** It gains one line and a
  Masks link; object removal is not duplicated there.
- **Placement follows the existing panel grammar.** Selection actions are
  outlined buttons above the brush controls. Repair is its own section.
  Every new control has a one-line tooltip, and the status line keeps saying
  what needs a model and what does not.

## Testing decisions

- Test behaviour, not implementation: a sky on a synthetic frame is selected;
  grass, a building and a low blue object are not; a frame without sky selects
  almost nothing; a thin branch is closed back in.
- Test the erase stroke where it is observable: two painted squares become
  two strokes, each stays over its own area, points and radius are fractions,
  and an empty mask makes no stroke.
- Test the patch cut: the stored bounds cover the paint and the PNG is not
  empty.
- Test the export path without an engine: strokes survive a layer round trip,
  the base pass clears the patch and the layer's grade, the stroke box covers
  the brush margin, and a full-size crop keeps its normalized place.
- The picker's engine reply has no unit test: CI has no engine. Its Kelvin
  and tint snapping uses the helper the pad's existing test already covers.
  Verify the picker locally in isolated headless Sway with a grey card and a clipped spot.
- CI runs the cargo tests because the local warm gate blocks them. A build
  proves compilation only. Local isolated Sway checks the screen.

## Out of scope

- Per-person layers and a true multi-person People mask. Subject selects the
  main person or object, one mask; detecting every person in a group needs a
  different model and a product decision.
- A neighbours-aware sky model. The estimate is colour and position; a
  trained sky model would be a separate download and decision.
- Mask refine brushes for the model masks (add/subtract on Subject,
  Background, Sky). The paint brush still edits a Brush layer.
- Depth range and depth preview.
- Detail and noise (the audit's F5): RAW denoise, capture sharpening and shake
  reduction are separate work.
- A second inpainting path without the optional engine, and GPU tiling for
  very large frames.
- Batch erase across a selection.

## Further notes

- Sky follows the classical colour-plus-position approach that the research
  on sky detection supports; a single blue threshold fails on overcast and
  sunset frames, so brightness and low saturation carry those.
- Erase's stroke conversion keeps the engine protocol unchanged. The engine
  remains AGPL-3.0-only, installed outside this tree, and the app does not
  vendor it.
- LaMa is Apache-2.0. The retouch engine's copy is the reference; no model
  weights enter this repository.
- RapidOne is the reference for the tool set: a mask panel and Remove as a
  brush with LaMa. Its People Mask needs a person model this checkout does
  not install; Subject covers the single-person case until that model is
  chosen. This spec copies behaviour, not code.
