# spektrafilm-wasm

Browser entry points for the engine. The page registers the data files a render
reads, hands over a photograph's bytes, and gets sRGB RGBA8 back. A render that
read an unregistered file reports the paths in `Rendered::missing`; the page
fetches them and renders again.

- **Depends on** `spektrafilm-core`, `spektrafilm-gpu`, `spektrafilm-io`,
  `spektrafilm-model`, `wasm-bindgen`.
- **Builds only for `wasm32`** (`#![cfg(target_arch = "wasm32")]`), which is why
  native test and clippy runs exclude it.
- **Not here:** native builds; the crate is inert off `wasm32`.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-wasm/**/*.rs` change.
