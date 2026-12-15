# 02: A saved photograph never shows defaults

Spec: [`docs/specs/wedding-pipeline.md`](../../specs/wedding-pipeline.md)

**What to build:** A photograph whose sidecar has edits opens with those edits.
When the edits cannot be decoded, it opens read-only, with a banner that names
the file and the reason, and the stored edits stay untouched. Defaults show
only when the sidecar has no edits for that item. One function decides this for
every caller.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] One reader owns the precedence: editor state for the open photograph,
      then sidecar edits, then defaults only when there are none. The
      sidecar reads that serve callers without an open (`opening_state`,
      `user_edits_of`) route through it.
- [ ] A decode failure opens a read-only view with a banner, not a silent
      defaults view.
- [ ] The last developed frame stands in while the saved edits load, so the
      unedited frame does not flash.
- [x] The open photograph is never reloaded by a second open of the same item;
      its fit, zoom, pan, history and crop in progress stay. (In the working
      tree.)
- [x] Library to Develop and back keeps the open photograph's edits and view.
      (In the working tree, per-photo view cache.)
- [ ] The catalog-arrives-later path applies the sidecar edits without
      replacing anything the user made since the open.
- [ ] An item whose variant id the sidecar no longer holds opens read-only with
      a message. It never opens the first variant in its place.
- [ ] A save does not reload the open editor: the app's own sidecar write does
      not replace the open state, even when no edits are unsaved at that
      instant.
- [ ] Model test: a sidecar with an unknown defaults version, or an unreadable
      group, opens read-only, writes nothing, and leaves the file
      byte-identical.
- [ ] Model test: a known defaults version with params this build does not map
      still writes those keys back untouched.
- [ ] Model test: a sidecar with no edits opens with defaults and reports no
      problem.
- [ ] Model test: a missing variant opens read-only; the first variant is not
      opened.
- [ ] Model test: open the same item twice; the source generation, undo stack
      and fit do not change.

**Notes:** `blocked` already prevents overwriting edits this version cannot
read; ticket 01 splits it so a write failure stays recoverable. This ticket
makes the view honest and closes the remaining reopen paths. The view cache
already in the working tree is the base.
