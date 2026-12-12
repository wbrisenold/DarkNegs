# Export takes the visible selection

Status: implemented by ticket 01 on 2026-12-12; the owner check is ticket 02.
Tickets: [`docs/tickets/export-selection/`](../tickets/export-selection/README.md).
Decisions: [ADR-0001](../adr/0001-linux-only-desktop.md).

## Problem Statement

In the Library, select several photographs, right-click one of them and choose
Export. The export card says "Export Photograph", and one file is written. The
same selection through File › Export queues every photograph.

The loss happens before the card. A context menu builds its target list with
`context_targets`, which read the Develop film strip's selection, not the
Library grid's. While the Library shows, the strip holds the open photograph or
nothing. The right-clicked tile is then not in the list's idea of the selection,
so the menu falls back to that tile alone. The chosen command runs with those
targets as `acting_on`, and Export queues them: a batch of one.

The batch loop and the journal are not at fault. They export every item they are
given; the list was one item long.

The fix belongs at the selection seam. Export must act on the selection the user
can see: the Library grid in the Library, the film strip or its grid in Develop.

## Solution

In the Library, context menus and Export take the grid's selection, in the order
the grid shows it. The right-clicked tile joins the selection when it is part of
it; when no photograph is selected, the current one is used. Develop, the film
strip and its grid mode keep today's rules.

The batch card, the file names, the journal and the export loop do not change.
They already carry a list of photographs; the list was one item long.

## User Stories

1. As a photographer, I want to right-click one of several selected Library photographs and export all of them, so that a cull export is one action.
2. As a photographer, I want the context menu to say "Export 3 Photographs…", so that I know the count before I commit.
3. As a photographer, I want File › Export and the context menu to queue the same photographs, so that the two entry points do not disagree.
4. As a photographer, I want the queue in the order the grid shows it, so that file numbering follows my sort.
5. As a photographer, I want a right-click on an unselected tile to export that tile alone, so that the menu still works without a selection.
6. As a photographer, I want Export with nothing selected to take the current photograph, so that a quick export stays quick.
7. As a photographer, I want Develop's film-strip export unchanged, so that a selection made there still exports from there.
8. As a maintainer, I want one rule for "what is selected", so that a new surface cannot silently fall back to one item.
9. As a maintainer, I want the Library rule at the model seam, so that the card, the menu and the keyboard shortcut cannot drift.
10. As the owner, I want to select three photographs, export, and see three files, so that I can accept the change on screen.

## Implementation Decisions

- A private `Model::library_grid_targets` helper owns the rule: while the
  workspace is the Library, it returns the grid's targets in shown order, else
  nothing. `rating_targets`, `context_targets` and `export_targets` all use it
  instead of repeating the branch.
- `Model::context_targets` asks the grid first when the clicked item is in its
  selection. The context entries already format their label from that count, so
  "Export 3 Photographs…" follows without a separate change.
- `Model::export_targets` honours `acting_on` first. A menu choice stores its
  targets there around the command (`choose` → `set_acting_on`), so a right-click
  on an unselected tile still exports that tile alone. Without `acting_on`, the
  Library grid wins over the film strip, so File › Export and the titlebar and
  inspector buttons take the visible selection.
- `edit_targets`, which Paste Edits, Paste from Previous, Reset Edits and
  Duplicate use, is unchanged. This fix is about Export; the other commands keep
  their current rules.
- The fallbacks stay: no Library grid target means the strip selection, then the
  open photograph; nothing open means no targets.
- The Develop film strip, its grid mode and the `acting_on` mechanism are
  otherwise unchanged.
- No new dependency, preference or sidecar field.

## Testing Decisions

- A model test builds a catalog with three photographs, selects all three in the
  grid and switches to the Library. It drives the real chain: `context_targets`
  returns three, `set_acting_on` stores them, `export_targets` returns three and
  `exports_single` is false. It then clears `acting_on` and asserts
  `export_targets` still returns three for File › Export. The test needs no
  native helper, so it checks the seam, not a decode.
- On the old code the first assert fails: the menu returned the right-clicked
  tile alone.
- `./bin/tpl build` proves the app compiles. `./bin/tpl check` proves the
  repository structure. Neither proves the screen.
- The owner selects three Library photographs, exports from the context menu and
  counts the files. The agent does not drive or screenshot the app.

## Out of Scope

- Export names, destination, format, size and quality.
- The single-photograph export card and the Lightroom handoff.
- Paste Edits, Paste from Previous, Reset Edits and Duplicate targets.
- Removing `open_targets`' unused queue override: `choose` takes the menu before
  `run_command`, so `Command::Export` always passes an empty list and the live
  path is `acting_on`. It is dead scaffolding, not the bug.
- Develop's film strip and its selection rules.
- Any change to the batch loop, the journal or the resume path.
- Social export and video.

## Further Notes

The collapse was in the target list, not in the card or the writer. A context
menu's `targets` become `acting_on` around the chosen command; Export then reads
them through `export_targets`. A one-item target list produced a one-item batch
even though the File menu's path would have returned the three selected
photographs.

`open_targets` takes a target list, but its only caller reads the already-taken
menu, so the list is empty and its queue override never runs. The spec does not
rely on that path; ticket 01 leaves it in place.

The same helper now feeds the rating commands, which already read the Library
grid. The two paths can no longer disagree.
