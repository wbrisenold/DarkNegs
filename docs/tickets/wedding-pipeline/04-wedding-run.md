# 04: The wedding run: trace and measured pass

Spec: [`docs/specs/wedding-pipeline.md`](../../specs/wedding-pipeline.md)

**What to build:** One fixed 300-frame folder and one scripted pass through
Ingest, Cull, Correct, Polish, Export and Deliver. Record the wall time of each
stage, confirm that no edit is lost, and have the owner run the same folder on
screen.

**Blocked by:** 01, 02, 03. Cull numbers from 05 join the same record when 05 lands.

**Status:** ready-for-agent

- [ ] The 300-frame folder is one the owner supplies, or a fixture folder that
      the owner approves. No personal photographs go into the repository.
- [ ] The pass: open the folder, cull 50 frames with keys, copy and paste edits
      onto 100, crop and polish 10, export all, reopen the folder.
- [ ] Each stage's wall time is recorded with host, build mode, image size and
      preview scale. The spec's targets are checked against these numbers; a
      target with no number stays unmeasured.
- [ ] The cull stage records 100 key presses: marks saved, next frame ready,
      and no key dropped.
- [ ] No photograph is reset between stages. A sidecar count before and after
      the pass is equal for every edited frame.
- [ ] A read-only subfolder in the run produces a refused open and a named
      reason, and no lost edit.
- [ ] A batch export is interrupted and resumed; the finished files are skipped
      and the count matches the queue.
- [ ] `NEGS_SIDECAR_TRACE=1` output for the pass is kept beside the numbers.
- [ ] The agent runs the same folder on screen in isolated headless Sway and
      confirms: no reset on return, the save mark, the read-only refusal, the
      resumed batch.

**Notes:** Numbers go in this ticket, not in the spec. A build, a test or a
 trace is not a screen pass; only the isolated Sway screen check counts.
