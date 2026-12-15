# Fast first preview

Status: implemented by tickets 01 and 03 on 2026-12-12; the owner screen checks
are tickets 02 and 03. Tickets:
[`docs/tickets/preview-develop-speed/`](../tickets/preview-develop-speed/README.md).
Decisions: [ADR-0001](../adr/0001-linux-only-desktop.md). Contract:
[`AGENTS.md`](../../AGENTS.md) preview performance.

## Problem Statement

Opening a RAW photograph in the Linux app takes seconds before the first
preview appears. Lowering Settings › Preview quality does not help. The wait is
the same for every newly opened photograph, and a busy machine makes it much
worse.

The cause is the decode, not the film pipeline. The app asks for a 1080 px
preview. FlashRaw reads and develops the whole sensor, and the app then shrinks
that full frame. On a 47 MP Canon CR3 the first frame took 2.7 s on the test
machine, and 12.8 s to 17.5 s while the open app held memory. A later frame on
the same photograph took 22 ms, so the cost is the one decode per photograph.

The earlier macOS app used Apple's decoder at a reduced scale. On Linux the old
rawler path ignored the requested scale and developed the full frame too, so
the wait was always there on this platform. FlashRaw makes it easy to fix: it
has a 2x2 binning mode that reads the whole frame at half resolution and needs
no interpolation.

## Solution

Every reduced read uses FlashRaw's half-size decode. An editor preview shows at
most 38% of the photograph. A small film thumbnail reuses the preview's decoded
source instead of developing the frame again. Neither loses detail it displays.
Exports and any full-size read keep the current full demosaic.

The first preview of a 47 MP file must appear in about one second on the test
machine, and the reported photograph size must stay the true size.

## User Stories

1. As a photographer, I want the first preview of a RAW file in about a second, so that culling and editing do not wait on a full develop.
2. As a photographer, I want a lower Preview quality setting to make the first frame faster, so that the setting does what its name says.
3. As a photographer, I want the preview to show the whole frame, so that the crop tool and the film look judge the same photograph.
4. As a photographer, I want the preview colours and exposure to match the export, so that I can trust the frame I judge.
5. As a photographer, I want the exported file to keep full resolution and the full demosaic, so that speed does not cost print quality.
6. As a photographer, I want the true pixel dimensions in the inspector, so that I know what the export will contain.
7. As a photographer, I want a frame on screen while I move a slider, so that editing feels direct.
8. As a photographer, I want to open the next photograph without waiting for the previous one, so that a cull session keeps its pace.
9. As a photographer with a 60 MP or 100 MP camera, I want the same fast first frame, so that large files are not a penalty.
10. As a photographer with a Fuji X-Trans file, I want the fast preview too, so that the fix is not Bayer-only.
11. As a photographer, I want the Editor and the export to share one decode per photograph, so that a second adjustment does not decode again.
12. As a photographer, I want a small film thumbnail to reuse the preview decode, so that browsing stocks does not throw the preview away.
13. As a maintainer, I want one rule for a reduced read, so that no path silently decodes full size for a small frame.
14. As a maintainer, I want the reduced read to stay inside the FlashRaw backend, so that the app and the core keep one decoder.
15. As a maintainer, I want the full-size read to keep the validated demosaic, so that export bytes and quality do not move.
16. As a maintainer, I want a test for the half-size rule, so that a later edit cannot remove the fast path by accident.
17. As a maintainer, I want the measured numbers in the spec, so that a regression has a baseline.
18. As a maintainer, I want the cache to keep working, so that a drag or a settled frame reuses the decode.
19. As a maintainer, I want the reported source size to stay exact, so that crop maths and the inspector do not drift.
20. As the owner, I want to open a large RAW and see the first frame quickly, so that I can accept the change on screen.

## Implementation Decisions

- The reduced-read rule lives in the FlashRaw decoder. A read is reduced when
  the requested scale is at most 0.5, or when a long-side cap is at most half
  the photograph's long side. Both cases ask FlashRaw for `Demosaic::HalfSize`.
- All other reads keep `Demosaic::Auto`: AHD on Bayer, edge-aware on X-Trans.
  Exports therefore keep today's pixels.
- A half-size frame reports the photograph at twice its pixel size. The extra
  factor is applied after the EXIF orientation, so the upright size is right.
- When the target equals the half-size frame, the decoder skips the resample.
  A half-size request no longer filters the frame twice.
- The existing source cache is untouched. It keys a decode by path, white
  balance, lens correction, decoder and scale, so a drag and the settled frame
  still share one decode.
- The preset and film-tile thumbnail command asks for the cached source's
  scale when one exists, else half. It never asks for a bigger decode than it
  needs, so a 512 px tile cannot replace the preview with a full-resolution
  frame.
