# 10: Editor tools and safe areas

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Add undo/redo for 200 steps, layer copy and paste, keyboard
shortcuts, canvas zoom from 0.2 to 3, and the TikTok/Story safe-area preview.
The safe area draws on the preview only and never appears in the exported
bitmap. The editor state owns history and the layer clipboard.

**Blocked by:** 08, 09

**Status:** ready-for-agent

- [ ] Undo and redo cover project edits, layers, text, format and crop
      hand-off, with a 200-step bound. They do not lose the selected Slide.
- [ ] Copy and paste layers within and between Slides. Pasted IDs are new.
- [ ] Keyboard shortcuts cover save, undo, redo, copy, paste, delete, slide
      navigation and export; the help surface lists them.
- [ ] Canvas zoom is 0.2–3× and moves the displayed bitmap only. The exported
      pixels and the 1080 render do not change.
- [ ] Story and TikTok show the safe-area overlay. It is not in the rendered
      bitmap or any exported file.
- [ ] Tests cover history bounds, clipboard IDs, zoom geometry and safe-area
      exclusion. Isolated headless Sway checks the screen and the shortcut help.
