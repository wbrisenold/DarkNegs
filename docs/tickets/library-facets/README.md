# Library facets tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Spec: [`docs/specs/library-facets.md`](../../specs/library-facets.md). Audit
finding: F2 in
[the competitive audit](../../audits/2026-12-12-competitive-audit.md).

Work the frontier: 01 first, then 02, then 03.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [Camera and lens facets](01-camera-lens.md) | None |
| 02 | [Capture-year facets](02-capture-years.md) | 01 |
| 03 | [Clear facets](03-clear.md) | 01, 02 |

## Status

- 01–03: `ready-for-human`. Code and tests are in the working tree; the owner
  screen check is open. The local gate blocks Cargo tests, so CI must run them.
