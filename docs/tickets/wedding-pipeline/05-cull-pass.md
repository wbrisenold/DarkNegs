# 05: Cull pass at wedding scale

Spec: [`docs/specs/wedding-pipeline.md`](../../specs/wedding-pipeline.md)

**What to build:** A keyboard pass through a folder that keeps its marks saved
on the key press and narrows the set: rating, flag, edited, rejected. The
photographer culls 600 to 1,200 frames without leaving the keys, then hands the
short list to Correct.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] 1–5 and P/X/U apply to the selected photographs and reach the sidecars
      before the next key press is handled.
- [ ] A mark filter narrows the grid to picked, rejected, unflagged, a minimum
      rating, edited, and unedited. Filters combine.
- [ ] The filter's counts show how many photographs each choice would show, so
      the next pass has a number before it starts.
- [ ] Stepping with the arrows follows the filtered order, not the folder
      order, so a cull pass never lands on a hidden frame.
- [ ] Entering Develop from a filtered grid opens the chosen frame and keeps the
      filter when the photographer returns.
- [ ] A rejected frame can be moved to the trash from the filtered set as one
      undoable step, and the selection survives the move.
- [ ] The cull groups (duplicates, soft, under- and over-exposed) open from the
      same surface, and a group's verdict writes the same marks as a key press.
- [ ] A test: mark 40 of 60 frames, filter to picked, and the grid shows 40 in
      the same order; unmark 10 and the count follows without a rescan.
- [ ] A test: the mark filter survives a folder refresh and an app restart.
- [ ] The agent culls 100 frames on screen with the keys only in isolated
      headless Sway and records the result.

**Notes:** Ratings and flags already exist with the Lightroom keys and write to
`.negs`. What is missing is the narrowing view and the guarantee that a mark is
saved when the key is released. Keep one mark store: the sidecar.
