# spektrafilm-cli

Responsibility: see `crates/spektrafilm-cli/README.md` and `crates/spektrafilm-cli/Cargo.toml`.

`process` writes the original output transform (`io.render_look: "off"`) unless
the params ask for a look. Removed looks — the Hasselblad HNCS set, 3D LUT,
Khronos PBR Neutral and the older AgX variants — still deserialize as aliases of
`off`, so parameters written by earlier versions keep working.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
