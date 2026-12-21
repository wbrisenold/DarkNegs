# Sub-ticket: low-light and exposure recovery

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review every low-light/exposure paper. Test shadow lift, color fidelity, noise amplification, clipped highlight behavior, and exposure consistency. Learned stage must not replace existing exposure controls or hide clipping.

Acceptance: underexposed RAW fixture matrix, histogram/ΔE/noise metrics, user bypass, failure fallback, provenance, ship/no-ship ADR.

