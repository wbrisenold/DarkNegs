# Social export tickets

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

> Shell note: the Photos/Carousel switch and the Carousel library/editor are
> replaced by the [linear export flow](../../specs/linear-export-flow.md)
> (ADR-0005). Treat the screen steps in 02, 03, 06, 07 and 14 as superseded.
> The model, renderer, store and export tickets still apply.

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md).
Design: [`docs/social-export-design.md`](../../social-export-design.md).
Glossary: [`GLOSSARY.md`](../../../GLOSSARY.md).

The shell tickets 02, 03, 06, 07 and 14 are superseded by the linear export
flow. The model, renderer, store and export tickets still apply. These files
are local; do not publish them to GitHub until the owner asks.

| # | Ticket | Blocked by |
|---|---|---|
| 01 | [Finish Linux-only cleanup](01-linux-only-cleanup.md) | None |
| 02 | [Export workspace shell](02-export-workspace-shell.md) | 01 |
| 03 | [Photos mode](03-photos-mode.md) | 02 |
| 04 | [Carousel formats, model and store](04-carousel-model-store.md) | 03 |
| 05 | [One-crop renderer and export core](05-carousel-render-export-core.md) | 04 |
| 06 | [Carousel project library](06-carousel-library.md) | 02, 04 |
| 07 | [Carousel editor shell](07-carousel-editor-shell.md) | 02, 05, 06 |
| 08 | [Text layers and fonts](08-carousel-text-layers.md) | 07 |
| 09 | [Image layers](09-carousel-image-layers.md) | 07 |
| 10 | [Editor tools and safe areas](10-carousel-editor-tools.md) | 08, 09 |
| 11 | [Carousel export run](11-carousel-export-run.md) | 07, 10 |
| 12 | [Project assets and relink](12-carousel-assets-relink.md) | 06, 11 |
| 13 | [Video slides](13-carousel-video.md) | 11 |
| 14 | [Owner verification](14-social-export-verification.md) | 10, 11, 12 |

## Status

- 01–13: `ready-for-agent`
- 14: `ready-for-human`; the owner opens the built app after the isolated headless Sway
  check.
