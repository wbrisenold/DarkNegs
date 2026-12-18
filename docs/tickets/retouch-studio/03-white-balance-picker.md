# 03 · White-balance picker

Status: `ready-for-human`. The code is in the working tree; the owner screen
check is open.

## Outcome

Light › RAW balance gains **Pick**, an eyedropper. Press it, click a neutral
part of the photograph, and the pad sets Custom Kelvin and tint so that spot
reads grey. One click, one undo step.

The sample comes from the RAW through the image engine's
`estimate_neutral_white_balance`, not from the film-rendered preview, so the
film and the scan never bias the result.

## What changed

- The shared model sends the picker command with the source path and the
  click fractions, then applies the answer as Custom, Kelvin and tint.
- The click uses the same crop, straighten, rotation and flip inverse as the
  mask brush; it is factored out and reused.
- The pad adds the Pick button; the hint says what to click while it waits.
- A click that cannot give a reliable balance reports the engine's plain
  reason.
- Changing the photograph, or a second press, clears the wait.

## Acceptance

- RAW temperature and tint use CAT16 chromatic adaptation by default on
  scene-linear camera data before film rendering; preview, picker sampling,
  and export use same method.

- A grey card click balances the photograph on it.
- The pad shows Custom with the found Kelvin and tint.
- Undo returns the previous balance in one step.
- A click on a clipped highlight or a saturated object reports a reason and
  keeps the old balance.
- A crop, straighten or quarter turn still samples what was clicked.
- The crosshair shows while the picker waits; the next canvas click pans
  again after the sample.
- A reply that arrives after another photograph opened is dropped, not
  applied to the new photograph.
- Owner: the picker needs the engine, so CI has no reply test; the screen
  check is the acceptance.

## Files

- `crates/negs-app/src/model/wb.rs`
- `app/src/canvas.rs`
- `app/src/inspector.rs`
- `app/src/main.rs`
