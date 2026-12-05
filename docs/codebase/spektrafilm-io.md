# spektrafilm-io

Responsibility: see `crates/spektrafilm-io/README.md` and `crates/spektrafilm-io/Cargo.toml`.

Check: `cargo clippy --locked -p spektrafilm-io --all-targets --target
x86_64-apple-darwin -- -D warnings`. `make lint` leaves test targets out, so a
lint inside a `#[cfg(test)]` module only shows up here; keep those modules last
in their file (`clippy::items_after_test_module`).

## RAW highlight reconstruction

`calibrate` rebuilds clipped camera channels before the colour matrix. A channel
at or above `RAW_HIGHLIGHT_CLIP` (0.995, the sensor's white level) carries no
value of its own, so `reconstruct_clipped_channels` takes the channel ratios of
unclipped neighbours within `RAW_HIGHLIGHT_RADIUS` (2 px) and scales them to the
pixel's own unclipped channels. A pixel clipped in every channel has no ratio
left inside it, so its hue comes from the nearest unclipped neighbours within
`RAW_HIGHLIGHT_PROPAGATION_RADIUS` (8 px, at least four of them) at the white
level; only a blown patch with no unclipped neighbour keeps the near-white
neutral blend above `RAW_DESATURATE_FROM` (0.85). Reconstructed pixels skip
that blend, which would otherwise erase the colour they just recovered.

This runs on the rawler path only (`ThreeColor` and `FourColor`). Apple's decoder
and FlashRaw (`Highlights::Reconstruct`) reconstruct inside the decoder, before
this code sees the frame.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
