# Edit history

Status: implemented in the working tree. The isolated Sway screen check is the
remaining acceptance. Audit finding: F1 in
[the competitive audit](../audits/2026-12-12-competitive-audit.md). Tickets:
[`docs/tickets/edit-history/`](../tickets/edit-history/README.md).

## Problem Statement

A photographer tries a look, then another, then wants the third one back. Today
the only way is Undo and Redo with the keyboard or the Edit menu. Nothing shows
what the steps were. There is no current marker and no way to jump five steps
back in one click.

RapidRAW, Lightroom Classic and darktable all show a named history list beside
the photograph. A DarkNegs user who comes from one of them looks for the same
list and finds nothing, so experiments feel unsafe and slow.

The model already records every step with a name: `undo_title` and
`redo_title` exist and the Edit menu reads them. The data is there; the surface
is not.

## Solution

Add **History** to the Develop canvas capsule, beside Format, Compare and Frame.
It opens a list of the photograph's edit steps:

- **Original** at the top, then each step in order.
- The current state is marked in the accent colour.
- Steps that are undone show dimmed below the current state.
- A click on any step travels to it: the model undoes or redoes as many steps
  as needed, and the canvas settles on that state.
- A click on **Original** returns to the photograph before any edit.

The list stays open while the photographer tries states, so it works like a
scrubber. Escape and a click outside close it. The list never changes the
sidecar by itself; only the steps it travels through do.

The undo stack respects what undo already respects: a crop in progress blocks
travel, and a jump refuses to cross a mark or a trash move.

## User Stories

1. As a photographer, I want a History button beside Format, Compare and Frame, so that I can find the list where I already work.
2. As a photographer, I want the list to open without leaving the photograph, so that my edit stays on screen.
3. As a photographer, I want each step named in the words the Edit menu uses, so that the list and the menu agree.
4. As a photographer, I want the current state marked, so that I know where I am in the edit.
5. As a photographer, I want undone steps dimmed below the current state, so that I can see what Redo will bring back.
6. As a photographer, I want Original listed as the first entry, so that I can return to the start in one click.
7. As a photographer, I want to click any earlier step to jump to it, so that I can compare two looks quickly.
8. As a photographer, I want to click a dimmed step to redo to it, so that the list works in both directions.
9. As a photographer, I want the photograph and the list to agree after a jump, so that I never see a stale marker.
10. As a photographer, I want a jump to write the same sidecar state as repeated Undo, so that history adds no new edit semantics.
11. As a photographer, I want the canvas to settle on the target state after a jump, so that the result is calm even though renders coalesce.
12. As a photographer, I want Escape to close the list, so that I can return to the canvas without a click.
13. As a photographer, I want a click outside to close the list, so that the capsule behaves like Format and Compare.
14. As a photographer, I want a crop in progress to block a jump, so that a drag is never lost.
15. As a photographer, I want a jump to refuse to cross a mark or a trash move, so that a click never changes a rating or restores a file.
16. As a keyboard user, I want Undo and Redo to keep working unchanged, so that history is an addition, not a replacement.
17. As a photographer, I want the list to show the same steps after I undo, so that Redo is visible and understandable.
18. As a photographer, I want a new edit after an undo to clear the dimmed steps, so that the list tells the truth about the branch I am on.
19. As a photographer, I want the list to show only this photograph's session, so that another photo's steps never appear.
20. As a maintainer, I want the history data to come from the existing undo stack, so that there is one source of truth.
21. As a maintainer, I want the conversion and travel rules covered by model tests, so that the UI stays thin.
22. As a maintainer, I want no change to the sidecar shape, so that older builds still read the files.
23. As a maintainer, I want the existing three controls to keep their shape and behaviour, so that adding History changes nothing else.

## Implementation Decisions

- **One source of truth.** History reads the existing undo and redo stacks in
  the shared model. It does not record edits a second time.
- **A read-only projection.** A new model method returns the list of steps and
  the current index. The original state is index 0. The undo stack supplies
  done steps in order; the redo stack supplies undone steps in reverse order.
- **Travel through existing operations.** A jump calls the same undo or redo
  operation the menu uses, repeatedly, until the current index reaches the
  target. No new state mutation path is added.
- **Guards.** Travel stops when an operation is blocked (a crop in progress)
  and before a mark or a trash move. It refuses before moving, so a jump never
  changes a mark or restores a file. The method reports whether it reached the
  target.
- **Surface.** History is a fourth control in the Develop canvas capsule. It
  opens a popover in the capsule's existing overlay, styled like the Format and
  Compare popovers. The list scrolls inside a fixed-height panel, so every step
  stays reachable.
- **Edit steps only.** The list shows `Step::Edit` entries. Library marks and
  trash moves stay out of it and block a jump that would cross them; Undo
  still handles those.
- **No persistence.** The list exists for the open photograph's session, as the
  undo stack does. Cross-photo history is out of scope.

## Testing Decisions

- Tests target external behaviour at the model seam: given a sequence of
  edits, the list has the expected titles and current index; a jump changes the
  state to the one repeated Undo would produce; a jump into the redo side
  restores it; a jump across a mark refuses before moving.
- The model tests live with the existing undo tests in the shared crate and use
  the same test model constructor.
- The GPUI view has no unit test beyond compilation; the owner checks the
  screen. That limit is stated in the ticket.

## Out of Scope

- History across photographs, or across launches.
- A configurable history limit.
- Named snapshots, branches or a second timeline beside the undo stack.
- Changes to Undo and Redo keyboard behaviour.
- Undo of export, print or other jobs that are not edits.

## Further Notes

- RapidRAW keeps the last 50 steps and the history of the last 20 edited
  photos. This spec keeps the whole session stack and no cross-photo history.
  That is a deliberate, smaller first slice.
- The list must not grow a second edit model. If a future step needs metadata
  the undo stack lacks, add it to the stack, not to History.
