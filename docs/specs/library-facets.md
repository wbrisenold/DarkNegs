# Library facets

Status: implemented in the working tree. The isolated Sway screen check is the
remaining acceptance. Audit finding: F2 in
[the competitive audit](../audits/2026-12-12-competitive-audit.md). Tickets:
[`docs/tickets/library-facets/`](../tickets/library-facets/README.md).

## Problem Statement

The Library can narrow by album, set, cull verdict, search and folder. It can
also narrow by camera, lens and capture day, but only from the Statistics page:
a click on a gear row sends the photographer to the sheet with that scope
applied. The Photos sidebar has no such rows.

So the common question "show me this camera" or "show me this lens" or "show me
this year" costs a trip to another page. Lightroom Classic keeps camera, lens
and date facets beside the grid. darktable's collect module does the same.
RapidRAW sorts by capture date and filters by rating, flag and type, but does
not offer camera or lens facets either, so this is a chance to pass it.

The model already filters by camera, lens and capture day, and already exposes
chips for them. Only the always-on sidebar surface is missing.

## Solution

Add a **Gear** section and a **Date** section to the Library sidebar:

- **Gear** lists the cameras in the library, then the lenses, each with a
  count. Rows show five at a time, with "Show all N" and "Show less" controls.
- **Date** lists the capture years, each with a count, and the same controls.
- Clicking a row filters the sheet to that value. Clicking the active row again
  clears the filter.
- The active rows use the same raised fill as the other sidebar rows. The
  existing chip row also names the filter, and its chip removes it.
- The section header has a **Clear** action that removes the camera, lens, day
  and other Statistics scopes but keeps the album, folder, set and search.

The counts come from frames the culling analysis has measured. A frame with no
analysis contributes to no gear or date row; a section with nothing to show
says that analysis is needed.

## User Stories

1. As a photographer, I want camera rows in the Photos sidebar, so that I can narrow by body without leaving the grid.
2. As a photographer, I want lens rows in the Photos sidebar, so that I can see what one lens produced.
3. As a photographer, I want a count on every gear row, so that I can judge the filter before I apply it.
4. As a photographer, I want capture-year rows, so that I can jump to an older shoot.
5. As a photographer, I want the active row to look selected, so that the state of the sheet is visible without reading chips.
6. As a photographer, I want a second click on the active row to clear it, so that a filter is one gesture to remove.
7. As a photographer, I want a Clear action on the section, so that several facets go away together.
8. As a photographer, I want Clear to keep my album, folder, set and search, so that it is safe to use.
9. As a photographer, I want the chip row to name the camera, lens or year I chose, so that I can remove it there too.
10. As a photographer, I want the sheet to update immediately, so that the grid and the counts stay in step.
11. As a photographer, I want the existing camera filter to keep working from Statistics, so that the two entry points mean the same thing.
12. As a photographer, I want rows to show five values at a time, so that the sidebar does not become a wall.
13. As a photographer, I want a "Show all" control, so that a large collection stays reachable.
14. As a photographer, I want the expanded state to stay while I browse, so that it does not collapse on every click.
15. As a photographer, I want the sidebar to scroll when the new sections do not fit, so that the footer stays reachable.
16. As a photographer, I want an empty library to show a short note instead of empty headings, so that I know analysis is needed.
17. As a photographer, I want frames with an unknown camera grouped under "Unknown camera", so that they are not lost.
18. As a photographer, I want a frame without an EXIF capture day to take its year from the capture time or the file date, so that applying a year never shows an uncounted frame.
19. As a keyboard user, I want the existing shortcuts and search to keep working, so that facets add no modal state.
20. As a maintainer, I want counts and filters in the Library crate, so that the UI only draws rows.
21. As a maintainer, I want the camera, lens and day filters to be independent setters, so that setting one never clears the others.
22. As a maintainer, I want no second catalog or index, so that the analysis cache and sidecars stay the only stores.
23. As a maintainer, I want tests for counts, ordering, unknown-camera grouping and clear behaviour, so that the rules do not depend on the screen.
24. As a maintainer, I want the Statistics page to keep its own scope behaviour, so that this change does not regress it.

## Implementation Decisions

- **Reuse the analysis cache.** Counts and names come from the analysis the
  cull pipeline already stores, keyed by source path. Nothing new is cached.
- **Reuse the existing filters.** The Library already filters by camera, lens
  and day and shows chips for them. Add setters that change one filter and
  leave the rest alone; the Statistics `apply_scope` path stays unchanged.
- **Count basis.** A facet counts frames that pass the album, folder and search
  narrowing, whatever the camera, lens or day filter is. Counts therefore do
  not jump to zero when a facet is active, and the row stays clickable.
- **Ordering.** Count descending, then name ascending. Unknown camera sorts
  last. Years sort newest first.
- **Year boundaries.** A capture year is a half-open day range from 1 January
  to 1 January of the next year, using the existing day-number helper. The
  title is the four-digit year. The year comes from the sheet's `day_of` rule:
  EXIF day, else capture time, else file date, so the count and the filter
  cannot disagree.
- **Row model.** The Library crate returns plain facet rows: a label, a count,
  a filter value and, for years, the day range. The app draws them.
- **Empty state.** No analysed frames in the current narrowing shows one short
  note. The section is not hidden.
- **No new persistence.** Expanded state is view state, like the Statistics
  cards' existing "show all" flags.

## Testing Decisions

- Tests at the Library seam: counts, count order, the active filter surviving a
  second setter, the clear action clearing only facets, year boundaries, and
  the unknown-camera group.
- Tests run without a filesystem: the model takes analyses directly, as the
  existing browse tests do.
- The GPUI rows compile but are not unit-tested; isolated headless Sway checks the screen.

## Out of Scope

- Tag and keyword facets. The sidecar carries tags, but there is no tag editor
  yet; that is a separate spec.
- Date ranges finer than a year, or a calendar picker in the sidebar.
- Facet counts that respect the other active facets (OR/AND facet logic).
- Remembering expanded sections across launches.
- Changes to the Statistics page or its scope rules.

## Further Notes

- The model already has the filters. This spec is mostly a surface and count
  job; that is why it fits a cycle beside edit history.
- A later tag facet should use the same row model and count rules, so keep the
  facet type generic enough to add a label without a second widget.
