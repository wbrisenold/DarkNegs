# Add reusable export recipes

## Evidence

`app/src/export_card.rs:122-142` stores basic choices in Preferences. No named recipe model, duplicate, import/export, or multiple simultaneous recipe execution exists.

## Why it matters

Repeated professional deliveries require consistent, reviewable output contracts. Re-entering settings invites mistakes.

## Smallest change

Add versioned named recipes covering format, quality, depth, color, metadata, sharpening, sizing, border, watermark, naming, and destination. Keep current preferences as default recipe.

## Acceptance check

Recipe round-trip test preserves every field; selecting recipe updates dialog; batch execution records recipe snapshot in journal.

## Behaviour change

- [x] Changes behaviour

## Priority

user-visible

