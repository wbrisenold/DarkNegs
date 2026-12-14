# 04 · Retouch tab cross-link

Status: `ready-for-human`. The code is in the working tree; the owner screen
check is open.

## Outcome

The Retouch tab says, in one line, that object erase lives in Masks, and a
**Masks ›** button opens that tab at the top. The portrait sliders, setup,
preview and Export path do not change.

## Why

The user asked for the retouch engine to read as one studio. The engine is
already a tab; the tools that need a painted selection live in Masks. One
line and one button stop a photographer hunting for Remove inside Retouch.

## Acceptance

- The Retouch tab shows the line and the Masks › button.
- The button opens Masks and scrolls the panel to the top.
- Nothing else on the Retouch tab moves or changes behaviour.

## Files

- `app/src/inspector.rs`
