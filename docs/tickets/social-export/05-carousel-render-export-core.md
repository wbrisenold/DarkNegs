# 05: One-crop renderer and export core

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Add the one-crop composition and the exact social renderer.
A Photo's one saved crop is fitted whole into the Slide. A same-shape crop
fills; another shape is centred with the slide background. The renderer returns
RGBA8 at 1080 design width. `SocialSession` owns the project, selected Slide,
development queue, cache and cancel token. Add the file names, captions and
single/all export core without the editor UI.

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] A 3:2 crop in a 4:5 Slide is centred with the chosen background; a 4:5
      crop fills a 4:5 Slide. Changing Slide format never changes the crop or
      adds a second crop field.
- [ ] The renderer returns RGBA8 at 1080 design width. A preview is that exact
      bitmap downscaled with Lanczos; no second layout runs at preview size.
- [ ] `SocialSession` develops with current `.negs` edits and Photo crop, caches
      per Slide, waits for a pending brightness match and can be cancelled. The
      selected Slide and neighbours are full size; the rest are bounded 270 px
      thumbnails.
- [ ] Export names use the exact pattern `01-<project>-<slide>.png` (JPEG/TIFF
      use the same stem), slide order, at least two digits, `a-z0-9-` and 40
      characters. A re-export replaces its own canonical file, not a `-2` copy,
      and removes stale higher numbers and old `-2` copies with the same prefix.
      `captions.txt` has one block per post on the cover number.
- [ ] PNG, JPEG and TIFF use the existing encoders and choices. Files write to a
      temporary name and rename. Unit tests cover fit, format pixels, bitmap
      equality, names, captions, stale removal and cancel.
- [ ] No editor UI is required in this ticket; the core is test-visible.
