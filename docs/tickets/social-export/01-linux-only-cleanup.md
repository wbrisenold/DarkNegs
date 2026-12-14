# 01: Finish Linux-only cleanup

Spec: [`docs/specs/social-export.md`](../../specs/social-export.md)

**What to build:** Finish the Linux-only tree so the app, the shared core, CI
and the docs have one target. Remove the last dead macOS, Windows, GTK, web,
Android and vendor paths. Keep FlashRaw as the only RAW developer and rawler as
metadata-only. Do not change the film maths or the current export bytes.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] No macOS, Windows, GTK `linux/`, web, Android or `vendor/` source,
      dependency, workflow, build command or first-party platform branch remains
      in the app or the shared core.
- [ ] FlashRaw develops every RAW. Every saved decoder name maps to FlashRaw.
      rawler is used only for TIFF/EXIF metadata and is described that way in
      the docs and notices.
- [ ] ADR-0001 carries the amendment for the wider cleanup. README, AGENTS,
      STATUS, architecture, development and the social design name Linux only.
- [ ] `./bin/tpl build` and `./bin/tpl check` pass, and the Linux binary is
      produced. Existing sidecars load unchanged.
- [ ] The film maths and current export bytes are unchanged. No second sidecar
      field or migration is added.
- [ ] Unrelated local work, including the app canvas change, is preserved.

**Notes:** This ticket closes the cleanup already started; it does not re-add
GTK, wasm, Android or `vendor/`. The owner screen check is ticket 14; a build is
not a screen pass.
