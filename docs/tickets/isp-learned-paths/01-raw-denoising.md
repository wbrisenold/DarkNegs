# Sub-ticket: RAW denoising and noise modeling

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review every denoising/noise-modeling paper in Awesome Neural ISP. Test Poisson-Gaussian sensor noise, chroma noise, detail loss, color shifts, and high-ISO behavior after FlashRaw decode. Compare learned stage against current no-forced-noise-reduction path. Do not alter FlashRaw or film rendering.

Acceptance: paper/code/weight/license matrix; ISO fixture benchmark; deterministic CPU/GPU output; memory/latency report; ship/no-ship ADR.

