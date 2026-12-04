# negs-marks

Marks drawn in pencil, as geometry: the stroke under a word, rings, hand-drawn
stars, the reject's cross and the pick's box. Each is a port of the macOS app's
Swift (`Theme.swift` `PencilStroke`/`PencilRing`, `HandStar.swift`,
`RejectCross.swift`, `PickBox.swift`), with the same hash and random numbers in
the same order, so one photograph gets the same star, cross and box in every app.

- **Plain Rust geometry**, no drawing calls: the Windows app turns these into
  Direct2D geometry in `windows/src/ui/d2d.rs`.
- **Consumed by** `negs-app` and the Windows app in `windows/`.
- **Own workspace root.** Not a member of the top-level workspace: build and
  test it from this directory.

`make docs-gate` requires this page in the same branch as any
`crates/negs-marks/**/*.rs` change.
