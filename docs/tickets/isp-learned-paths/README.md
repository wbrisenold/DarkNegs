# Learned ISP paths

Parent objective: evaluate every learned ISP path indexed by [Awesome Neural ISP](https://github.com/RoryLi98/Awesome-Neural-ISP) for Negs without replacing FlashRaw or Spektrafilm film rendering.

Governance: [`docs/tickets/GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over legacy compatibility. Legacy code and state may be removed or reset when audit evidence supports change.

Scope boundary:

- FlashRaw remains RAW decoder, demosaic owner, and camera ingest baseline.
- Spektrafilm remains film/paper rendering owner.
- Learned stages may sit before film rendering, after RAW decode, or beside export only after measured parity and explicit user control.
- No model ships from paper title alone. Every paper requires code, weights, license, input assumptions, camera coverage, metrics, memory, latency, determinism, and artifact review.

Sub-tickets:

1. [#213 — RAW denoising and noise modeling](01-raw-denoising.md)
2. [#214 — Low-light and exposure recovery](02-low-light-exposure.md)
3. [#215 — Highlight recovery](03-highlight-recovery.md)
4. [#216 — Camera rendering and color constancy](04-camera-rendering-color.md)
5. [#217 — Demosaicing and remosaicing](05-demosaic-remosaic.md)
6. [#218 — Deblurring and restoration](06-deblur-restoration.md)
7. [#219 — RAW super-resolution and resampling](07-super-resolution.md)
8. [#220 — Burst and HDR imaging](08-burst-hdr.md)
9. [#222 — Color correction, tone, and retouching](10-color-tone-retouch.md)
10. [#223 — Inverse ISP and RAW synthesis](11-inverse-isp.md)
11. [#224 — RAW compression and joint coding](12-raw-compression.md)
12. [#225 — Machine-vision ISP paths](13-machine-vision-isp.md)
13. [#226 — ISP parameter optimization](14-isp-optimization.md)
14. [#227 — Controllable and modular learned ISP](15-controllable-modular.md)
15. [#228 — Mobile and efficient deployment](16-mobile-efficient.md)
16. [#229 — Evaluation, datasets, and reproducibility](17-evaluation.md)

Shared acceptance for every child: paper inventory complete for category, candidate matrix recorded, no FlashRaw/film-engine replacement, focused fixture benchmark, license and weight provenance recorded, and explicit ship/no-ship decision.

Repository reread rule: every parent and child pass must reread full repository scope relevant to ticket, including AGENTS.md, specs, ADRs, research, source callers, tests, fixtures, export contracts, and prior tickets. Each ticket must record reviewed paths, conflicts, and skipped areas before implementation. Re-read parent and child ticket before every implementation pass.

