# Architecture

## Stack

- `app/` is the Linux GPUI desktop application.
- `crates/negs-app/` owns toolkit-independent editing, Library, export and
  session behavior.
- `crates/spektrafilm-core/` owns the film pipeline and tiled export.
- `crates/spektrafilm-io/` owns image input/output, RAW development and
  metadata. FlashRaw develops every camera RAW; rawler is used for TIFF/EXIF
  metadata support.
- `crates/spektrafilm-native/` exposes the image engine to the desktop app.

## Data flow

RAW input → FlashRaw decode → reduced-area interactive preview → GPUI canvas.
Export develops the current edits at the requested size through the native
engine and writes the selected output format. The saved photograph crop is
shared by Develop and export.

Social export is being implemented in the same GPUI app. Its design and
implementation tickets live in [`social-export-design.md`](social-export-design.md)
and [`tickets/social-export/`](tickets/social-export/README.md).

## Security and data

Photographs, edits and exports stay on the local machine. Edits are stored in
sidecars and the originals are not modified. Network access is limited to
optional update checks and downloading explicitly requested model data.

## Constraints

Linux is the only supported desktop target. New desktop code belongs in the
GPUI app and shared Rust crates. The crop remains one saved sidecar value; a
format choice does not create another photograph crop. See
[`adr/0001-linux-only-desktop.md`](adr/0001-linux-only-desktop.md).
