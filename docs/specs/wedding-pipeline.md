# Edits that stay, and a wedding in one pass

Status: part built in the working tree. The Wedding Pass bar, kept looks, the
sidecar backup and the step counters are in. The durability tickets are not.
Owner screen checks are unrun. Tickets:
[`docs/tickets/wedding-pipeline/`](../tickets/wedding-pipeline/README.md).
Related: [preview speed](preview-develop-speed.md), [edit history](edit-history.md),
[linear export flow](linear-export-flow.md).

## Problem Statement

A photographer edits a photograph, moves to the next one, and comes back. The
edits are gone. The `.negs` file beside the photograph does hold edits, so the
app can keep them; it does not, or it loses the last ones on the way out.

The same photographer shoots a wedding: 600 to 1,200 frames, one folder, one
day's work. The app has the parts of that job — cull, ratings, flags, Copy
Edits, Paste Edits, Paste from Previous, Reset Edits, Duplicate, batch export
with resume — but the run between them is slow and uncertain. "Is this saved?"
has no answer on screen. The work becomes: check the previous photo by eye,
redo what was lost, and avoid touching the file that might fail. That is the
opposite of fast.

The current open path, read from the code:

- An edit stays in memory and is written one second after the last change.
- Opening another photograph saves the open one first, when its folder is in
  the library.
- A `.negs` file is written whole to a temporary name and renamed into place,
  so a half-written file is not left behind.
- If the save fails, the app shows an error banner, marks the open photograph
  `blocked` for the rest of that open, and opens the next photograph anyway.
  `blocked` refuses every later write, so the retry a reader expects does not
  exist; the edits stay in memory only until the open replaces them.
- If the sidecar cannot be decoded, the photograph opens with defaults, is
  marked blocked, and writes are refused. It looks reset even though the file
  still holds the edits.
- If the catalog is not ready yet, the photograph opens with defaults and the
  sidecar is applied later, when the catalog arrives.
- The open path compares the editor's path with the library's path by exact
  string. Another spelling of the same file (symlink, `..`, a case-folding
  share) makes the save step do nothing, with no message.
- A variant id the sidecar no longer holds falls back to the file's first
  variant, so a duplicate can open with another variant's edits.
- Three functions read a sidecar for different callers. A fix to read
  precedence reaches one of them, not all.
- Nothing in the window says whether the open photograph's edits reached disk.

## Solution

One rule, enforced in one place: **a photograph never opens while the previous
one has edits that are not on disk.** The open path saves, checks the result,
and refuses the open when the write fails, saying which photograph and why.
The current photograph and its edits stay on screen. The photographer can fix
the folder and retry, or choose to leave with the loss stated.

Around that rule:

1. **Write-through, not write-later.** An edit is written when the gesture
   ends, and at most 250 ms after the last change, whichever comes first.
   Navigation, workspace change, window blur, Copy Edits, ratings, flags and
   quit flush immediately. A crash or a power loss loses at most the last
   slider settle, never a completed crop, rating or paste.
2. **A saved photograph never shows defaults.** If its sidecar has edits the
   app cannot decode, the photograph opens read-only, with a banner that names
   the file and the reason, and with its last known developed frame as the
   stand-in. Defaults are shown only for a photograph with no stored edits.
3. **One reader.** One function decides what a photograph shows: the open
   record, else the sidecar's edits, else defaults. Every other caller goes
   through it.
4. **A save state on screen.** The window shows Saved, Saving, or Not saved
   with the reason, for the open photograph. It is a projection of the
   library's open record, not a second record.
5. **A trace for the next report.** `NEGS_SIDECAR_TRACE=1` logs every sidecar
   read, write, removal and refusal with the photograph, variant, reason and
   edit counts. A user who says "it reset" can send a log, and the cause is
   visible without driving the app.
6. **A measured wedding run.** One fixed 300-frame folder, one script of
   commands, one time record per stage. Speed is a number, not a feeling.

The pipeline, stage by stage. Each stage's target is unmeasured until ticket 04
records it with host, build mode and image size; no number below is a result.

