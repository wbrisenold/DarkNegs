# 09: Image layers

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Add image layers as project assets. A layer has a frame,
crop, rotation, opacity and z-order. The user can move, resize, crop, rotate and
reorder it on the Slide. The layer keeps its own frame; it is not the developed
photograph, so it does not use the one Photo crop.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] Add an image from the project asset library or a file. PNG, JPEG, WebP,
      GIF, SVG and AVIF load where the local decoder supports them; an
      unsupported format says so.
- [ ] The layer stores asset id, x, y, width, height, rotation, opacity, z-order
      and an asset crop rectangle; the project round-trips.
- [ ] Move, resize, crop, rotate and z-order work in the canvas and change the
      exact renderer output.
- [ ] Clipping, opacity and ordering match the reference geometry. A layer crop
      never changes the Photo crop.
- [ ] A missing asset shows a relink state and blocks export with the file name.
- [ ] Tests cover asset round trip, frame geometry, crop, z-order, opacity,
      clipping and missing asset. The owner checks the layers on screen.
