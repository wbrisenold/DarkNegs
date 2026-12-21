# Add output sharpening

## Evidence

Export dialog controls format, quality, size, color, border, and naming, but no output sharpening mode. `app/src/export_card.rs` and `app/src/export_card/photos.rs` contain no screen/matte/glossy output-sharpening choice.

## Why it matters

Resize and delivery medium change perceived sharpness. Premium export workflows separate develop sharpening from output sharpening.

## Smallest change

Add Off, Screen, Matte, and Glossy output sharpening with amount tied to final pixel dimensions. Apply after resize and before encoding.

## Acceptance check

Golden tests verify sharpening occurs after resize, is absent when Off, and remains deterministic across single, batch, and social exports.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

