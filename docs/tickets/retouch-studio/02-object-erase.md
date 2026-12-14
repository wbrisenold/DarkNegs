# 02 · Object erase

Status: `ready-for-human`. The code is in the working tree; the owner screen
check is open.

## Outcome

Masks › Repair gains **Erase**, beside Heal and Clone. Paint over an object,
press Erase, and the optional RapidRetouch engine's inpainting model fills the
painted area. The layer stores a preview fill for display and the brush
strokes. Export renders a borderless full-size base, replays the strokes
through the engine, and cuts a full-size patch, so a small erased object stays
sharp at a large size.

Without the engine, Erase says where **Set up Retouch** lives. Heal and Clone
keep working with no install.

## What changed

- Pure stroke conversion: one stroke per painted area, horizontal passes,
  radius 2% of the long edge, capped passes, specks dropped.
- Pure patch cut over the mask's bounds from the engine's returned preview.
- The shared retouch engine client gains `remove`.
- The app holds the engine and the temp preview for the call, then stores the
  patch and the strokes with the mask id.
- `negs_app::erase_export` reruns the strokes at export size: a borderless
  full-size base, the engine `open`/`remove`/`export`, then a full-size patch
  in the export colour space. The single export, batch export and carousel
  export all call it; the live fast-save path is skipped when strokes exist.
- The Repair row adds Erase with a tooltip; the empty state still explains
  what needs a model.

## Acceptance

- One painted object is filled and the fill matches what was around it.
- A small dab (a blemish, a 12 px blob) is still erased; it is not reported as "Nothing painted".
- Two painted objects make two fills and the gap between them is untouched.
- A seventh painted area is named in the status, with the new-mask step that reaches it; a second press on the same mask finds the same six.
- The layer label reads “(repaired)” and the patch survives a photo change
  and return.
- Erase a small object, export at 3000 px or more, and zoom in: the fill is sharp, not an upscaled preview.
- Export with the engine removed from the machine fails with the Retouch setup message; it never falls back to a soft patch in silence.
- Export with a crop, a border and a resize keeps the fill in the same place.
- An empty mask reports “Nothing painted”.
- Without the engine, the alert points to Retouch › Set up Retouch.
- Console: `cargo test -p negs-app erase` in CI (stroke, export and round-trip tests).

## Files

- `crates/negs-app/src/masks.rs`
- `crates/negs-app/src/erase_export.rs`
- `crates/negs-app/src/model/batch.rs`
- `crates/negs-app/src/model.rs`
- `crates/negs-app/src/retouch_engine.rs`
- `app/src/erase.rs`
- `app/src/inspector.rs`
- `app/src/main.rs`
- `app/src/retouch.rs`
