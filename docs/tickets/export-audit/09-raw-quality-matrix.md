# Establish camera RAW quality matrix

## Evidence

`crates/spektrafilm-io/src/raw/flashraw_decoder.rs:69-86` selects Auto demosaic for full export and HalfSize for reduced decode. No repository matrix measures camera families, demosaic artifacts, highlight recovery, noise, or color accuracy.

## Why it matters

“Premium quality” cannot be claimed across CR3, CR2, NEF, ARW, DNG, Bayer, and X-Trans without camera-specific evidence.

## Smallest change

Add fixture matrix with dimensions, demosaic mode, clipping, noise, color patches, WB, edge detail, and export timing. Record engine, decoder, build, and expected tolerance.

## Acceptance check

Matrix runs in CI for small fixtures and on host for full RAW fixtures. Regression report records failures by camera family.

## Behaviour change

- [ ] Mechanical only (no behaviour change)

## Priority

correctness

