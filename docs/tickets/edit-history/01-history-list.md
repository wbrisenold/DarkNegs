# 01: History list in the canvas capsule

Spec: [`docs/specs/edit-history.md`](../../specs/edit-history.md)

**What to build:** A History control in the Develop canvas capsule, beside
Format, Compare and Frame. It opens a named list of the open photograph's edit
steps, with Original first, the state on screen marked in the accent colour and
undone steps dimmed below it. Escape and a click outside close it. The list
reads the existing undo stack; it records nothing.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human (code complete; the owner screen check is open)

- [x] The capsule has a History control with the same shape and help text as the
      other controls; the existing three are unchanged when History is closed.
- [x] The list is Original, then the undo stack's action names oldest first,
      then the redo stack's names nearest first.
- [x] The current state has the accent colour and the raised fill; done steps use
      paper; undone steps use dim.
- [x] The list scrolls inside a fixed-height panel, so every step is reachable.
- [x] Escape and a click on the canvas close the list, as the other capsule
      popovers close.
- [x] No sidecar field, export or engine call changes. The list is a read of the
      undo stack.
- [ ] The owner opens the app, makes three edits and confirms the names, the
      current marker and the scroll. (Unrun: the agent does not drive the app.)

**Notes:** The model projection and its test live in the shared crate. The
local build confirms compilation only.
