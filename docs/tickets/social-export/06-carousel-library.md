# 06: Carousel project library

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** The Carousel library lists saved projects with a cover,
name and last change. It supports two-level folders, create, open, rename,
duplicate, move and delete. A new project can start from the current Library
selection in order. An empty library shows the create action and nothing else.

**Blocked by:** 02, 04

**Status:** ready-for-agent

- [ ] The Carousel library opens inside the Export workspace and lists projects
      with cover, name, folder and last change.
- [ ] Two-level folders such as `Client/Account` display and filter correctly.
      A project moves between folders without losing its Slides or assets.
- [ ] Create from a Library selection makes one Slide per selected photograph
      in selection order, using the default Post project format.
- [ ] Rename, duplicate, move and delete work. Duplicate has new IDs and copied
      assets; delete asks before removing the project folder.
- [ ] Empty state shows "Add photos" or an equivalent single create action.
      The library generates and refreshes `preview.png` after a project save or
      a cover change; a missing cover falls back to the first Slide thumbnail.
- [ ] Model tests cover ordering, folders, operations and duplicate. The agent
      opens the library in isolated headless Sway and confirms the surfaces.
