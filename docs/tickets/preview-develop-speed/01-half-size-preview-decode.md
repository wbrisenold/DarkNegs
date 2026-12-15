# 01: Half-size preview decode

Spec: [`docs/specs/preview-develop-speed.md`](../../specs/preview-develop-speed.md)

**What to build:** Ask FlashRaw for its 2x2 binning on every reduced read, so the
first preview of a RAW photograph stops paying for a full-resolution demosaic.
Keep the full demosaic for full-size reads and exports. Report the true
photograph size after a binned read.

**Blocked by:** None

**Status:** done

- [x] A read with a requested scale at or below 0.5, or a long-side cap at most
      half the photograph, uses FlashRaw's half-size demosaic. Every other read
      keeps the full demosaic.
- [x] A binned frame reports the whole upright photograph at twice its size in
      `reduced_from`, so the inspector, crop maths and preview scale stay exact.
- [x] A target that equals the half-size frame skips the resample.
- [x] The source cache still reuses one decode for a drag and the frame it
      settles to. Exports keep full resolution and the full demosaic.
- [x] A film thumbnail reuses the cached preview source instead of decoding the
      full frame, so it neither throws the preview away nor makes the next render
      decode again.
- [x] The half-size rule has a unit test for the threshold, the cap, NaN and a
      zero size. The module docs no longer say a preview costs a full develop.
- [x] `./bin/tpl build` passes and the measured first render on a 47 MP RAW is
      below one second on the test host. `./bin/tpl check` passes.

**Notes:** Measured on 2026-12-12, release build, Intel i7-9750H: first render of
a 47 MP Canon CR3 at scale 0.27 fell from 2,708.6 ms to 0.81-1.06 s. The decode
is 268 ms; most of the rest is the one-time GPU pipeline warm-up. A film
thumbnail fell from 668.6 ms to 116.4 ms, and the render after it from 339 ms to
8.9 ms. The report still names 5088 x 3392 and the frame 1374 x 916. The focused
unit test passes. `./bin/tpl build` and `./bin/tpl check` pass; the owner check is
ticket 02. Deleting the stale `dcb_demosaic` test was necessary to compile the
crate's test target: it tested the removed rawler demosaic.
