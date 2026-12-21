# Fast first preview tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Spec: [`docs/specs/preview-develop-speed.md`](../../specs/preview-develop-speed.md).

Work the frontier: any ticket whose blockers are done. These files are local; do
not publish them to GitHub until the owner asks.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [Half-size preview decode](01-half-size-preview-decode.md) | None |
| 02 | [Owner preview-speed check](02-owner-preview-speed-check.md) | 01 |
| 03 | [Make the loading frame honest](03-loading-frame-source.md) | 01 |

## Status

- 01: done; first frame 2.7 s to 0.8 s on the test host.
- 02: `ready-for-human`; the owner opens a large RAW in the built app after the
  isolated headless Sway check.
- 03: `ready-for-human`; the badge says "Camera preview" and the first
  developed frame fades over the camera JPEG. The screen check is open.
- Idle pipeline warm: the helper's `warm_film` command runs 1.5 s after start
  when no photograph is open. First photo reuses the pipeline when its key
  matches; otherwise the GPU backend is warm but its stock pipeline builds.
