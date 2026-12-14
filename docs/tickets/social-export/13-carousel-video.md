# 13: Video slides

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Add phase 2 video Slides with preview, playback, scrub and
MP4 export with audio. Choose a local Linux media backend, not a webview.
Prefer pure-Rust decoders and encoders; use FFmpeg or GStreamer as a system
library only if codec coverage is insufficient. Record the licence, packaging
and install check.

**Blocked by:** 11

**Status:** ready-for-agent

- [ ] The video ticket records the backend decision, licence, package
      dependency and missing-backend check before implementation.
- [ ] A Video source stores path and duration. It appears on the rail and in
      the editor with a poster frame.
- [ ] Preview, playback and scrub work in the canvas. The still preview and the
      video frame use the same 1080 layout.
- [ ] Export writes `01-...mp4` in slide order with H.264 video and AAC audio.
      A looping clip follows the Carouselbot behaviour.
- [ ] A missing backend refuses with "Video support is not installed." A broken
      file names the file and keeps finished Slides.
- [ ] Tests cover duration, order, missing backend, broken file and output
      container. The owner plays and exports a real clip.
- [ ] The still-photo Carousel works if this backend is absent.
