# 03: Photos mode

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Move the current Export card body into Photos mode. Keep
Save Preview, single export, Export All, Reference/Fast, edge and pixels, bit
depth, colour space, quality, naming, preflight, the batch journal, progress,
cancel and existing-file policy. Remove the old card, batch card and export
modal as separate surfaces. Move Export LUT to its menu. The current export
behaviour and byte results do not change.

**Blocked by:** 02

**Status:** ready-for-agent

- [ ] Photos hosts `Job::Preview`, `Job::Export`, `Job::Batch` and
      `Job::Progress` through the existing `Choices`, `batch::Options`,
      `Journal`, `export_preflight` and `batch_view` contracts.
- [ ] Save Preview, single export, Export All, engine choice, edge and pixels,
      depth, colour space, quality, naming and existing-file policy are all
      reachable and keep their current defaults.
- [ ] Export LUT stays in the menu and works. The old Export card, batch card
      and "Export N Photographs" modal are gone.
- [ ] Preflight runs before a batch; a known bad file stops with its reason.
      Cancel stops after the current file and keeps finished files.
- [ ] Existing single and batch export tests pass unchanged; a byte-for-byte
      result on a fixed fixture is unchanged. `./bin/tpl build` and
      `./bin/tpl check` pass.
- [ ] The owner opens the app, runs one single export and one batch, and
      confirms the controls and progress.
