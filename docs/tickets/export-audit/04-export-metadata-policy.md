# Expose export metadata policy

## Evidence

`crates/spektrafilm-io/src/save.rs:40-53` supports preserve, no-location, and strip policies. `crates/negs-app/src/model.rs:131-139` passes only quality, depth, and color space. GUI `Choices` has no metadata policy.

## Why it matters

Users cannot see or choose GPS/privacy behavior. Batch and single export policy is not an explicit dialog contract.

## Smallest change

Add metadata policy to Choices, Preferences, batch Options, CLI arguments, dialog summary, and export request. Keep default preserve for compatibility.

## Acceptance check

Export fixtures prove preserve retains camera metadata, no-location removes GPS only, and strip removes source metadata while retaining required dimensions/profile tags.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

