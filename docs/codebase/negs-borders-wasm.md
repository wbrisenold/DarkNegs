# negs-borders-wasm

Film Borders as a web tool (`getnegs.com/film-borders`, page in
`film-borders/`). Decodes a JPEG, turns it upright, scales so the long edge
*including the border* hits the requested size, draws the border with
`spektrafilm_io::border` — the same code as editor exports — and encodes again
with the camera EXIF and colour profile. Page previews run the same path on
small RGBA copies, so a preview cannot disagree with the download.

- **Depends on** `spektrafilm-io`, `image`, `wasm-bindgen`.
- No film engine here: a border is presentation, not a render.

`make docs-gate` requires this page in the same branch as any
`crates/negs-borders-wasm/**/*.rs` change.
