# 04: Carousel formats, model and store

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Add the Carousel core types. `SlideFormat` is the one app
table with exact pixels, Custom bounds and "Use photo shape". A Carousel
project has schema 1, ordered Slides, Photo/Solid sources, layers, assets and
fonts. The project store writes atomically with a backup, debounces saves and
increases revision. Duplicate gives new IDs and copies assets. The legacy
`SocialCanvas` stays for the engine only.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] The format table returns exact pixels for Cover, Post, Square, Portrait,
      Story, TikTok, Pin, Landscape, Link and Custom. Custom height is 180–3840
      at 1080 wide.
- [ ] A project round-trips through schema 1 with name, folder, timestamps,
      revision, format, caption and ordered Slides. A Slide can override the
      project format and stores its background colour.
- [ ] The store writes `project.json.tmp`, copies the old file to
      `project.json.bak`, then renames. A corrupt main file loads the backup and
      reports it.
- [ ] Saves happen after a 400 ms debounce and on quit; revision increases.
      Assets are content-addressed; duplicate makes new IDs and copies assets.
- [ ] A Photo source stores path, size and modified time and never copies the
      photograph. A Solid source has a colour. A Video source is the phase 2
      type only.
- [ ] A new project starts at Post. A new Photo Slide uses the project format;
      "Use photo shape" writes Custom from the source ratio. A Slide override
      never changes the Photo crop.
- [ ] `SlideFormat` and `SocialCanvas` agree on 1:1, 4:5 and 9:16; the app does
      not call `SocialCanvas`. Unit tests cover formats, default Post, Use photo
      shape, store round trip, backup, duplicate and corrupt recovery.