| Stage | What the photographer does | Target (unmeasured) |
|---|---|---|
| Ingest | Open the folder; thumbnails fill in | First photo on screen before the second one is asked for |
| Cull | 1–5, P/X/U, arrows; duplicate and blur groups | The next frame is ready before the key press repeats |
| Correct | Exposure, white balance, crop, then Copy Edits and Paste Edits onto a selection | A paste onto 100 photographs ends before the photographer moves on, as one undo step |
| Polish | Film and paper, border, output tone, retouch on the keepers | A slider drag shows a frame for every pointer move at preview scale |
| Export | Batch, naming, destination, resume after a crash | Full-size export runs in the background; the UI stays live; resume skips finished files |
| Deliver | Open the export folder | One click, correct folder, no freeze |

## User Stories

1. As a wedding photographer, I want an edit to be on disk when I finish the gesture, so that a crash cannot take it.
2. As a wedding photographer, I want the next photograph to refuse to open while the last edits are unsaved, so that I never trade one photo's work for another's.
3. As a wedding photographer, I want a failed save to name the photograph and the folder, so that I can fix the permission or the disk.
4. As a wedding photographer, I want the current photograph to stay on screen when its save fails, so that I can retry without losing the state.
5. As a wedding photographer, I want a Saved / Saving / Not saved mark in the window, so that I know the state of the open photo without guessing.
6. As a wedding photographer, I want the mark to show why a save failed, so that the reason is in front of me, not in a log.
7. As a wedding photographer, I want a retry that works once the folder is writable again, so that a fixed permission is not a restart.
8. As a wedding photographer, I want to leave for another folder after a failed save, so that one bad photo does not trap the session, and I am told what was left behind.
9. As a wedding photographer, I want a sidecar write to be atomic, so that a power loss leaves the old edits, never half a file.
10. As a wedding photographer, I want to come back to a photograph and see exactly the edits I left, so that a second pass is a review, not a redo.
11. As a wedding photographer, I want the same photograph never to reload from disk when I click it again, so that my zoom, my history and my crop in progress stay.
12. As a wedding photographer, I want to go Library → Develop → Library on one photograph without a reset, so that culling and editing do not fight each other.
13. As a wedding photographer, I want a photograph whose sidecar I cannot decode to open read-only with a banner, so that it never looks reset and never gets overwritten.
14. As a wedding photographer, I want a defaults view to be labelled as defaults, so that I do not mistake a read failure for a lost edit.
15. As a wedding photographer, I want the last developed frame to stand in while the saved edits load, so that the screen does not flash the unedited photo.
16. As a wedding photographer, I want a missing variant to open as its own item or not at all, so that a duplicate never shows another copy's edit.
17. As a wedding photographer, I want Copy Edits and Paste Edits to cover my selection in one step, so that a matched set of 80 frames takes one command.
18. As a wedding photographer, I want a paste onto many photographs to be one undo step, so that a wrong paste is one key away from gone.
19. As a wedding photographer, I want Paste from Previous on the next frame, so that a quick sequence keeps its look without a copy step.
20. As a wedding photographer, I want edits applied from the strip's selection while Develop is open, so that I never leave the photograph I am judging.
21. As a wedding photographer, I want rows in the Library to show which photographs have edits, so that I can find the unfinished ones.
22. As a wedding photographer, I want a filter for edited, unedited, picked and rejected, so that the next pass has a short list.
23. As a wedding photographer, I want the next and previous photograph's preview ready before I press the arrow, so that stepping through 600 frames has no decode pause.
24. As a wedding photographer, I want prefetch to stop when I stop, so that a fast scrub does not fill memory with frames I skipped.
25. As a wedding photographer, I want the batch export to keep running while I edit, so that the day does not wait on the disk.
26. As a wedding photographer, I want the batch to resume after a crash and skip finished files, so that a long export is never restarted from zero.
27. As a wedding photographer, I want a failed export item to be listed with its reason, so that I can retry only those.
28. As a wedding photographer, I want the export card to preview the photograph on screen, so that a decision about crop and border is made on the right photo.
29. As a wedding photographer, I want ratings and flags saved on the key press, so that a cull pass is durable as I go.
30. As a wedding photographer, I want one keyboard path through cull, correct and export, so that my hands stay on the keys.
31. As a wedding photographer, I want the app to stay responsive with 1,200 frames in one folder, so that the day's work is possible at all.
32. As a wedding photographer, I want a log that explains a reset, so that I can report a real cause instead of a symptom.
33. As a maintainer, I want one open path for every way a photograph can open, so that a fix cannot miss a route.
34. As a maintainer, I want the flush rule at one seam, so that new commands inherit it instead of repeating it.
35. As a maintainer, I want a model test for each open route, so that a regression fails before the owner sees it.
36. As a maintainer, I want one read precedence, so that a new caller cannot invent a fifth answer.
37. As a maintainer, I want no sidecar schema change, so that older builds still read every file.
38. As the owner, I want to run 300 frames through the six stages and trust every step, so that a wedding is one pass.

