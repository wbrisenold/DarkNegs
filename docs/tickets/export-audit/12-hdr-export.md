# Add HDR export and gain-map support

## Evidence

Shared settings contain HDR concepts in `crates/spektrafilm-io/src/export/settings.rs`, including JPEG gain map and JPEG XL PQ, but GUI output choices and `SaveOptions::plan` support only JPEG, PNG, and TIFF SDR output.

## Why it matters

HDR-capable premium workflows preserve highlight range for compatible displays instead of flattening every export to SDR.

## Smallest change

Choose and implement explicit HDR contracts: SDR fallback, JPEG gain map, JPEG XL PQ, or supported subset. Embed correct profile and metadata; never label SDR as HDR.

## Acceptance check

HDR fixture validates encoded profile, gain map/PQ payload, SDR fallback, display decode, and dialog summary.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

