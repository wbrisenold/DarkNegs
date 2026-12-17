# 19 — Remove hidden photographs from the active Library selection

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 19

## What to build

After every change to marks, reconcile the selection and current photograph against the visible catalog order. Context commands follow the selected items on the surface that opened them.

## Acceptance criteria

- [ ] In Library Picks, unpick the current frame through Develop and return. Repeat with direct Library marks, undo, redo and cull verdicts. The hidden item cannot remain current or receive the next keyboard or context action. A context action on a selected strip item uses that visible selection.
- [ ] With a multi-selection, retain visible members. With no matches, return no target for subsequent marks or Trash.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
