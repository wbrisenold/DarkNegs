# spektrafilm-io

Responsibility: see `crates/spektrafilm-io/README.md` and `crates/spektrafilm-io/Cargo.toml`.

Check: `cargo clippy --locked -p spektrafilm-io --all-targets --target
x86_64-apple-darwin -- -D warnings`. `make lint` leaves test targets out, so a
lint inside a `#[cfg(test)]` module only shows up here; keep those modules last
in their file (`clippy::items_after_test_module`).

FlashRaw develops every RAW to linear sRGB, unclamped. `white_balance` applies
the photograph's temperature and tint; FlashRaw's `Highlights` option handles
highlight reconstruction before this crate sees the frame.

`export/` decides what an export writes, not how pixels are encoded (that is
`save.rs`). `settings.rs` is the serialised settings model with the export
panel's defaults, preset type and the format/colour-space rules; `naming.rs`
renders the file-name tokens (`{original_filename}`, `{sequence}`, EXIF date
tokens), numbers conflicts `_1`, `_2`, and derives the `_original` and mask
names; `geometry.rs` computes the finished canvas — border thickness from the
source, aspect pad, resize, and the 1:1, 4:5 and 9:16 posting canvases, whose
photograph is fitted whole inside a 5% margin. Settings are JSON with
snake_case names, and every field has a default so older documents still load.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
