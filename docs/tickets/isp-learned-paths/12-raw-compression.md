# Sub-ticket: RAW compression and joint coding

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review RAW compression, compressed-domain restoration, and joint coding papers. Evaluate archival integrity, metadata retention, random access, decode cost, and whether compression belongs in cache or export.

Acceptance: lossless and bounded-loss tests, checksum/metadata preservation, cache compatibility, corruption recovery, no source overwrite, ship/no-ship ADR.

