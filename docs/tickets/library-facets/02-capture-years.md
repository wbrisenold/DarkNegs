# 02: Capture-year facets

Spec: [`docs/specs/library-facets.md`](../../specs/library-facets.md)

**What to build:** A Date section in the Library sidebar, under Gear. It lists
the capture years the analysed frames record, newest first, each with a count.
A click narrows the sheet to that year through the existing day filter; a second
click clears it. Five rows show until "Show all" is chosen. The year uses the
sheet's day rule: EXIF capture day, else capture time, else file date.

**Blocked by:** 01

**Status:** ready-for-human (code complete; the owner screen check is open)

- [x] The Library returns year facets with counts and half-open day ranges from
      1 January to 1 January of the next year.
- [x] Years sort newest first, and every counted frame appears when its year
      is applied.
- [x] The day setter changes only the day filter.
- [x] The sidebar draws the rows and the "Show all" control with the same style
      as the gear rows.
- [x] The Library test covers the two years, their order and the day boundaries.
- [ ] The owner opens the Library and confirms the year rows and the narrowing.
      (Unrun: the agent does not drive the app.)

**Notes:** The year reads the same day the sheet filters by; there is one day
rule, not two.
