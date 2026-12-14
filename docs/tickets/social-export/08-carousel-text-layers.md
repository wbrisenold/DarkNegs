# 08: Text layers and fonts

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Add text layers with the Carouselbot typography controls:
font, weight, size in design pixels, colour, alignment, rotation and opacity.
Support plain, outline and boxed text, with full or per-line box backgrounds.
Add bundled TikTok Sans, imported font files and system font references. The
same shaper lays out preview and export at 1080 design width.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] A text layer stores all fields in the project model and round-trips.
      New text appears on the selected Slide and can be moved, resized and
      rotated.
- [ ] Font, weight, size, colour, alignment, rotation and opacity affect the
      exact preview and the renderer output.
- [ ] Plain, outline and boxed styles work. Boxed text supports line boxes and
      a full text box, with background colour, line height and letter spacing.
- [ ] TikTok Sans is always available. An imported font is copied into the
      project and reopens. A system family is a reference; a missing family says
      "Font missing" and blocks export.
- [ ] One shaper (`rustybuzz` shaping, `ab_glyph` outlines) lays out 1080 and
      preview, so a line breaks at the same word at both.
- [ ] Tests cover styles, line breaking, rotation, missing font and project
      round trip. The owner checks the text on screen.
