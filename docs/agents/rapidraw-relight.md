# RapidRAW Relight: the upstream this port follows

Negs' Relight (`crates/negs-relight`) is a behaviour-for-behaviour port of the
Relight tool in [CyberTimon/RapidRAW](https://github.com/CyberTimon/RapidRAW).
That repository is the **upstream for the shading rules**, the way
`flashraw` is the upstream for RAW decoding: when RapidRAW changes how a light
is attenuated or how a cone feathers, this port follows, rather than drifting
into its own look.

RapidRAW is AGPL-3.0. It is a reference, never a dependency: no file from it is
copied into this repository or linked into a build. Keep it that way — compiled
or copied AGPL code would relicense the whole app. The port is written from the
documented behaviour and the two files below, and the tests in
`crates/negs-relight/src/lib.rs` are the executable record of that behaviour.

## The pin

```
repository  https://github.com/CyberTimon/RapidRAW
commit      38903c114ae2f5fbea81e8a4a8b6b51919af3291  (main, 2026-12-01)

src-tauri/src/effects/relight.rs     sha256 2c240c7fcc52db748f91ad5e914bce03bdbadbf8091b7be4944aac3a752229d5
src-tauri/src/shaders/relight.wgsl   sha256 fbecae225a3be65ce3584c361317a2f762efd20453bddb2fbd0814dd1458de07
```

`scripts/check_rapidraw_relight.py` holds the same pin and is the source of
truth for it; this page is what a reader needs to understand the mapping. The
script also checks that the formulas below still exist in our crate, so a
refactor that quietly drops one fails instead of drifting.

## What maps to what

`relight.rs` packs one 16-float uniform per light and `relight.wgsl` shades with
it. Our mirror is `crates/negs-relight/src/params.rs` (the same settings),
`gain.rs` (the shader) and `prep.rs` (where the gain is applied).

| RapidRAW | Negs |
| --- | --- |
| `relightEnabled`, `relightNormalMap` | `Params::enabled`, `RuntimeParams::relight_map` |
| `relightAmbient` → `ambient_gain = exp2(ambient/50)` | `2f32.powf(ambient / 50.0)`, the gain's starting value |
| `relightSoftness / 100` | `softness / 100`, in `max((N·L + s) / (1 + s), 0)` |
| `relightShine / 100`, `pow(N·H, 8 + 56·(1 - s)) · shine · 2` | same exponent and factor in `Gain::compute` |
| `intensity / 100 · 4 / luminance(colour)` | `4 · intensity/100` times a colour normalised by luminance (`color::light_colour`) |
| `radius = 0.05 + falloff/100 · 1.45` | same, from `Light::falloff` |
| `atten = r² / (r² + dist²)` | same, a soft saturation rather than an inverse square |
| point/spot depth `depth/100 · 1.25 − 0.25` | `0.25 − 1.25·depth/100`, the sign turned: our +Z points at the camera |
| spot half angle `5 + cone·0.8` degrees, `feather · half` | same, `5.0 + 80.0 · cone/100` |
| `smooth_step(outer, inner, cos_beam)` | `smoothstep(outer, inner, cos_beam)` |
| shadows: 64-step ray march, blocked band `0.01…0.3` | `shadow_plane`: 24 steps, the same band and blur |
| directional `(cosA·cosE, −sinA·cosE, −sinE)` | same with `+sinE`, because our normals point **+Z** toward the camera and RapidRAW stores the opposite Z |
| output `pixel · max(gain, 0)` | the same multiply on the linear scene |

## Where the port deliberately differs

- **The surface.** RapidRAW shades a MoGe-2 normal map. Negs has no normal
  model: `Relight.surfaceMap` derives a normal from the Depth Anything depth
  estimate, scaled so the steepest tenth of the gradient reads as 55°. This is
  the visible difference — expect lit depth edges and haloes at subject
  boundaries that RapidRAW's real normals do not produce.
- **Placement.** Negs multiplies the linear scene before Prep and the film
  model; RapidRAW multiplies its developed image. The print curve compresses
  the gain, so the same Intensity reads stronger in RapidRAW.
- **The surface plane.** RapidRAW subtracts the depth map's own Z from the
  lamp distance; Negs distances the lamp from a flat plane and reads the map
  only for normals. Falloff across a stepped scene therefore differs.
- **Shadow ray count** and the guided-filter merge of normals are not ported.

## When RapidRAW updates Relight

1. `python3 scripts/check_rapidraw_relight.py --fetch` — reports whether the
   pinned files changed and by how much (it prints the new hashes).
2. Read the upstream diff for those two files. The script's constants are the
   checklist for what the port mirrors.
3. Change `crates/negs-relight` to match, add or adjust a test in its `lib.rs`
   for each behaviour that moved, and run the crate's tests (headless, CPU).
4. Bump the pin in this page and in the script together, so the next check
   starts from the new commit.

A RapidRAW change to the *normal-map generation* is not followable here until
Negs gains a normal model; record it under "deliberately differs" instead of
approximating it with a depth gradient in a new way.
