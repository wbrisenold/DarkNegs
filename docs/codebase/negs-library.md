# negs-library

Responsibility: see `crates/negs-library/README.md` and `crates/negs-library/Cargo.toml`.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.

## The catalog

`catalog.rs` is the Library's hierarchy: a `Catalog` holds `Album`s, an album
holds `Folder`s, and a folder holds the paths of the photographs imported into
it. Nothing is copied, moved or written beside them: a photograph stays in its
own directory and only its path is listed, so its sidecar stays with it. An
import takes a directory's photographs or the files named; it skips anything
already listed and anything that is not a photograph.

`Browse` (`browse.rs`) scans that catalog (`set_catalog`, `scan`): every path
becomes a `Browsed` with its `"Album/Folder"` scope, a missing file keeps the
marks the known table had, and `folders()` lists each album row (depth 0, its
folders' total) above its folder rows (depth 1). A folder scope selects one
folder (`Reel/Day 1`) or a whole album (`Reel`); `in_scope` makes an album row
show every folder it holds. `new_album`, `new_folder` and `import` change the
hierarchy; the front end owns its JSON.

## Statistics scope

A Statistics row scopes the sheet through `Browse::apply_scope(Scope)`
(`browse.rs`): one `Camera` (named, or `Unknown` for analyzed frames with no
camera name), one lens, one histogram bar (`stats::StatFilter`), one folder, a
KPI card's rail set (`Set`), one cull verdict (`cull::Filter`), or only frames
with a capture day (`dated`), within the page's capture days (`Days`,
half-open). A KPI card and a cull verdict use the rail's set and the cull
chips, so the Library shows them like any other narrowing. Applying a scope
clears every other narrowing first, as the Mac's `applyStatsSelection` does.
`clear_scope` drops it; `clear_filters` drops it with everything else. Chips
show the scope and clear it one at a time.

The ladder rules and the civil-day maths are `stats.rs` (`Metric`,
`focal_index`, `aperture_index`, `shutter_index`, `iso_index`, `parse_day`,
`days_from_civil`), shared with the page's counts in
`crates/negs-app/src/library_stats.rs`.

A photograph's day is the analysis's capture day, else the timestamp's UTC
day, else its file's own day. The file's day is the **UTC** day here: this
crate reads no time zone, so a frame that has only a file date can differ from
the page's count within the machine's offset of midnight. Every other frame
matches the page exactly.

## Sidecars

`sidecar.rs` reads and writes the `.negs` file beside a photograph. Background
masks ride in the edits as base64 PNGs, so `MAXIMUM_SIZE` is 128 MiB, matching
the former Mac reader. Both `from_bytes` and `read_bytes` refuse a larger file,
and `write_bytes` refuses to write one that the same build could not reopen.
Writes go through a unique hidden temporary file and rename; a failed write
removes its temporary. The fixtures in `docs/sidecar-fixtures` are the shared
cross-app examples, and `LATEST_DEFAULTS` moves with `data/sidecar-defaults`.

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
