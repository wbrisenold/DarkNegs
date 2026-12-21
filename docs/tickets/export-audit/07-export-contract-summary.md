# Show exact export contract in dialog

## Evidence

Dialog summary in `app/src/export_card.rs` and `crates/negs-app/src/batch.rs:463-485` describes engine, size, and color, but not final source dimensions, output dimensions, bit depth, metadata policy, sharpening, or destination collision policy.

## Why it matters

Users cannot verify what will be written before committing an expensive export.

## Smallest change

Add always-visible contract summary: source, output dimensions, format, quality, bit depth, ICC profile, metadata policy, sharpening, naming, destination, and engine.

## Acceptance check

Dialog state test asserts summary changes whenever any export field changes and matches `ExportRequest` values.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

