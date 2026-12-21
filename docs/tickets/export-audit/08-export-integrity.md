# Verify crash-safe and concurrent export behavior

## Evidence

`crates/negs-app/src/engine.rs:734-807` uses sibling staging and atomic replacement. Existing tests do not exercise process kill during render, next-launch cleanup, or concurrent same-destination exports.

## Why it matters

Atomic code without interruption and concurrency tests can still leave stale staging, replace a newer result, or report success for incomplete output.

## Smallest change

Add integration harness for kill, cancellation, crash cleanup, same-destination concurrency, existing-destination preservation, and restart recovery.

## Acceptance check

Interrupted export leaves original destination byte-identical, stale staging is removed next launch, and concurrent jobs never publish over each other.

## Behaviour change

- [x] Changes behaviour

## Priority

correctness

