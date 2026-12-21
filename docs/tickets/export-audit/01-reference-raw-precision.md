# Preserve precision in Reference RAW decode

## Evidence

`crates/spektrafilm-io/src/raw/flashraw_decoder.rs:54,92-108` requests `LinearRgbF32`, reads `as_f32()`, then converts to the precision feature's scalar. Reference export is labeled CPU 64-bit in `crates/negs-app/src/engine.rs:525-538`.

## Why it matters

Reference export cannot preserve more precision than f32 after demosaic. Smooth gradients, clipped highlights, and extreme exposure corrections can lose information before 64-bit processing.

## Smallest change

Add decode precision selection. Reference uses native f64 decode where FlashRaw supports it; Fast and preview retain f32. Document fallback when decoder lacks f64.

## Acceptance check

Focused decoder test proves Reference does not quantize through f32. RAW fixture compares f32 and f64 output at highlight and shadow stress points.

## Behaviour change

- [x] Changes behaviour

## Priority

correctness

