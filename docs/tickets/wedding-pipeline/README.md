# Wedding pipeline tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Spec: [`docs/specs/wedding-pipeline.md`](../../specs/wedding-pipeline.md).

These files are local; do not publish them to GitHub until the owner asks.
Work the frontier: 01 first, then 02 and 03, then 04. Ticket 05 follows 01.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [Durable edits: flush, refuse, save state](01-durable-edits.md) | None |
| 02 | [A saved photograph never shows defaults](02-never-default-over-saved.md) | 01 |
| 03 | [Neighbour prefetch for the strip](03-neighbour-prefetch.md) | None |
| 04 | [The wedding run: trace and measured pass](04-wedding-run.md) | 01, 02, 03 |
| 05 | [Cull pass at wedding scale](05-cull-pass.md) | 01 |

## Status

- 01: `ready-for-agent`, not built. Still the first ticket: a failed save does
  not stop the open, and `blocked` blocks a retry.
- 02: `ready-for-agent`, not built beyond the view cache already in the tree.
- 03: `ready-for-agent`, not built.
- 04: `ready-for-agent`, not built. The isolated Sway screen check is pending.
- 05: `ready-for-agent`, partly served by the Wedding Pass bar (mark and move,
  next unculled); the mark filter and counts per choice are not built.

## Built in the working tree

The Wedding Pass bar (F9, or View › Wedding Pass): four steps across the top,
in both workspaces. It shows Cull / Edit counts for the folder, the next
unfinished photograph, and one primary button per step. It starts from the
Library by opening the first catalog photograph when no photograph is open.

- Cull: 1–5, P/X/U mark and move to the next unculled frame. Advance After
  Rating, when on, does the move instead (no double move).
- Edit: saved looks that survive a restart (film and paper name, " (2)" for
  the same film and paper with other edits), Paste look and move.
- Export: queues every edited frame through the export card, and hands the bar
  to Deliver when the batch ends with no failures.
- Deliver: shows the last batch's written file or folder.
- The bar shows Saved / Saving / Not saved for the open photograph. Each
  replaced sidecar leaves the earlier file as `.negs.bak`.

## Follow-up ideas not built

From the ranked list of 16, still open: 1 write guard, 2 save off the drawing
thread, 4 undo across photographs, 9 cache budget, 10 one queue with several
outputs, 11 export stall measurement, 12 CI wedding benchmark, 13 session file
as the last copy, 14 the disk-events panel (the save state line landed), and
15 batch straighten. The pass bar's set is the open photograph's folder; a
catalog list that spans other folders is not counted.
