# Close output-format capability drift

## Evidence

`crates/spektrafilm-io/src/export/settings.rs` lists WebP, JXL, AVIF, and Cube. `crates/spektrafilm-io/src/save.rs:268-272` accepts only TIFF, PNG, and JPEG. GUI choices in `app/src/inspector_view/output.rs` also expose only three formats.

## Why it matters

Shared settings promise formats the encoder cannot write. Users and callers can select unsupported output contracts.

## Smallest change

Choose one explicit path: implement each advertised format end-to-end with tests, or remove unsupported formats from shared settings until implementation lands. Keep GUI, CLI, and encoder capabilities identical.

## Acceptance check

Capability test enumerates GUI, CLI, and encoder formats; every advertised format writes and round-trips, or is absent everywhere.

## Behaviour change

- [x] Changes behaviour

## Priority

correctness

