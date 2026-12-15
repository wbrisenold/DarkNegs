# Linux-only GPUI desktop

The supported application is the GPUI desktop app in `app/`, built for Linux.
The macOS, Windows, GTK, web, Android, wasm and local vendor trees were removed.
New desktop behavior belongs in the GPUI app and shared Rust crates. Do not
reintroduce other platform implementations, dependencies or release targets.

FlashRaw develops every camera RAW file. rawler remains a TIFF/EXIF metadata
dependency only. The film model, sidecars and existing export bytes remain
stable unless a separate decision explicitly changes them.

## Consequences

- The Linux build is the only desktop build and release target.
- Existing sidecars and export behavior remain compatible through platform cleanup.
- The social export workspace is native GPUI and uses one saved photograph crop.
