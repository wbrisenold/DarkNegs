# negs-library

Responsibility: see `crates/negs-library/README.md` and `crates/negs-library/Cargo.toml`.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.

## Linux folder watch

`crates/negs-app/src/platform/unix.rs` watches the Library root with inotify
(`IN_CREATE`, `IN_DELETE`, `IN_MOVED_FROM`, `IN_MOVED_TO`, `IN_CLOSE_WRITE`,
`IN_ATTRIB`) and falls back to a 500 ms folder read where events do not arrive
(network share, watch limit). A change is reported once two reads agree, so a
copy in progress lands as one call.

`.negs` entries are compared apart from photographs. A settled change that
moved only sidecars calls `Library::sidecars_changed` with the moved names,
which stats and rereads those sidecars and lists nothing. A change that moved
a photograph, or both, takes the full `refresh`. The library's own writes are
stamped as they are read back, so its own save rereads nothing.

Windows reports every change as a tree change: `FindFirstChangeNotificationW`
does not say which child moved.
