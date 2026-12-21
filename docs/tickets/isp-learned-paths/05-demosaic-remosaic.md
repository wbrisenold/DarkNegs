# Sub-ticket: demosaicing and remosaicing

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review every demosaic/remosaic paper. FlashRaw remains production demosaic owner; learned candidates run as isolated comparison stages only. Measure zippering, false color, fine detail, moiré, X-Trans behavior, and Bayer behavior.

Acceptance: Bayer/X-Trans fixtures, edge and texture metrics, visual artifact review, memory/latency report, no production switch without owner approval.

