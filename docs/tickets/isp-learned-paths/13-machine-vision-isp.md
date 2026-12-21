# Sub-ticket: machine-vision ISP paths

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review machine-vision ISP papers separately from photographic rendering. Treat detection/segmentation quality as a different objective. Do not let task-optimized output alter user-visible photo export.

Acceptance: applicability decision, task metric isolation, no coupling to photo export, license/weights matrix, ship/no-ship ADR.

