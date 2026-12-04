# spektrafilm-io

Responsibility: see `crates/spektrafilm-io/README.md` and `crates/spektrafilm-io/Cargo.toml`.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.

Check: `cargo clippy --locked -p spektrafilm-io --all-targets --target
x86_64-apple-darwin -- -D warnings`. `make lint` leaves test targets out, so a
lint inside a `#[cfg(test)]` module only shows up here; keep those modules last
in their file (`clippy::items_after_test_module`).
