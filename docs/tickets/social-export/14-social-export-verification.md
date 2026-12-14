# 14: Owner verification

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Verify the complete Linux workflow on the owner's machine.
The owner opens `app/target/release/Negs`, adds a Library selection, crops one
photograph to a format, reorders two Slides, adds text, exports and compares
the canvas with the files. The agent does not drive or screenshot the app.

**Blocked by:** 10, 11, 12

Video (ticket 13) has its own check. This still-photo workflow does not wait for
it.

**Status:** ready-for-human

- [ ] `./bin/tpl build` and `./bin/tpl check` pass on the final tree. The
      existing Photos single and batch export results are unchanged.
- [ ] Model tests cover format pixels, one-crop fit, preview/export bitmap,
      project store/backup, names/captions/stale files, missing photo/font and
      cancel.
- [ ] The owner opens the Linux build and completes the workflow: Library
      selection → Carousel → crop one photo → reorder → text → export.
- [ ] The owner compares the exported files with the canvas at 1080 width and
      checks that Photo crop changes appear in Develop and every export.
- [ ] The owner runs one Photos single export and one Photos batch to confirm
      the first mode still behaves.
- [ ] The owner confirms the empty project, mode switch, project reopen and
      missing-file warning.
- [ ] The agent reports any check that needs UI automation as unrun. A green
      build or CI result is not a screen pass.

**Notes:** This ticket is the human gate. Work it only after the implementation
tickets are accepted.
