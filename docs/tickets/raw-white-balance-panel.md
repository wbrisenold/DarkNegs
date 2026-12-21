# RAW White Balance panel redesign

## Status

Implemented. Release build, `./bin/tpl check`, HGUI screen gate, and manual
CR3 interaction checks passed on 2026-12-18. Host CUA verification and
multi-photo selection interaction remain unverified.

## Goal

Build one White Balance panel serving three workflows:

1. Negative scanner: neutral film-base correction, rebate sampling, daylight/tungsten presets, repeatability across a roll.
2. Portrait editor: fast visual correction, skin-safe tint control, clear before/after, no required Kelvin knowledge.
3. Colour-conscious photographer: exact Kelvin/tint values, keyboard entry, small increments, copy/paste WB, reliable reset.

Keep existing RAW white-balance maths and per-photo persistence. Change panel hierarchy, labels, affordances and feedback first.

## Panel

```text
RAW White Balance                              [Reset to As Shot]
[As Shot] [Daylight] [Tungsten] [Flash] [Custom]

[ eyedropper ] Pick neutral

Temperature                         6504 K
Cool ────────────────●──────────── Warm
[-] 1 K   [numeric entry]   [+] 1 K

Tint                                  1.00 Neutral
Magenta ───────────────●────────── Green
[-] 0.01  [numeric entry]   [+] 0.01

[Daylight] [Tungsten] [Flash] [Custom]

[Large WB pad]
Neutral crosshair
COOL / WARM
MAGENTA / GREEN

[Copy WB] [Paste WB] [Apply to selected]

Before film · affects RAW decode
Updating RAW preview…
```

## Required behavior

- `As Shot` remains explicit active mode.
- Manual pad, slider or numeric changes switch mode to `Custom`.
- `Reset to As Shot` restores camera RAW balance, not generic zero values.
- `Pick neutral` samples a neutral area and updates Kelvin/tint.
- Picker shows crosshair/cursor state and persistent instruction.
- Picker warns against clipped highlights.
- Failed sample leaves previous values unchanged and explains failure.
- Successful sample confirms balance applied.
- Daylight, Tungsten and Flash presets remain one-click actions.
- Kelvin accepts keyboard entry and small increments.
- Tint accepts keyboard entry and small increments.
- Copy/paste transfers complete WB state, including mode, temperature and tint.
- `Apply to selected` copies WB state across selected photos.
- All values persist per photo through navigation and reopen.
- Preview shows `Updating RAW…` while new decode is pending.
- Preview state never presents old balance as settled after a new edit.
- Panel is RAW-only; non-RAW state explains why controls are unavailable.

## Terminology

- Header: `RAW White Balance`.
- Existing `RAW balance · before film` becomes helper text: `Before film · affects RAW decode`.
- Reset label must say `Reset to As Shot`.
- Display tint with user-facing direction and exact stored value. Preserve project multiplier semantics internally (`1.00` neutral).
- Use `Cool / Warm` and `Magenta / Green` labels consistently with actual control direction.

## Acceptance criteria

- Negative scanner can pick rebate/neutral, choose Daylight/Tungsten, copy WB across a roll, and reopen without loss.
- Portrait editor can correct image using pad and before/after without understanding Kelvin.
- Colour-conscious photographer can type exact Kelvin/tint values, use keyboard increments, copy/paste, and reset to As Shot.
- WB edits remain isolated per photo.
- Existing RAW decode and export behavior remains unchanged.
- Focused persistence tests cover mode, temperature, tint, copy/paste and multi-photo apply.
- Headless harness test uses real CR3 from `~/Pictures/PIC Imports`, captures panel states, picker state, updating state and reopened values.
- Fresh README-quality screenshot captured only if panel becomes visible UI.

## Design direction

Use conventional mode/value structure as foundation, retain DarkNegs pad as signature interaction, and use neutral-picker guidance from Lightroom/Capture One patterns. Keep panel compact enough for existing GPUI inspector width. Avoid adding a separate user mode system.

## Research references

- RawTherapee: presets, temperature, tint, spot WB and auto WB: <https://rawpedia.pixls.us/getting_started/>
- Photo Room: folding White Balance section with wheel/sliders: <https://github.com/Hiemenz/photo-room>
- Capture One: neutral picker and White Balance overview: <https://support.captureone.com/hc/en-us/articles/360002595838-The-White-Balance-tool-overview>
- darktable White Balance module: <https://docs.darktable.org/usermanual/4.6/en/module-reference/processing-modules/white-balance/>

## Out of scope

- New WB math or RAW decoder.
- New colour-management model.
- Automatic AI white balance.
- Replacing existing sidecar shape.

## Implementation and verification

- Added CAT16 for manual values, presets, neutral picking, paste and selected-photo apply.
- Replaced duplicate schema WB controls with compact RAW panel: presets, neutral picker,
  Kelvin/tint entry and increments, two-axis pad, reset, copy/paste and selected apply.
- RGB inputs show why WB controls are unavailable.
- Real CR3: `~/Pictures/PIC Imports/0K8A8982.CR3`, opened through isolated HGUI with
  fresh profile. As Shot, Daylight, Tungsten, Flash, exact Kelvin/tint entry, keyboard
  increment, pad drag, CAT16 sidecar value, picker sample, copy/paste, reset and sidecar
  restoration after relaunch passed.
- `./bin/tpl build`: passed; runtime freshness, launcher contract and stale-process gates passed.
- `./bin/tpl check`: 30/30 passed, including preview, export and edit-persistence contracts.
- `./bin/tpl ui-check`: isolated Sway startup screenshot passed.
- Manual host UI test skipped to preserve existing user-owned Negs window. Multi-photo
  apply button stayed disabled because isolated test catalog had one photograph.
- README screenshot uses repository fixture `docs/card.jpg`, not user RAW. Full RAW panel
  screenshot remains in `/var/tmp/negs-wb-ui-final/out/reopened-settled.png`.
