# Status

The supported application is the Linux GPUI desktop app in `app/`.

Canonical, source-derived state of this checkout. A build or a test is not a
screen pass; the owner checks the app. Known gaps and their documents are in the
[README](README.md#known-gaps).

| Area | State |
|---|---|
| Film model and native image engine | Present |
| Library: albums, folders, import, search, filters, Review, Statistics | Present |
| Culling: analysis, grouping, verdicts, Pick Best | Present |
| Develop: film, print, scan, stocks, presets, crop, borders, versions, compare | Present |
| RAW development through FlashRaw | Present |
| Masks: subject, background, depth, paint, per-mask corrections | Partial |
| Retouch through the optional RapidRetouch sidecar | Present when installed |
| Export, Photos mode: one photograph or a batch | Present |
| Export, Carousel mode: projects, formats, slides, captions | In progress |
| Border-aware crop ratios, finished-frame export preview, white-balance neutral picker, mask refine, depth range, LaMa mask repair, camera/lens/date facet rows | Absent |

The Carousel work queue is the
[social export tickets](docs/tickets/social-export/README.md).
