# negs-app

The shared Rust core behind both desktop apps: the editing model and its
undo/render lifecycle (`model.rs`), the helper bridge (`engine.rs`), sidecars
and the per-folder library (`model/library.rs`), sessions and preferences
(`session.rs`), themes (`theme.rs`), and the pure rule modules the UIs read.

Responsibility: see `crates/negs-app/README.md` and `crates/negs-app/Cargo.toml`.

## Workspaces

`model::Workspace` (Library, Develop) is the one window's surface choice,
mirroring `EditorWorkspace` in `EditorModel.swift`. The model owns it, the
title bar's switcher and the View menu only read and set it, and the session
saves it so a relaunch opens where the window was left. `Model::open` moves to
Develop; `can_show_workspace` refuses Develop without a photograph and the
Library while cropping.

## Edit history

`Model::history` turns the undo and redo stacks into the History list of edit
steps: Original, then the done steps oldest first, then the undone steps nearest
first, with the done count as the current index and each line carrying its
stack position. `Model::travel_history` walks the same undo and redo the Edit
menu uses until the position arrives. It refuses before moving when the next
step is a mark or a move, or when the photograph changes. The Develop canvas capsule draws the list and the jump;
it adds no edit state and no sidecar field. Steps carry the action name already
recorded for the Edit menu.

## Library facets

`negs_library::browse` returns camera, lens and capture-year facets
(`camera_facets`, `lens_facets`, `year_facets`) from the cull analysis cache:
counts over the album, folder and search basis, count then name order, unknown
camera last, years newest first with half-open day ranges on the sheet's
`day_of` rule (EXIF day, else capture time, else file date). One cached
projection per generation keeps the scan off the paint path. `set_camera_filter`,
`set_lens_filter` and `set_days_filter` change one narrowing and leave the
others, unlike the Statistics `apply_scope`, which replaces the whole scope.
The sidebar keeps these under one closed **Gear & Date** disclosure; open it to
draw five rows per group with a Show all control. Active camera, lens or date
filters stay pinned at the top, open or closed.

## Library statistics

`library_stats.rs` is the Statistics page's model (`LibraryStats.swift`):
totals, the shooting calendar, cameras, lenses, histograms and folders, as
pure maths over day numbers. The histogram ladders and the civil-day helpers
(`Metric`, `focal_index`, `parse_day`, `days_from_civil`) are re-exported from
`negs_library::stats`, so the page's counts and the grid a row scopes read one
set of rules. A row hands `negs_library::browse::Scope` to the sheet; this
crate computes nothing about which frames a scope shows.

## Library catalog

`model/browse.rs` keeps the Library's `negs_library::catalog::Catalog` in
`LibraryPreferences::catalog` and hands it to `Browse` at launch.
`library_new_album` and `library_new_folder` make virtual albums and folders;
`library_import` lists the chosen photographs in the folder the rail shows,
where they stay on disk. An album with no folder gets a `Photos` folder on
first import, and a new album is selected at once. Opening a photograph puts
its folder in the album the rail shows (else the first, else a new "Library"
album), selects it, and the Develop strip lists that catalog folder with the
rail's scope chip and the status line naming it. The known-marks table has one key,
`catalog`, because the library has no root.

## Export colour spaces

`inspector_view/output.rs` lists `COLOR_SPACES`: sRGB, Display P3, Adobe RGB
(1998), ProPhoto RGB and DaVinci Wide Gamut. DaVinci Wide Gamut is the
Resolve handoff: its matrices and the DaVinci Intermediate curve come from the
generated `COLOURSPACES` table, never typed by hand. `PREVIEW_SPACES` offers
all five in the preview picker: `facts::preview_space` lets DaVinci Wide Gamut
develop the preview in its DaVinci Intermediate encoding, and the helper's
display proxy (`DisplaySpace::Rec2020SrgbTransfer`) converts it for the screen
so the photograph still looks normal. `SaveSettings::summary` says so.

## Carousel save and export

`social::ProjectStore` writes a carousel through a unique hidden temporary
file. It copies the old `project.json` to `project.json.bak` only when that old
file still reads, so saving a recovered project cannot overwrite the good
backup with a corrupt main file. `list` and `load` fall back to the backup; the
app shows a notice when it opens that recovery. The debounced save and
`flush_social` share one save lock and generation counter, so an older snapshot
cannot land after a newer flush.

A carousel export writes canonical `<number>-<project>-<slide>.<ext>` names
through a unique temporary file. A re-export replaces those files instead of
making `-2` copies; higher-numbered stale files and old `-2` copies with the
project prefix are removed. Asset and caption writes use their own unique
temporary names.

## Exports

