# Keep the photo exporter beside the carousel

Status: superseded in part by ADR-0005. The photo exporter jobs and choices
stay; the Photos/Carousel mode switch is replaced by the Output step of one
linear export flow.

The Export card already owns Save Preview, full-resolution single export, batch export, the Reference/Fast engine choice, edge and pixels, bit depth, colour space, preflight, naming, and the batch journal. The carousel adds a different job. The export workspace therefore has two modes: **Photos** keeps the existing jobs and controls, and **Carousel** adds the social workspace. The card's UI moves into Photos mode; its jobs do not move into the carousel. Considered: replace the photo exporter with the carousel (this would lose full-resolution export), or put the carousel in a second window (two export surfaces).

## Consequences

- `Job`, `Choices`, `batch::Options`, `Journal`, `export_preflight`, and `batch_view` stay. The workspace binds them; it does not reimplement them.
- The carousel reuses the encoding choices (`OutputFormat`, `ExportEngine`, quality, colour space, `Existing`) and the progress model. It adds a slide list and a social renderer.
- The Export command opens Photos when a photo is open and no carousel is active. A Library selection can open Photos for a batch or Carousel for a new set.
