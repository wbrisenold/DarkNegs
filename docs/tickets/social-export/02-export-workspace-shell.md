# 02: Export workspace shell

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** The Export command opens one full-window **Export
workspace** with a Photos/Carousel switch. Photos is the default when a
photograph is open. Carousel shows its empty placeholder until the editor
ticket. The workspace model owns the active mode and the return surface. A
Library selection can open Photos for a batch or a new Carousel.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Export opens the full-window workspace, not the old card and not a second
      window.
- [ ] Photos is selected when a photograph is open and no Carousel is active.
      The switch changes mode without losing the selected photograph or
      Library selection.
- [ ] Closing the workspace returns to Develop or Library with edits intact.
      The last mode is restored on the next open in the same session.
- [ ] A Library selection offers Photos batch and new Carousel at the point of
      entry; the Carousel entry opens the placeholder.
- [ ] The shell uses the existing darkroom theme, keyboard focus and close
      behaviour. The old card still works only as the temporary Photos body.
- [ ] App tests cover mode selection, return surface and selection hand-off;
      `./bin/tpl build` and `./bin/tpl check` pass.
