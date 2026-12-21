# Add export watermark controls

## Evidence

Export settings documentation mentions optional watermark, but GUI `Choices`, batch `Options`, and export request construction do not expose or apply a watermark control.

## Why it matters

Proof and social delivery workflows need repeatable watermark placement without editing exported files separately.

## Smallest change

Add optional text/image watermark recipe fields: content, opacity, scale, position, margin, and color. Apply after crop/border and before output sharpening/encoding.

## Acceptance check

Golden exports verify watermark placement at full size, resized output, social frames, and batch output; disabled watermark leaves pixels unchanged.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

