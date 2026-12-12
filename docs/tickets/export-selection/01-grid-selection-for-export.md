# 01: Grid selection for export

Spec: [`docs/specs/export-selection.md`](../../specs/export-selection.md)

**What to build:** In the Library, make context menus and Export take the grid's
selection, so right-clicking one of several selected photographs queues all of
them. Leave Develop's film strip, its grid mode and the other Library commands
as they are.

**Blocked by:** None

**Status:** done

- [x] A `library_grid_targets` helper owns the rule: the grid's selection in
      shown order while the Library shows, else nothing.
- [x] `Model::context_targets` uses it when the clicked item is in the grid's
      selection, so the menu label and its targets name every selected
      photograph.
- [x] `Model::export_targets` honours a menu's `acting_on` targets first, then
      the Library grid, so a right-click on an unselected tile still exports
      that tile alone.
- [x] `rating_targets` uses the same helper; `edit_targets` is unchanged, so
      Paste, Reset and Duplicate keep their rules.
- [x] No selection still means the current photograph, then the open photograph.
- [x] A model test imports three photographs, selects all three in the grid and
      drives `context_targets` → `set_acting_on` → `export_targets` and
      `exports_single`, then File › Export without `acting_on`. It fails on the
      old context code.
- [x] `./bin/tpl build` and `./bin/tpl check` pass.

**Notes:** The card and the batch loop already carried the whole queue; the menu
handed them one item because it read `shelf.selection`. The focused test
`model::browse::tests::export_takes_the_library_grid_selection` passes. The owner
check is ticket 02.
