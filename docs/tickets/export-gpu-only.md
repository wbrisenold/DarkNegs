# Ticket: make Fast export GPU-only and usable

## Problem

Fast export selects AMD WGPU, then silently reruns tiled work on `CPU (rayon)`
when GPU tile submission, capacity admission, or completion fails. A 24 MP CR3
was observed exporting for minutes with roughly eight CPU cores busy and no
meaningful GPU load. The export log proved both facts:

```text
using wgpu GPU backend
pipeline: start backend="CPU (rayon)"
```

This makes Fast export unusable and violates the user-facing meaning of
`Fast (GPU)`.

## Scope

- Fast export must run every film tile on the selected GPU.
- Fast export must never call the CPU tile renderer as a fallback.
- GPU capacity and submission decisions must choose a safe tile size before
  rendering, not discover failure after work starts.
- A GPU device loss or unsupported effect must stop the export with a clear
  error naming the cause and photo; it must not produce a misleading CPU export.
- Reference export remains the explicit CPU/64-bit option.
- Preserve export quality, metadata, atomic staging, and sidecar behavior.

## Acceptance criteria

- [ ] A Fast export log contains `using wgpu GPU backend` and every rendered
      tile reports `wgpu`; no `CPU (rayon)` appears anywhere in the export log.
- [ ] A Fast export with a 24 MP RAW completes on the AMD Polaris11 test host
      without CPU tile fallback and with a measured GPU render stage.
- [ ] GPU tile size derives from the backend's admitted film-chain working set;
      no hard-coded tile size may exceed that admission limit.
- [ ] GPU submission, completion, device-loss, and capacity errors propagate to
      the export result and progress card. No `unwrap_or_else(CpuBackend)` or
      equivalent fallback remains on the Fast path.
- [ ] The export progress card marks the photo failed with the actual GPU error
      and leaves no partial destination file.
- [ ] A focused regression test proves Fast export rejects a simulated GPU tile
      failure instead of invoking `CpuBackend`.
- [ ] `./tests/export_pipeline.sh`, `./tests/edit_persistence.sh`,
      `python3 scripts/check_build_policy.py`, and `git diff --check` pass.
- [ ] The rebuilt app is exercised in the isolated headless Sway harness with
      a real Fast export; record command, photo dimensions, backend, tile count,
      render time, total time, and GPU evidence here.

## Evidence

- GPU adapter: AMD Radeon RX Series, RADV POLARIS11, Vulkan, 3072 MiB budget.
- Observed export: 24 MP CR3, tiled Fast export, approximately 8 CPU cores busy.
- Existing code path: `crates/spektrafilm-core/src/tiled_export.rs`
  `run_tiled_tiles` calls `cpu_tile_outcome` when GPU submission or completion
  returns no result.
- Related selection: `crates/negs-app/src/engine.rs` and
  `crates/spektrafilm-gpu/src/lib.rs`.

## Status

`in-progress` — tile budget was reduced and rejection logging was added, but
the acceptance criteria are not met until Fast export has no CPU fallback.
