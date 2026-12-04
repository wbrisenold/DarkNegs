# negs-library

The library half of the app without a UI, in plain Rust and `std::fs`. Owns
`.negs` sidecars and their byte-exact Mac encoding, ratings and flags,
per-photograph edits, Copy/Paste/Duplicate/Delete with undo, RAW+JPEG pairing,
the filter, the selection, thumbnail looks and keys, and `xmp:Rating` on export.

- **Shape:** `Library` plus `Config`; library actions return an `Outcome` the
  front end turns into a note, a selection or a re-opened photograph. `Bin` (the
  platform's trash) is the only hook.
- **Writes merge, never overwrite:** a change touches only the fields it sets,
  and an unreadable, too large or newer sidecar is left alone.
- **Not here:** widgets, windows, and the engine's parameter types — edits stay
  JSON in the sidecar's own shapes.
- **Checks:** `cargo test --release -p negs-library`. The fuller contract, the
  Swift each module mirrors and a worked front-end example are in
  `crates/negs-library/README.md`.

`make docs-gate` requires this page in the same branch as any
`crates/negs-library/**/*.rs` change.