## Implementation Decisions

- **One open path.** Every route that opens a photograph (strip click, grid
  double click, Return, Open Recent, drag and drop, step, restore at launch)
  reaches one method. It owns: flush the previous photo, verify, refuse on
  failure, read the new sidecar, apply, decide fit. A route that bypasses it is
  a bug, not a variant.
- **Route matrix, one test each.** The ticket lists the seven routes. Each gets
  a model test that edits A, opens B through that route, and proves A's edits
  are on disk first. A route with no test does not count as covered.
- **Flush before replace.** The editor's state is copied into the library and
  written before the editor state is replaced for the new photograph. The
  same-path check runs first, so the already-open photo takes no save-and-load
  round trip. The open path's flush is the authority; the save inside the
  library's own open stays as a cheap no-op safety net, and a test asserts it
  finds nothing to write after a successful flush.
- **Two kinds of refusal, not one flag.** `blocked` today means both "edits
  this version cannot read, never write" and "the write failed, try again".
  They become two states: `unreadable` (never write, read-only view) and
  `write_failed(reason)` (writes resume after a retry succeeds). A retry clears
  only `write_failed`. This is what makes tickets 01 and 02 testable at all.
- **Refusal, not a warning.** A failed write stops the open. The model keeps
  the current source, state, undo history and crop session. The window shows
  the failure with Retry and Stay here. An explicit "Open anyway" clears the
  editor state and says that the edits were not saved. The default is to stay.
- **Write-through.** The library keeps a coalescer, not an only-writer: 250 ms
  after the last change, and at the end of a continuous gesture (slider
  release, crop Done, tray Keep, paste, rating key). The write stays
  synchronous in the model; a sidecar is a few kilobytes. If a write is slow,
  it is a failing share, and the refusal above already covers it.
- **Path identity.** The library compares the open photograph and the editor
  source by canonical file identity, not by string. This removes the silent
  no-op where a second spelling of the same path skips the save.
- **One reader.** The read precedence lives in the library's open record
  builder. The functions that already read a sidecar for a caller without
  opening it (`opening_state`, `user_edits_of`) route through the same decode
  and the same failure rule. Order: editor state for the open photograph, then
  sidecar edits, then defaults only when the sidecar has no edits for the item.
  On a decode failure: read-only defaults view with the banner, stored edits
  untouched.
- **A missing variant is a failure, not a fallback.** When the sidecar has no
  variant with the requested id, the item opens read-only with a message. It
  never opens the first variant in its place.
- **A save does not reload the open editor.** The folder watcher's event for
  the app's own write must not replace the open state. The library already
  refuses a reload while edits are unsaved; the ticket adds the self-write case
  and a test.
- **Save state is a projection.** The library's open record already holds
  `opened`, `written`, `edited_at_open` and the refusal state. The model's save
  state is computed from it; no second tracker, no second clear.
- **Bulk edits stay one step.** Paste onto a selection keeps the existing
  behaviour: the open photograph in place, the others in their sidecars, one
  library undo step, one note with the count. No new bulk path.
