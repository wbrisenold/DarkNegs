# 12: Project assets and relink

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Complete the project asset library and recovery paths.
Assets are content-addressed and reusable across Slides. Duplicate copies
assets safely. A missing photo shows Relink and blocks export until the current
file is chosen. Moving a project folder does not break its assets or fonts.

**Blocked by:** 06, 11

**Status:** ready-for-agent

- [ ] The project asset library lists images and fonts, adds an asset once, and
      reuses it across Slides.
- [ ] Duplicate copies assets and fonts, gives new project/Slide IDs and leaves
      the original untouched.
- [ ] A missing Photo source shows Relink with its file name. Choosing a
      replacement updates path, size and modified time; export then uses the
      current `.negs` edits and Photo crop.
- [ ] A missing imported font blocks export with "Font missing"; a missing
      system family says so. A moved project folder still finds relative assets.
- [ ] Tests cover content-addressed reuse, duplicate isolation, relink, missing
      font and moved project. The owner relinks a real missing file.
