# 11: Carousel export run

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Wire the export bar and run to the existing Choices,
preflight, batch journal and progress model. The user chooses Folder, Format
and Export; More opens quality, colour space, bit depth and existing-file
policy. The set writes in slide order, including captions, stale-number
cleanup, single-slide export and per-slide status.

**Blocked by:** 07, 10

**Status:** ready-for-agent

- [ ] The export bar shows Folder, Format and Export; More exposes quality,
      colour space, bit depth and existing-file policy. Defaults are PNG, 1080
      wide, sRGB, no location metadata and Keep both.
- [ ] The Carousel uses `Choices` and `batch::Options`; it does not add a second
      choices struct. Photos keeps all its controls.
- [ ] Preflight runs on every source photo (looks and masks) before the run.
      Missing photo, missing image asset, missing font, no Slides, save/export
      running and unwritable folder refuse with the stated messages.
- [ ] The run uses the core naming, caption and stale-file contract from ticket
      05; it does not reimplement it. It writes one folder in slide order and
      writes `captions.txt`. A crop-shape mismatch warns but exports with the
      background.
- [ ] Progress, seconds, failure reason, final count, cancel (finish current
      slide) and "Show in Files" use the existing journal/progress model.
- [ ] Single-slide export and all-slide export both work. PNG, JPEG and TIFF use
      the existing encoders; a smaller source upscales with Lanczos.
- [ ] Model tests cover names, order, captions, stale files, refusals, cancel
      and single export. The owner exports a real set and compares preview to
      files.
