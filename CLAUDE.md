# Building

Build, open, package and visual-acceptance commands are owned by
[`docs/macos-app-build.md`](docs/macos-app-build.md) and AGENTS.md's "Warm
builds" section. Use them; they are the only recipes that match this
repository's gates. `.claude/settings.json` relaxes the release profile for
Claude sessions only, so agents and scripts should use the documented commands
instead of assembling their own `cargo build --release`.

# Frame pipeline model

`macos/Specs/FramePipeline.tla` models how the canvas gets its frame
(`EditorModel` `render()`, the brightness match and held frame, releases,
crops, early frames). When changing those, update the matching action and run
`scripts/check_frame_model.sh` (~4 min) and
`FramePipelineTests` (random sequences: `NEGS_PIPELINE_SEEDS=25`). See
`macos/Specs/README.md`.

`LibraryStateTests` does the same for sidecars, undo and thumbnails: random
edits, ratings, Paste, Reset, Duplicate, Delete, Undo/Redo, other apps'
writes and relaunches, checking that what the app shows is what is on disk,
that an action undone at once leaves the files as they were, and that each
thumbnail shows the edits it's filed under. Run it with
`NEGS_LIBRARY_SEEDS=25` when changing sidecar writes, library undo or
thumbnail filing, and again with `NEGS_LIBRARY_MATCH=1` (brightness match
on, so background thumbnails solve and store matches).

# Before a release

After large changes to the strip, grid, thumbnails or UI-thread scheduling, run
`scripts/prerelease_bench.py run --app <Negs> --machine mac` (issue #24: a large
folder kept the UI thread busy) and, when a Windows build is available,
`scripts/prerelease_bench.py pc --exe <Negs.exe>`. Not in the development loop:
the counting tests in `app/src/thumbs.rs` cover the known causes cheaply.

Publishing the fork's macOS Intel release: [`docs/agents/fork-release.md`](docs/agents/fork-release.md).
