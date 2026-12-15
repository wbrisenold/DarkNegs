# 02: Jump to a step

Spec: [`docs/specs/edit-history.md`](../../specs/edit-history.md)

**What to build:** A click on a History line travels the photograph to that
state. The jump uses the same undo and redo the Edit menu uses, repeatedly,
until the current index reaches the target. A jump stops when a step cannot run
or would cross a mark or a trash move. The panel stays open, so a photographer
can scrub between looks.

**Blocked by:** 01

**Status:** ready-for-human (code complete; the owner screen check is open)

- [x] A click on an earlier step undoes to it; a click on a dimmed step redoes to
      it; a click on Original returns to the state before the first edit.
- [x] Travel stops at a blocked step (a crop in progress) and reports that it
      did not arrive.
- [x] Travel refuses before a mark or a trash move.
- [x] A jump moves the current marker and the canvas state together; a later
      edit clears the dimmed steps, as the undo stack already does.
- [x] The model test covers the list, a jump back, a jump forward, Original and
      a target past the end of the stack.
- [ ] The owner clicks two steps and confirms the canvas and the marker agree.
      (Unrun: the agent does not drive the app.)

**Notes:** The jump replays the steps through Undo and Redo; renders coalesce,
so the canvas settles on the target. Undo and Redo shortcuts are unchanged.
