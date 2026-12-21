# Export selection tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Spec: [`docs/specs/export-selection.md`](../../specs/export-selection.md).

Work the frontier: any ticket whose blockers are done. These files are local; do
not publish them to GitHub until the owner asks.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [Grid selection for export](01-grid-selection-for-export.md) | None |
| 02 | [Owner export check](02-owner-export-check.md) | 01 |

## Status

- 01: done; the model test passes and the old code failed it.
- 02: `ready-for-human`; the owner exports three Library photographs in the
  built app after the isolated Sway check.
