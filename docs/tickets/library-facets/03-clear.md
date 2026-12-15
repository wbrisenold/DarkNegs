# 03: Clear facets

Spec: [`docs/specs/library-facets.md`](../../specs/library-facets.md)

**What to build:** A Clear action on the Gear header, shown only while a facet
is active. It removes the camera, lens and year filters, together with the
Statistics scope, and keeps the album, folder, set and search. The chip row
loses those chips in the same move.

**Blocked by:** 01, 02

**Status:** ready-for-human (code complete; the owner screen check is open)

- [x] Clear removes camera, lens and day filters and leaves the set, folder and
      search.
- [x] The action appears only when a scope is active.
- [x] The chip row and the sheet agree after the clear.
- [x] The Library test covers the clear leaving the folder and search in place.
- [ ] The owner applies two facets, clicks Clear and confirms the sheet and the
      chips. (Unrun: the agent does not drive the app.)

**Notes:** This reuses the existing Statistics scope clear; it adds no second
filter store.
