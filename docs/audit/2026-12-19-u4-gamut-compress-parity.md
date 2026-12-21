# BHS Pro U4 gamut compression

## Source behavior

`BHS_Pro_U4_Gamut_Compress.dctl` exposes Working Space (Rec.709 Gamma 2.4,
DaVinci Wide Gamut Intermediate, ACEScct), Amount (0–1, default 1), Threshold
(0.50–0.95, default 0.80), Reach (1.05–2.50, default 1.40), and Show Affected
(off). It converts selected working input to linear Rec.709 primaries, measures
each channel's distance from brightest channel, leaves distances below
Threshold unchanged, then applies DCTL's power-1.2 soft knee. Amount blends
original and compressed values. Output returns to selected working space.
Show Affected paints pixels magenta when summed channel movement exceeds
`0.002 * max(peak, 0.01)`.

## Negs pipeline

U4 uses `io.output_gamut_compress.algorithm = "bhs_u4"` and nested
`io.output_gamut_compress.bhs_u4` settings. Shared `OutputGamutCompress` runs it
at scan output stage, before output CCTF and before AgX/Referent custom looks.
Preview GPU, whole-frame CPU, tiled CPU, WGPU and CUDA use same algorithm and
controls. Custom-look paths retain U4 while bypassing other output gamut modes.
Sidecars and presets serialize controls through `RuntimeParams`; Output reset
owns all `io.output_*` controls.

## Parity checks

- Core tests pin defaults, neutral Amount identity, compression direction,
  Show Affected marker and sidecar roundtrip.
- GPU test compares resident WGPU preview with CPU scan for all working spaces,
  with Original Tone and Blender AgX.
- Tiled export regression compares whole-frame and tile outputs through Blender
  AgX with U4 enabled.
- Preview is GPU f32; reference export can run CPU f64. Small numeric rounding
  differences remain possible. Output encoding and bit-depth quantization also
  differ by design (preview display bytes versus requested export precision).

UI/harness and host results are recorded with task verification before release.

## Verification record

- `./bin/tpl check`: passed, 30 checks.
- Build: app source compiled into fresh `app/target/release/Negs`; final wrapper returned 1 at runtime-freshness handoff because existing PID 93446 still points to deleted executable. Left that user process untouched. Build emitted 1,602 `negs-app` warnings and 1,035 `negs-gpui` warnings.
- HGUI: launched canonical app in isolated Sway with clean profile and real `0K8A8982.CR3`; settled preview rendered. Then loaded a temporary sidecar selecting `bhs_u4` with Show Affected enabled; screenshot showed magenta affected regions, confirming active U4 rendering. HGUI input did not reach inspector controls, so direct control interaction remains unverified.
- Host UI: unverified. `ydotool`, `wtype`, and `grim` exist, but no `ydotoold` service is running; host gate requires working CUA input. No host app was launched blindly.
- Rust unit/integration tests: not run locally; repository `./bin/tpl test` routes app and shared-crate tests to CI. Added focused regression tests remain to run in CI.
- Independent read-only review: no concrete defects reported in DCTL math, CPU/WGPU/CUDA layouts, pipeline placement, or focused tests.
