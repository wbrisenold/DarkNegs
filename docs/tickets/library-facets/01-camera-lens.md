# 01: Camera and lens facets

Spec: [`docs/specs/library-facets.md`](../../specs/library-facets.md)

**What to build:** A Gear section in the Library sidebar, under Albums. It lists
the cameras the analysis found, then the lenses, each with a count. Five rows
show until "Show all" is chosen. A click narrows the sheet to that camera or
lens; a second click clears it. The existing chip row names the active filter.
Frames with no camera name group under "Unknown camera". The Photos page stays
open; the Statistics page is unchanged.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human (code complete; the owner screen check is open)

- [x] The Library returns camera and lens facets with counts, ordered by count
      then name, and the unknown-camera group last.
- [x] Counts follow the album, folder and search, and do not fall to zero when a
      facet is active.
- [x] A camera setter and a lens setter change one filter and leave the other,
      the day range, the album, the folder, the set and the search alone.
- [x] The sidebar draws the rows, the active fill, the five-row limit and the
      "Show all" control.
- [x] A row click or a chip removal updates the sheet without a page change.
- [x] The Library test covers counts, order, unknown camera and independent
      filters.
- [ ] The owner opens the Library and confirms the rows, counts and narrowing.
      (Unrun: the agent does not drive the app.)

**Notes:** No new cache or catalog. The analysis cache is the only source.
