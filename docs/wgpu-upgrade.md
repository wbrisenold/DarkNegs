# wgpu upgrade: 24 to 31

Pin today: workspace `Cargo.toml` `wgpu = { version = "24", default-features = false }`
(lock 24.0.5, naga 24.0.0). Used by `crates/spektrafilm-gpu` (features
`wgsl`, `metal`) and `crates/spektrafilm-wasm` (`webgpu`, wasm32 only).
`windows/Cargo.toml` pins 24 in its own workspace.

Attempted 2026-12-09 on Linux x86_64 (Arch sandbox, rust 1.93.1). Result:
**reverted**. `spektrafilm-gpu` compiles against 31.0.1 after the edits below,
but the macOS Intel path cannot be built or tested from here and is known to be
type-incompatible.

## What 31 changes for this code

Edits that made `cargo check -p spektrafilm-gpu` pass on Linux:

- `wgpu::Maintain::Wait` is gone: `device.poll(wgpu::PollType::wait_indefinitely())`,
  which now returns `Result<PollStatus, PollError>`.
- `Instance::new` takes `InstanceDescriptor` by value; it has no `Default`, use
  `InstanceDescriptor::new_without_display_handle()`.
- `request_adapter` returns `Result`, not `Option`.
- `RequestAdapterOptions` gains `apply_limit_buckets` (set `false` to keep exact
  adapter limits).
- `request_device` takes one argument; `DeviceDescriptor` gains `default_queue`,
  `experimental_features`, `trace` (use `..Default::default()`).
- `on_uncaptured_error` takes `Arc<dyn UncapturedErrorHandler>`, not `Box<dyn Fn>`.
- `ShaderRuntimeChecks` gains fields (use `..Default::default()`).
- `PipelineLayoutDescriptor`: `bind_group_layouts: &[Option<&BindGroupLayout>]`,
  `push_constant_ranges` replaced by `immediate_size`.
- `PipelineCompilationOptions::constants` is `&[(&str, f64)]`, not a map.
- `get_mapped_range` and `get_mapped_range_mut` return `Result<_, MapRangeError>`.
- `SurfaceTexture::present` is gone; dropping the texture presents.
- `wgpu::hal::api::Vulkan` needs the wgpu `vulkan` feature (24 exposed it without).
- `Adapter::as_hal` takes one generic and a closure is no longer accepted:
  it returns `Option<impl Deref<Target = A::Adapter>>`.
- wgpu-hal 31 Vulkan accessors: `raw_physical_device()`,
  `shared_instance().raw_instance()`.

## Blockers

- **macOS Metal probe.** `metal_threadgroups` (`wgpu_backend.rs:139`) clones an
  `MTLDevice` out of wgpu and compiles MSL through naga to find per-pipeline
  threadgroup limits. wgpu-hal 31 no longer depends on the `metal` crate; it uses
  `objc2-metal`, and `as_hal` no longer returns the old closure. The probe needs
  a rewrite to `objc2-metal` plus naga 31's MSL API, and cannot be compiled on
  this workstation. `crates/spektrafilm-gpu/Cargo.toml` pins `metal = "0.31"` to
  match wgpu-hal; that pairing no longer holds.
- **wasm32 not installed** in the sandbox, so `spektrafilm-wasm`
  (`SurfaceTarget::OffscreenCanvas`, `Backends::BROWSER_WEBGPU`) is unchecked.
- **No GPU here.** The sandbox has `vulkan-swrast`, and this backend refuses
  software adapters, so no golden render and no parity run is possible locally.

## What a future attempt needs

1. Intel macOS toolchain: rewrite the Metal probe on `objc2-metal`, then build
   and package `x86_64-apple-darwin` through CI.
2. wasm32 target plus `web/build.sh` for the browser path.
3. Golden renders: all 496 references re-run on Metal and Vulkan, with a diff
   report that separates intended numerical change from regression.
4. Parity gates: the 12 MP meter test and the interactive preview-quality check
   on the Intel path, before and after.
5. Decide the `metal`/`objc2-metal` pin question, and whether Linux should keep
   the `vulkan` feature always on.
