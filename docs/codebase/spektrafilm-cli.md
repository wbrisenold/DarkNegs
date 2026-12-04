# spektrafilm-cli

The `spektrafilm` command, driving the same pipeline as the apps without a
window: `process` renders one photograph (film stock, `--params` JSON, output
path, JPEG quality, bit depth, output colour space, input interpretation and the
camera-metadata policy), while `list-profiles` reports the profiles it can write
and `export-lut` writes a LUT.

- **Depends on** `spektrafilm-core`, `spektrafilm-gpu`, `spektrafilm-io`,
  `spektrafilm-math`, `clap`.
- **Not here:** engine math and image decoding; it composes them.
- Flags and subcommands are a public interface: changing or removing one is a
  human decision, not a refactor.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-cli/**/*.rs` change.