`engine::run_export` runs `spektrafilm-f64` (Reference) or `spektrafilm`
(Fast) as a child process and renames its hidden staging file into place.
Reference takes minutes for a large photograph on the CPU; Fast uses the GPU.
A watchdog kills the child after 15 minutes and reports it, because a GPU
driver reset can leave the exporter waiting forever. The status line names
the folder the export writes to ("Exporting 0K8A8866.CR3 to 4T · 12 s"). A
destination folder that is gone or not writable when the export starts (an
unmounted or read-only external drive) is reported before the child runs,
with a small write probe. The export card stays open while the export runs,
including while it waits for a pending brightness match: the destination
file, a moving bar, the elapsed seconds and Cancel; it closes when the export
finishes, fails or is cancelled. An output that cannot start says why in the
error banner ("Wait for the current save or export to finish.", "Finish the
crop first.", "The preview is still developing. Try again in a moment.",
"Select photographs in the Library to export."), and the card checks again
after the save dialog and before the engine starts. A failed save or folder
dialog says so as well. The `can_*` button states derive from the same
refusal reasons, so the controls and the messages cannot drift apart.

## Global reset, guides and auto straighten

`reset.rs` holds `ResetKeepGroup` and `GlobalResetBaseline`, ports of the Mac's
`ResetKeepGroup` and versioned `negs.reset.baseline.v1` blob. The groups and
the current values they keep are saved together in `Preferences`
(`reset_keep_groups`, `global_reset`), the same settings file as every other
preference. Only the leaves the chosen groups keep are stored, so masks and
unkept values stay out of the file. `Model::reset` starts from the engine
defaults, restores each kept leaf, and keeps the film, paper, rotation, crop,
border and Image Size when their groups are not saved. A kept path's baseline
value is also its row default (`inspector_view::Params::baseline`), so edit
counts and per-row resets agree with the next global reset. Changing a keep
group updates a saved baseline's groups, so the popover and Reset share one
policy.

`CropSession::guide` (`CropGuide`) draws the chosen composition guide over the
crop: thirds, golden, fifths, diagonals, centre or none, with the Mac's finer
9×9 grid while straightening. It is UI state and never reaches the saved
settings or the export.

`auto_straighten.rs` ports the Mac's edge vote: near-axis edges stack by
candidate angle, the sharpest bin gives the correction within 15°, and a
proposal needs a clear spike. Mac asks Vision for a horizon first; Linux has
no Vision, so it always votes, which is the documented deviation.
`Model::auto_straighten_angle` runs it on the shown photograph's reduced
pixels; the crop panel offers the result as a draft.

## Scopes and overlays

`overlay.rs` paints the Develop panel's diagnostic overlays over the shown
photograph, a port of `ImageScopes` (`Histogram.swift`): clipping, false
colour, saturation, the skin-hue guide and highlight neutrals, one at a time
(`Overlay`). `Raster::paint` reads encoded RGBA8, converts a Rec. 2020 preview
to Rec. 709 as the Mac does, and returns premultiplied RGBA8.

`Picture::shown_pixels` samples the crop, mirrored and turned as the canvas
shows it, on a bounded grid. `Model::update_histogram` reads it once for the
`negs-scopes` rasters (`Model::scopes`, five 256×256 planes) and the overlay
(`Model::overlay`), beside the existing histogram and waveform. The overlay
mode is `Preferences::overlay_mode`, keyed by `Overlay::key` and defaulting to
`off`. `Model::refresh_scopes` counts again for the shown frame; a scope mode
change calls it, so the new mode's raster is never an older one.

Keep this page current with the crate; `make docs-gate` requires it in the same
branch as any `<crate>/**/*.rs` change.

`white_balance.rs` holds the RAW custom white-balance pad maths the Mac's
`EditorModel` uses: Kelvin to pad travel and back, tint to its centred offset
and back. The Develop pad reads and writes those positions.

## Retouch tab

`edits::Tab::Retouch` is the sixth tab. The look belongs to the GPUI app
(`app/src/retouch.rs`), which draws the panel's sliders; the shared core owns
the optional RapidRetouch sidecar (`retouch_engine.rs`) and the grouped look
read that Quick Export reruns (`state::EditState::retouch_look`).
`edits::count` reports zero and `app/src/inspector.rs` draws the rows itself,
like Masks. See `docs/retouch.md` for setup, the four models and the licence.

## Masks and the white-balance picker

`negs_app::masks` owns the layer shape and the pixel maths. A layer's
`selection` is a `MaskSource`: Subject, Background, Foreground, Other, Sky,
Brush, the three depth bands and Heal. People reads an older Mac sidecar's
layer; no Linux control makes one, because it would ask the same model as
Subject and make the same mask. Sky is the only model-free selection:
`negs_app::sky` scores colour, brightness and position, grows from the top
edge and closes thin gaps. The rest of the model sources use the ONNX path;
Brush, Heal and Clone use pixels only.

`masks::erase_strokes` turns a painted layer into the optional retouch
engine's brush strokes, one per disconnected area, and
`masks::patch_from_preview` cuts the returned preview over the layer's bounds.
The app stores that patch for display and keeps the strokes in `erase_strokes`.
`negs_app::erase_export` reruns them at export: it renders a borderless
full-size base, replays them through the engine, and writes a full-size patch
into the export params. The main engine composites that patch on preview and
export. See `docs/specs/retouch-studio.md`.

The white-balance picker is `Model::pick_white_balance`: the shared model
sends `estimate_neutral_white_balance` to the native helper with the click's
source fractions, then sets Custom Kelvin and tint in one undo step. The
click inverse lives with the mask brush in `app/src/canvas.rs`; the pad and
its Pick button are in `app/src/inspector.rs`.
