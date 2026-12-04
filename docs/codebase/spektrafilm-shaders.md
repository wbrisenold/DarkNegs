# spektrafilm-shaders

Shader sources by backend: `wgsl/` for the wgpu path, `metal/` and `cuda/` for
the ports of the same work. There is no Rust crate here and no `Cargo.toml` —
the files are data compiled by the backends in `spektrafilm-gpu`.

- A shader edit belongs in the same change as the backend code that compiles it.
  A mismatch is not a compile error in Rust: it surfaces as a pipeline-creation
  failure at runtime.
- `TODO(intel)` in `wgsl/ref_blur_iir_rows.wgsl` records an unverified pipeline
  limit on Intel/AMD GPUs. Leave it while the check has not been run on that
  hardware.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-shaders/**/*.rs` change, though the tree currently holds no
Rust source.
