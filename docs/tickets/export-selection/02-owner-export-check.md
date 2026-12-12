# 02: Owner export check

Spec: [`docs/specs/export-selection.md`](../../specs/export-selection.md)

**What to build:** Nothing. The owner checks the fix on screen in the built app.

**Blocked by:** 01

**Status:** ready-for-human

- [ ] Select three photographs in the Library grid. Right-click one of them.
      The menu says "Export 3 Photographs…"; the card says "Export 3
      Photographs"; Export writes three files.
- [ ] File › Export with the same selection queues the same three photographs.
- [ ] Middle-click/plain-click one tile without Ctrl: Export takes that one
      photograph, as before.
- [ ] In Develop, a film-strip selection still exports from the strip.
- [ ] Report the count in the card and the number of files written.

**Notes:** The agent does not drive or screenshot the app. Ticket 01 is built and
the focused model test passes; the screen is unverified.
