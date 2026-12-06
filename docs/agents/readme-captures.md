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
  app spells them (`AgX · Blender Base`, `GLOBAL RESET DEFAULTS`). Each must still
  exist in `macos/Sources/NegsApp`; when a label is renamed or a control is
  removed, the check fails instead of the README quietly showing a label the
  app no longer has.
- `captured_sha` — the commit that contains the capture, which is
  `git log -1 --format=%h -- <image>`. Validated only when the clone is not
  shallow.
- `note` — what the capture proves, or what it explicitly does not.

`python3 scripts/check_readme_screenshots.py` validates all of it, and the
pre-push gate runs it.

## Capture tooling

The owner captures; an agent does not drive the app. For a window-only grab with a
consistent frame, any of these is suitable:

| Tool | Licence | Note |
| --- | --- | --- |
| [Clip](https://github.com/chengffei/clip) | GPL-3.0 | Window-pixel selection, annotation, scroll stitching; macOS 14+ |
| [Capso](https://github.com/lzhgus/Capso) | MIT | CleanShot-style HUD and window capture; macOS 15+ |
| [QuickShot](https://github.com/cclank/quickshot) | GPL-3.0 | Hover-to-capture, background/padding framing; macOS 12+ |
| [Shotate](https://github.com/baney75/shotate) | MIT | Minimal annotator; macOS 13+ |

Without a tool: `screencapture -o -l <window-id> shot.png` captures the window
with no desktop and no shadow; `sips --resampleWidth 1200` and `cwebp -q 82`
produce the WebP the README links. Keep every capture at the same width so the
page reads as one set.

## Capturing (the user's)

1. Push `main`, then run `rtk scripts/open_ci_app.sh`; it downloads and opens
   the CI-built app and prints the source SHA and downloaded app path.
2. Ask the user to open the sample photograph, set the control state the
   capture shows, and screenshot the window only: no menu bar, no desktop.
3. Ask them to downscale to about 1200 px wide and save WebP in `docs/readme/`
   (a full retina grab is over 1 MB and slows the README).
4. Add the row to `docs/readme/captures.tsv` and run
   `python3 scripts/check_readme_screenshots.py`.

An agent does not drive the app or take the screenshot (see `AGENTS.md`); a
capture the user did not supply stays missing and is reported as such.

## What the captures must not claim

A capture proves the control exists and what it looks like; it does not prove
the operation succeeded. When a sample image makes a feature fail (Vision
returns no mask, auto straighten finds no lines), keep the capture and say so
in the README text and in the manifest `note`.
