# Linux productization checklist

Goal: ship Negs as a reliable Omarchy/Arch photo editor with GPU previews,
persisted edits, working masks, and harness evidence.

## Build safety

- [x] Add one-Cargo-worker policy.
- [x] Add nonblocking warm-build lock.
- [x] Add build-policy regression gate.
- [x] Stop and audit any build started outside warm-build gate; no build processes remain.

## Omarchy UI

- [x] Add first Omarchy theme variant to shared theme model.
- [x] Review theme tokens and menu persistence; Omarchy uses existing persisted theme key and menu path.
- [ ] Apply theme to main shell, inspector, library, export, and masks surfaces.
- [x] Test theme in isolated Wayland harness; selected Omarchy from View > Theme.
- [x] Capture fresh README screenshots in harness; `/tmp/negs-ui-session-omarchy/out/README-omarchy.png`.
- [ ] Write theme report with screenshots and component rules.

## GPU preview

- [x] Confirm AMD Vulkan adapter is visible (`1002:67ef`).
- [x] Require wgpu for Linux engine helper; no silent CPU fallback.
- [x] Finish serialized release build.
- [x] Render a photo in isolated Wayland harness with AMD selection.
- [x] Record backend and adapter evidence from runtime logs; engine reported `backend="wgpu (GPU)"`.
- [ ] Confirm preview slider changes stay asynchronous and cached.

## Arch package

- [x] Add helper, exporter, data, and launcher to Arch package layout.
- [ ] Build package in clean Arch environment.
- [ ] Verify installed paths, desktop entry, MIME types, and model paths.
- [ ] Launch installed package in isolated Wayland harness.
- [ ] Add package validation to Arch CI.

## Masks and models

- [x] Add Buffalo model manifest and local model discovery.
- [x] Wire People mask inference path.
- [x] Add SCRFD, landmark, embedding, and raster contract tests.
- [ ] Validate Buffalo outputs against real model files.
- [ ] Test Masks page in isolated Wayland harness.
- [ ] Persist generated mask rasters and reopen photo to verify them.

## Regression and handoff

- [ ] Run focused Rust tests for changed crates.
- [x] Run `./bin/tpl build` once, serially; release app and helper built successfully.
- [x] Run `./bin/tpl check`; 29 checks passed.
- [x] Run `git diff --check`.
- [x] Record harness commands, screenshots, and results.
- [ ] Review dirty tree before commit or push.
