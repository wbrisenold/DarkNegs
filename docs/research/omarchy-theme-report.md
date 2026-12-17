# Omarchy UI theme report

## Scope

This report records the current Omarchy theme slice for Negs’ Linux GPUI app. The evidence screenshot was captured in the isolated Wayland harness, not from the host desktop:

![Negs Omarchy theme in the Wayland harness](/tmp/negs-ui-session-omarchy/out/README-omarchy.png)

## Visual system

Omarchy uses a restrained graphite dark palette intended for a focused Wayland workspace:

| Token | Value | Use |
| --- | --- | --- |
| `bg` | `#111214` | Main canvas and window background |
| `panel` | `#1B1D20` | Inspector and settings surfaces |
| `film` | `#0B0C0E` | Filmstrip and tray |
| `grid` | `#15171A` | Library grid ground |
| `line` | `#303338` | Dividers and section rules |
| `track` | `#555960` | Slider tracks and outlined controls |
| `dim` | `#A0A3A8` | Hints and secondary values |
| `label` | `#D0D1D2` | Control labels |
| `paper` | `#F3EEE4` | Primary text and active values |
| `accent` / `fill` | `#E6A84B` | Focus, selection, and primary actions |
| `warn` | `#FF8B72` | Warnings and errors |
| `blank` | `#24272B` | Undeveloped tiles |

Typography uses the existing plain/system treatment. The visual language is dark, low-chrome, warm-text, and amber-accented rather than macOS-like glossy controls.

## Surfaces shown

The captured Develop view shows the dark application shell, top navigation, left stock/output rail, central image stage, filmstrip, histogram, tab row, and right-side Colour inspector. Active controls use amber borders/fills; secondary controls use graphite separators and muted text. The screenshot also demonstrates the Colour and Skin Shaper sections in the current inspector.

## Current implementation

- `crates/negs-app/src/theme.rs` defines persisted `ThemeName::Omarchy`, parsing, menu title/hint, token values, and shared theme selection.
- `app/src/theme_gpui.rs` maps the shared tokens into GPUI and covers Omarchy in theme construction/cycle tests.
- `app/src/main.rs` exposes Omarchy in the theme actions and View > Theme menu and persists the selected key as `omarchy`.
- Existing shell, inspector, library, export, and masks components consume the shared GPUI theme object; no separate Omarchy-only widget palette was introduced.

## Harness evidence

The UI was launched in the isolated headless Wayland/Sway harness at `1280x800`, with the Omarchy theme selected from `View > Theme`, and a fresh screenshot was saved to `/tmp/negs-ui-session-omarchy/out/README-omarchy.png`. The result was a valid 1280x800 PNG showing the Develop screen and selected Colour inspector.

Representative command:

```sh
export XDG_RUNTIME_DIR=/tmp/negs-ui-session-omarchy/run
/home/ken/.local/bin/hgui start -r 1280x800 -- app/target/release/Negs docs/card.jpg
/home/ken/.local/bin/hgui shot /tmp/negs-ui-session-omarchy/out/README-omarchy.png
```

## Remaining UI work

- Capture and add stable README assets for Library, Masks, Export, and Culling while Omarchy is selected.
- Review contrast and spacing on dense inspector sections at smaller window sizes.
- Apply a final component pass to menus, dialogs, sliders, colour controls, and loading/error states so they share the same surface and focus rules.
- Replace the temporary `/tmp` screenshot reference with a repository README asset when the screenshot set is approved.

## Checks

This report was added without running Cargo builds or tests. The non-Cargo repository check run for this report was `git diff --check`.
