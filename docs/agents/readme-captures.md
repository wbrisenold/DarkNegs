# README captures

The fork README shows each fork-specific control on a repository sample
photograph. This file is the capture procedure and the manifest rule; the
frozen output lives in `docs/readme/`.

## Manifest

`docs/readme/captures.tsv` has one tab-separated row per linked capture:

```
image	sample_photo	anchors	captured_sha	note
```

- `image` — file name under `docs/readme/`. Every WebP a document links needs a
  row, and every row must be linked.
- `sample_photo` — a photograph from `web/sample/`, or `-` when the capture
  shows no photograph at all. A private library photo cannot be declared here,
  so a capture of one fails the check.
- `anchors` — `|`-separated labels the capture claims to show, exactly as the
  app spells them (`AgX · Negs Fit`, `GLOBAL RESET DEFAULTS`). Each must still
  exist in `macos/Sources/NegsApp`; when a label is renamed or a control is
  removed, the check fails instead of the README quietly showing a label the
  app no longer has.
- `captured_sha` — the commit that contains the capture, which is
  `git log -1 --format=%h -- <image>`. Validated only when the clone is not
  shallow.
- `note` — what the capture proves, or what it explicitly does not.

`python3 scripts/check_readme_screenshots.py` validates all of it, and the
pre-push gate runs it.

## Capturing

1. Build and open the canonical app with `rtk scripts/run_cached_debug_app.sh`,
   and confirm it reports the expected source SHA and
   `dist/negs-macos/Negs.app`.
2. Open the sample photograph by path:
   `open -a "$PWD/dist/negs-macos/Negs.app" "$PWD/web/sample/DSC_6008.dng"`.
   The film-strip and tray thumbnails are not in the accessibility tree, so
   clicking them through the driver does not work; opening by path does.
3. Set the control state the capture is meant to show, then capture the window
   only (no menu bar, no desktop).
4. Downscale to about 1200 px wide and save as WebP in `docs/readme/`. A full
   retina grab left un-downscaled is over 1 MB and slows the README.
5. Add the row to `docs/readme/captures.tsv`, then run the check.

### CUA Driver gotchas

- `cua-driver serve` dies with the shell that started it, so serve and the
  capture calls must run in the same command.
- `element_token` values are scoped to one snapshot session; pass the same
  session name to the snapshot and the click, or re-read the window after each
  act (`since:"latest"` returns only the diff).
- Capture the window with `get_window_state` for that pid and window id. It
  returns the accessibility tree plus the screenshot; ask for the screenshot
  only when the tree is not needed.

## What the captures must not claim

A capture proves the control exists and what it looks like; it does not prove
the operation succeeded. When a sample image makes a feature fail (Vision
returns no mask, auto straighten finds no lines), keep the capture and say so
in the README text and in the manifest `note`.
