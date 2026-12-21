# Sub-ticket: controllable and modular learned ISP

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review controllable ISP and modular neural ISP papers. Prefer replaceable stages with explicit controls, camera conditioning, reference/style controls, and repeated rendering support. Reject opaque end-to-end models unless they beat baselines without removing user control.

Acceptance: control schema, stage boundaries, deterministic repeated render, model bypass, sidecar persistence, GPU/CPU parity, provenance and ship/no-ship ADR.

