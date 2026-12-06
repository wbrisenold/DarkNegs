# spektrafilm-native

Responsibility: see `crates/spektrafilm-native/README.md` and `crates/spektrafilm-native/Cargo.toml`.

`render` accepts an optional `scopes` request. When present, the helper counts
the display buffer it just wrote, with the request's crop and turn, into the
same packet the standalone `scopes` command writes. The app sends it only while
the inspector shows scopes. `a_render_writes_the_scopes_it_was_asked_for` pins
the packet's length to `scopes::PACKET_BYTES`, on the render path as well as the
standalone command.

Display-only post controls leave the params with
`std::mem::take(&mut params.post)`. There is no HNCS hand-off any more.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.
