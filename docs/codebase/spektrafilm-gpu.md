# spektrafilm-gpu

Where a render becomes device work. Three backends behind one `ComputeBackend`
trait: wgpu (default, the cross-platform path), CUDA behind the
`cuda-backend` feature, and a CPU reference that every other backend is checked
against. Also owns the pipeline cache, the capacity probe that falls back when a
device cannot hold a render, and the chroma-denoise kernels.

- **Depends on** `spektrafilm-math`; `wgpu` and `cudarc` are optional features.
- **Parity over speed:** a backend change must keep the CPU reference and device
  output matching. `cuda-backend` has known gaps, marked `TODO(cuda)` in
  `cuda_backend.rs`; leave the mark while the gap is real.
- **Shader sources** live in `crates/spektrafilm-shaders`; a shader edit belongs
  in the same change as the backend code that compiles it.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-gpu/**/*.rs` change.