- Original keeps the full develop, so a zoomed before/after shows true detail.
  It is the same FlashRaw linear source at a different scale.
- The app keeps sending the same preview scale. No preference, schema or
  sidecar changes.
- The film pipeline, crop, colour and export writer do not change.
- No new dependency. The binning mode is part of the pinned FlashRaw v0.7.0.
- The module doc and the `load_image_colour_scaled` doc state the new rule, so
  the codebase does not repeat the old "a preview costs a full develop" claim.

## Testing Decisions

- The half-size rule is a pure function with a unit test. The test covers the
  scale threshold, the long-side cap, the exact half, values above half, NaN and
  a zero size. A test at this seam cannot be fooled by a decode that happens to
  be fast.
- The decoder's size reporting keeps its existing invariant: `reduced_from` is
  the whole upright photograph, and the image is the frame that was asked for.
- The measured check runs the built `spektrafilm-native` helper with two render
  requests in one process. The first render decodes; the second one reuses the
  decode. Record the host, build mode, image dimensions, preview scale and both
  times.
- `./bin/tpl build` proves the helper and the app compile. `./bin/tpl check`
  proves the repository structure. Neither proves the screen.
- The owner opens a large RAW in the built app and reports the first-frame
  wait. The agent does not drive or screenshot the app.

## Out of Scope

- FlashRaw's GPU backend. The pinned build uses the CPU path.
- Demosaic quality changes for exports, noise reduction or sharpening.
- Memory reductions beyond the smaller decoded frame.
- Library thumbnails, which already read the embedded preview.
- Video, carousel export and any social-export work.

## Further Notes

Measured on 2026-12-12 before the change, release build, Linux, Intel Core
i7-9750H (6 cores, 12 threads), 15 GB RAM:

| Check | Result |
| --- | --- |
| Canon EOS R5 Mark II CR3, 47 MP, first render at scale 0.27 | 2,708.6 ms |
| Same photograph, second render in the same helper | 22.0 ms |
| Full decode alone (`decode_only` thumbnail) | 895.4 ms |
| First render at scale 0.9 | 7,630.3 ms |
| Same, with the open app holding memory and swap | 12.8 s to 17.5 s |

The pipeline itself is not the problem: the reported `pipeline_ms` was 69 ms at
scale 0.27. Almost all of the wait is the full decode plus the resample of the
full frame down to the preview size.

Measured on 2026-12-12 after the change, same host and file:

| Check | Before | After |
| --- | --- | --- |
| First render at scale 0.27 | 2,708.6 ms | 813.3 to 1,057.3 ms |
| Second render in the same helper | 22.0 ms | 8.9 to 10.2 ms |
| First render at scale 0.9 (full demosaic) | 7,630.3 ms | 1,263.9 ms |
| Film thumbnail after a preview | 668.6 ms | 116.4 ms |
| Render after a film thumbnail | 339.0 ms | 8.9 ms |

The after runs had the app open on the same machine, so they are not best
cases. The photograph size still reports 5088 x 3392, and the frame is
1374 x 916 as before. Exports take the full-size path and keep the full
demosaic.

A first render breaks down as 268 ms decode, 269 ms metering and histogram, and
738 ms for the first film pipeline run. That last part includes the GPU
pipeline warm-up, which the app pays once, not per photograph. Repeated frames
are about 10 ms.

The app now sends one `warm_film` request 1.5 s after startup when no photograph
is open. The helper builds the film pipeline with the current film and paper and
runs a 64 px frame through it. The first photograph reuses that pipeline when its
key matches. Otherwise it builds its own stock pipeline, but starts with the GPU
backend open. A failed warm is silent and costs the first photograph nothing but
its usual wait.

## The three frames

A RAW photograph can show three different images. They are not the same data.

| Frame | Source | What you see |
| --- | --- | --- |
| Loading placeholder | The camera's embedded JPEG | The camera's own rendering: its tone curve, sharpening, noise reduction and white balance. 8-bit. |
| Original (`\`) | FlashRaw linear develop, or the camera JPEG when Settings › Original reference is Camera JPEG | The same source the film gets, converted to the preview space and display-encoded, with no film. |
| Developed preview | FlashRaw linear develop, then film, print, scan and post | The export's look. |

The film engine always gets the FlashRaw linear frame. It never gets the
embedded JPEG. So Original and the developed preview share one source, and
their difference is the film look, which is correct. The default Original
reference is the RAW; the Camera JPEG setting makes Original the same rendering
as the loading placeholder. The loading placeholder is still a different image
from the developed frame, so it can look closer to it than Original does. It is
only a shape and layout stand-in and must not be judged.

Ticket 03 covers making that loading frame honest: either take it from the same
develop, or name it as the camera preview.
