# Prove Fast and Reference output parity

## Evidence

`crates/negs-app/src/engine.rs:525-596` exposes Fast and Reference. Existing tests verify selection and GPU enforcement, not rendered pixel equivalence.

## Why it matters

Dialog claims Fast looks the same as Reference without measured evidence. GPU, tiled, and CPU paths can diverge in tone, grain, crop, or color.

## Smallest change

Create golden export matrix for same RAW, edit state, crop, border, size, film, paper, profile, and metadata. Compare Fast/Reference pixels with documented tolerance and compare ICC/metadata/dimensions exactly.

## Acceptance check

Fast, Reference, tiled, and untiled fixtures pass pixel and file-contract comparisons. Failed parity blocks claim or changes dialog copy.

## Behaviour change

- [x] Changes behaviour

## Priority

correctness

