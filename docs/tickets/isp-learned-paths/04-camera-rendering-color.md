# Sub-ticket: camera rendering and color constancy

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Review camera-conditioned ISP, white-balance, color-constancy, camera-rendering, and device-conditioned papers. Use EXIF camera, lens, ISO, shutter, aperture, and capture metadata only as conditioning inputs; preserve user white balance and film choices.

Acceptance: multi-camera color-chart and skin-tone fixtures, ΔE and neutral-ramp metrics, unknown-camera fallback, explicit user override, license/weights audit, ship/no-ship ADR.

