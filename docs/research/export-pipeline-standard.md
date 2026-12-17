# Export pipeline standard

Research captured 2026-12-16 for Negs export work.

## Pattern

Mature editors keep display preview, thumbnail, and export as separate pipes.
darktable's pipeline documentation describes distinct darkroom preview and
export pipes, with cumulative cache keys for image, profiles, module state and
ROI: [darktable pixelpipe architecture](https://github.com/darktable-org/darktable/blob/master/dev-doc/pixelpipe_architecture.md).

Exports should not write directly over the requested destination. Negs's batch
export already develops into a sibling temporary file, embeds metadata there,
then publishes the finished file. The single-photo export now follows that
same atomic staging path.

RawTherapee documents a similar explicit fast-export tradeoff: its dedicated
fast pipeline may resize early and reduce quality, while its standard pipeline
keeps normal processing and resizes at the end:
[RawTherapee export options](https://github.com/RawTherapee/RawTherapee/blob/dev/rtdata/languages/default).

## Negs rule

- Interactive preview may be reduced and cached by photo/edit identity.
- Thumbnail rendering may use a bounded reduced source.
- Export always owns its full-resolution request and output staging.
- Fast export may reuse only a matching export-resolution frame; it must never
  upscale or publish an interactive frame.
- Metadata and final encoding happen before atomic replacement of destination.
