# 07: Carousel editor shell

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Open a project in the Carouselbot three-pane editor:
numbered slide rail, exact preview canvas and inspector. Add the five-step
guide, Format/Photo/Text/Layers/Post sections, empty state and export bar
stub. Add photos from the Library or a file dialog, add a solid Slide, select
and reorder Slides, choose the format and open the one crop. Layers are added
in later tickets.

**Blocked by:** 02, 05, 06

**Status:** ready-for-agent

- [ ] The editor shows the rail, canvas and inspector in the existing darkroom
      style; one inspector section is open at a time.
- [ ] The guide names Photos, Format, Crop, Text and Export and points to the
      next action without hiding controls.
- [ ] A project opens at its saved selection or the first Slide. The rail is
      numbered and drag-reorder changes export order.
- [ ] Add from Library selection or file dialog; add a solid Slide. A new Photo
      Slide uses the project format.
- [ ] The canvas shows the 1080 render downscaled exactly. A different crop
      shape shows the chosen background and a warning, not a refusal.
- [ ] Format and Photo sections change project/slide format and open the existing
      crop tool with the slide ratio selected. The Social group offers Cover,
      Post, Square, Portrait, Story, TikTok, Pin, Landscape and Link; each sets
      the existing Custom ratio. The confirmation states that the photo crop
      changes in Develop and every export.
- [ ] The Post section edits the one Carousel caption. It is separate from
      Slide text and round-trips in the project.
- [ ] The Format section edits the Slide background colour; the preview and
      export show it, and the project round-trips it.
- [ ] Export bar shows Folder, Format and Export; More is present but wired in
      ticket 11. Empty project shows only the add action.
- [ ] App/model tests cover selection, reorder, format override, crop hand-off
      and empty state; `./bin/tpl build` and `./bin/tpl check` pass.
