# README Gallery and Export Verification — 2026-12-18

## UI screenshots

- Harness: `tidynest/headless-wayland-harness`, revision `0096b1b`.
- Display: isolated headless Sway, 1600×1000, `WLR_RENDERER=gles2`.
- App: current `app/target/release/Negs` through `bin/negs`.
- Input: tracked sample `app/assets/samples/Morning Coast.jpg`, opened through a temporary no-space symlink.
- Fresh README captures: `develop-output-look.jpg`, `export-format.jpg`, and `export-done.jpg` under `docs/screenshots/readme/`.
- Captures show output-look choices, shared export format controls, and single-photo completion card. `export-done.jpg` reports 2.0 seconds for tracked sample.

## RAW export

- Input: local RAW `/home/ken/Pictures/PIC Imports/0K8A8982.CR3`; symlinked into isolated test workspace. No user photo added to Git.
- Harness used fresh temporary profile/cache and writable output folder.
- Output: PNG, 5464×8192, 704 tiles, approximately 57.7 MB.
- Look: AgX Blender Base; grain enabled; GPU backend reported `wgpu (GPU)`.
- Worker time: 47,964 ms; end-to-end time: 48,044 ms.
- Export progress dialog appeared; completion card remained visible after export.
- AgX Referent Hue with grain also completed; observed time was 2m07s. Its LUT finishing remains CPU work, so this result does not establish fast Referent export.

## Gates

- `./bin/tpl build`: passed; build freshness and launcher checks passed.
- `./bin/tpl check`: passed, 30/30.
- `tests/export_pipeline.sh`: passed.
- `tests/launcher_contract.sh`: passed.
- `python3 scripts/check_build_policy.py`: passed.
- `python3 scripts/test_cleanup_storage.py`: passed, 12 tests.
- `git diff --check`: passed.
- Host-desktop UI/export verification: not run; isolated harness result does not prove host launch behavior.
