# 01: Durable edits: flush, refuse, save state

Spec: [`docs/specs/wedding-pipeline.md`](../../specs/wedding-pipeline.md)

**What to build:** An edit is on disk when its gesture ends. No photograph
opens while the previous one has unsaved edits. A failed write stops the open
and names the photograph and the folder. A retry works once the cause is
fixed. The window shows Saved, Saving, or Not saved with the reason.

**Blocked by:** None (start here)

**Status:** ready-for-agent

- [ ] The open path saves the previous photograph and checks the result before
      it replaces the editor's state.
- [ ] A failed save refuses the open. The current photograph, its edits, its
      undo history and a crop in progress stay. The message names the
      photograph and the reason.
- [ ] The refusal offers Retry and Stay here. An explicit Open anyway clears
      the editor state and says the edits were not saved.
- [ ] The blocked state is split: an unreadable sidecar never writes; a failed
      write writes again after a retry succeeds. One flag no longer means both.
- [ ] Retry clears the failed-write state and saves the same state it refused.
- [ ] A save runs at the end of a continuous gesture: slider release, crop Done,
      tray Keep, rating key, flag key, paste, reset, duplicate.
- [ ] The time-based save is 250 ms after the last change, and navigation,
      workspace change, window blur, Copy Edits and quit flush at once.
- [ ] The open path's flush is the authority; the library's own save inside an
      open finds nothing to send after a successful flush.
- [ ] The open photograph's path is compared to the library's by file identity,
      so a symlink or an equivalent spelling still saves.
- [ ] The window shows Saved, Saving, or Not saved with the reason for the open
      photograph.
- [ ] `NEGS_SIDECAR_TRACE=1` writes one line per sidecar read, write, removal
      and refusal: photograph, variant, action, bytes, edit count, reason.
- [ ] Route matrix, one failing test per route before the fix: strip click,
      grid double click, Return, Open Recent, drag and drop, step, launch
      restore. Each edits A, opens B through that route, and finds A's edits in
      its sidecar.
- [ ] Model test: edit A in a read-only folder, open B; the open is refused,
      A's edits remain, a retry after write access returns saves them.
- [ ] Model test: a symlinked folder path still saves.
- [ ] Model test: the save state moves clean → due → writing → clean, and to
      failed with the reason on a refused write.
- [ ] The sidecar shape and version are unchanged.

**Notes:** The library already writes atomically and already saves the previous
photograph on open. The gap is that a failed save does not stop the open, the
window says nothing about the save state, and `blocked` makes a retry
impossible. Keep the write in the model; do not add a writer process.
