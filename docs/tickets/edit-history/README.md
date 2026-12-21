# Edit history tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Spec: [`docs/specs/edit-history.md`](../../specs/edit-history.md). Audit finding:
F1 in [the competitive audit](../../audits/2026-12-12-competitive-audit.md).

Work the frontier: 01 first, then 02. The two slices share one model seam: the
undo stack.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [History list in the canvas capsule](01-history-list.md) | None |
| 02 | [Jump to a step](02-jump-to-step.md) | 01 |

## Status

- 01–02: `ready-for-human`. Code and tests are in the working tree; the owner
  screen check is open. The local gate blocks Cargo tests, so CI must run them.
