# Retouch studio tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Spec: [`docs/specs/retouch-studio.md`](../../specs/retouch-studio.md). Audit
findings: F3 (masks), F13 (object erase) and the white-balance gap in
[the competitive audit](../../audits/2026-12-12-competitive-audit.md).

Work the frontier in order. The slices share the mask layer model; 02 also
uses the optional retouch engine, and 03 uses the existing engine picker
command.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [Sky mask and one Subject control](01-sky-mask.md) | None |
| 02 | [Object erase](02-object-erase.md) | 01 |
| 03 | [White-balance picker](03-white-balance-picker.md) | None |
| 04 | [Retouch tab cross-link](04-retouch-tab-cross-link.md) | 02 |

## Status

- 01–04: `ready-for-human`. Code and CI tests are in the working tree. The
  local warm gate blocks Cargo tests, so CI must run them; the owner screen
  check is open.