- **Prefetch.** The strip asks the model for the next and previous item's
  cached develop and thumbnail ahead of a step. It is bounded to two items, is
  cancelled when the source changes, and reuses the existing preview cache and
  kept-develop store. No new decoder, no full-size read.
- **Export.** The journal, resume and per-item result list stay as they are.
  The open photograph's preview inside the export card is the current crop,
  which the working tree already does. The card never shows another photo's
  result in a batch that excludes it.
- **Trace.** One environment switch writes structured lines to stderr: photo,
  variant, action, byte count, edit count, reason. No pixels, no ratings, no
  comments. Off by default.
- **No schema change.** Everything above is behaviour and UI. The sidecar keeps
  its current shape and versioning. A build from before this spec still reads
  every file.

## Testing Decisions

Good tests check observable behaviour at the model and library seams: given a
sequence of user actions, the state on screen and the sidecar on disk are
correct, and a failure produces a message and no data loss. They do not reach
into private fields or assert call counts.

Seam 1 — the library over a temporary folder (existing pattern in the library
crate's tests):

- Edit a photograph, open another, open the first: its edits equal the edits
  written before the move.
- Make the folder read-only, edit, open another: the open is refused, the error
  names the photograph, the first photograph's edits are still in memory, and a
  retry after restoring write access saves them and clears the failure.
- A sidecar with edits from an unknown defaults version, or an unreadable
  group, opens read-only, writes nothing, and leaves the file byte-identical.
- A known defaults version with params this build does not map still writes
  those keys back untouched.
- A sidecar with no edits opens with defaults and reports no problem.
- An item whose variant id is missing opens read-only; it does not open the
  first variant.
- Paste edits onto 50 items: all 50 sidecars carry them, the open photograph
  shows them, and one undo restores all 50.
- The app's own save event does not replace the open photograph's state.

Seam 2 — the editor model over the same folder (existing lifecycle tests):

- The route matrix: strip click, grid double click, Return, Open Recent, drop,
  step, launch restore. Each edits A, opens B through that route, and finds A's
  edits in its sidecar first.
- A second spelling of the open path (a symlink to the folder) still saves.
- The same item opened twice in a row does not change the undo stack, the
  source generation, or the fit.
- The save state moves clean → due → writing → clean on one edit, and to failed
  with the reason on a refused write.

Seam 3 — the wedding run, manual and measured:

- 300 frames in one folder, warm build, release profile. Record host, image
  size, preview scale, and per-stage wall time: grid fill, cull stepping,
  paste onto 100, export all. Numbers go in the ticket, not in the spec.
- The owner runs the same folder and confirms the screen: no reset on return,
  the save mark, a refused open in a read-only folder, and a resumed batch.
  The agent does not drive or screenshot the app.

A test that only UI automation could run stays unrun and is reported as such.

## Out of Scope

- A catalog database, a second mark store, or any store beside the `.negs`
  sidecar.
- Cloud sync or collaboration.
- New image processing, new decode paths, or a change to export bytes.
- macOS and Windows.
- Auto-tagging, face grouping, or scene detection.
- A queued background writer process. The write stays in the model.
- History across photographs, or across launches.

## Further Notes

- The strongest complaint here is trust, not speed. A photographer will accept
  a slow first frame; they will not accept a lost crop. The refusal rule is
  therefore the first ticket, and nothing else ships before it.
- No reproduction exists yet for the reported reset. The route matrix is the
  reproduction: seven routes, seven tests. A fix that passes six is not the
  fix. The trace covers what the tests cannot reach, such as another app's
  write or a share that drops an event.
- The 250 ms window is a compromise: zero would write on every slider tick and
  wear the disk for no gain, one second is long enough to lose a gesture. The
  gesture-end flush is what makes the window safe in practice.
- The trace is the cheapest diagnostic in this spec. Every "it resets" report
  so far ended in a guess because the app kept no record of which path read,
  wrote or refused. With the trace, the next report is evidence.
- The view-preservation work already in the working tree (fit, zoom and pan per
  photograph; no reopen of the open photo; export card view restore) is the
  first half of the return story. Ticket 02 covers the rest.
