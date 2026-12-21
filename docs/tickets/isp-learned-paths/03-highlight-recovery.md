# Sub-ticket: highlight recovery

Apply ticket governance: remove incorrect legacy recovery code and reset incompatible cached state when needed. Do not preserve old recovery behavior for compatibility.

Before design or implementation, reread full repository scope relevant to this sub-ticket: AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Record reviewed paths and conflicts in ticket comments. Re-read parent and child ticket before every implementation pass.

Priority path. Review learned highlight-recovery, burst/HDR, and exposure-reconstruction papers. Add explicit recovery stage after RAW decode and before film rendering only if sensor data contains recoverable channel information. Never invent detail from fully clipped data without labeling behavior.

Acceptance: clipped-channel fixture, recovered-channel metrics, false-color/halo review, exposure slider interaction, Fast/Reference parity, bypass path, and clear “unrecoverable clipping” state.

Implementation pass 1: removed legacy Negs-side reconstruction and orphan clipping-mask output. Main RAW path now uses FlashRaw-native reconstruction before linear RGB reaches film stages. Recovery provenance now flows through decode, native response, app state, and persisted preview cache. Remaining acceptance work: fixture metrics, halo review, bypass, and Fast/Reference parity. Burst/HDR remains excluded from this patch. Legacy cache records rebuild under new schema.

Cache policy: rendered-preview schema version `2` is required. Older records are rejected and rebuilt; no compatibility migration remains.

Cache regression: wrong-schema preview frames are rejected, preventing stale recovery provenance from restoring.

Observability: render trace records `native_highlight_reconstruction` and `highlight_range_pixels` with backend and dimensions. This supports Fast/Reference parity review without claiming pixel-level recovery success.

Count semantics: `highlight_range_pixels` counts decoded linear-RGB pixels with any channel at or above reference white (`1.0`) after FlashRaw reconstruction. It is not recovered-pixel count.

UI state: inspector shows qualified recovery text for RAW frames and hides it for non-RAW frames. Native and unavailable recovery wording have focused coverage.

Completed cleanup: native FlashRaw decode path, legacy estimator removal, orphan mask removal, provenance transport, cache reset, schema rejection, inspector display, and non-RAW isolation.

Still unverified: real-RAW quality metrics, halo review, Fast/Reference parity, bypass control, and hgui/host verification.

Build status: fresh serialized build reached `spektrafilm-native` compilation but produced no final result before interruption. Compiler, hgui, and host status remain unverified.

