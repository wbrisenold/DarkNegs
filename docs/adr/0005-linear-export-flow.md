# One linear export flow

Status: accepted. Supersedes the Photos/Carousel mode switch in ADR-0004. The
photo exporter jobs, choices and existing export behaviour stay.

The Export workspace is one linear flow: **Photos**, **Output**, **Format**,
**Review**, **Export**. It serves one photograph or many. **Separate photos**
and **Carousel** are output choices inside the flow, not modes or tabs. The
separate Carousel project library and three-pane editor are removed from the
main path. A Carousel is an optional saved set, opened from a picker in the
flow.

## Consequences

- `Job`, `Choices`, `batch::Options`, `Journal`, `export_preflight`,
  `batch_view`, `SocialSession`, the one-crop renderer and `ProjectStore` stay.
  The flow binds them; it does not reimplement them.
- One photograph defaults to Separate photos. Many photographs default to
  Separate photos. Carousel is one clear choice; a one-Slide Carousel is valid.
- The `ExportMode` switch, the Carousel library surface and the three-pane
  editor go. Existing `project.json` files open unchanged.
- ADR-0003 is narrowed to the native model, renderer, store, one crop and export
  in this flow. Its editor surface, project folders, text editor, history,
  clipboard, TikTok preview and video are future work. Existing project data
  stays readable.
- One flow model owns the step, set, output, choices and validation. GPUI draws
  one step at a time.
- The photo exporter is not replaced by the Carousel, and the Carousel is not
  replaced by the photo exporter. Both keep their current jobs and byte
  behaviour.
- No new export pipeline, schema, dependency, network or account is added.
