# 03: Make the loading frame honest

Spec: [`docs/specs/preview-develop-speed.md`](../../specs/preview-develop-speed.md)

**What to build:** Stop showing the camera's embedded JPEG as the editor's RAW
frame while the develop runs. Take the loading frame from the same FlashRaw
develop that feeds the film, or name the frame as a camera preview, so the
photographer never judges a rendering the app will not export.

**Blocked by:** 01

**Status:** ready-for-human

- [x] Opening a RAW no longer presents the embedded JPEG as the photograph. The
      loading frame is a FlashRaw develop at the preview scale, or the screen
      states that the frame is the camera preview.
- [x] Original and the developed preview keep one source: the FlashRaw linear
      frame. The film engine is not fed the embedded JPEG.
- [ ] The canvas lays out without a jump when the first developed frame lands.
      The half-size first frame keeps the wait short.
- [x] Grid, strip and cull thumbnails keep using the embedded preview; they are
      not the editor frame.
- [x] `./bin/tpl build` and `./bin/tpl check` pass. Closing the ticket needs the
      owner's screen check; the agent does not drive or screenshot the app.

**Notes:** The loading placeholder comes from `thumbnail::placeholder`, which
reads the embedded JPEG. The badge says "Camera preview" while it is up. The
first developed frame fades over it in 180 ms. The idle `warm_film` helper
request runs 1.5 s after start when no photograph is open. The Original view
decodes FlashRaw again and applies no film, unless Settings › Original reference
is Camera JPEG; then Original is the same rendering as the placeholder. The film
render uses the FlashRaw decode. See the spec's "The three frames" table.
