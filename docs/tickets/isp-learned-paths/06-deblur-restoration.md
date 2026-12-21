# Sub-ticket: RAW deblurring and restoration

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review deblurring, motion restoration, defect correction, and related restoration papers. Separate recoverable optical blur from hallucinated texture. Keep output deterministic and user-bypassable.

Acceptance: motion/defect fixtures, edge fidelity and hallucination review, crop/border compatibility, failure fallback, provenance matrix, ship/no-ship ADR.

