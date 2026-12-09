# Referent colours on AgX's tone map

**Question.** Can Negs take the colours from Referent (Cullen Kelly's viewing
LUT) and keep Blender AgX's tone map, exposing the combination as a new Tone
Map mode?

**Answer.** Yes. Referent is a display rendering transform that bundles tone and
colour, so its output cannot simply be stacked under AgX — that would render the
image twice. It can, however, be split: evaluate the LUT on the scene pixel,
then take its hue and give it AgX's luminance and saturation. That keeps
Referent's hue mapping while AgX owns contrast, shoulder, toe and the
saturation level. The transform is measured below: the
installed V2 LUT's neutral axis is strictly monotone (0 reversals in 2049
samples), which is exactly what that rescale needs.

## What Referent is

Referent is a free viewing LUT from Cullen Kelly Color: "a viewing LUT designed
to produce a finished image in a single step, similar to how a film print
does", shipping as "a complete matched set of camera-specific LUTs — one for
every major log format — plus a DaVinci Wide Gamut version for Resolve"
([cullenkellycolor.com/toolkit/referent](https://cullenkellycolor.com/toolkit/referent)).

It is a **display transform**, not a look: its output is a finished Rec.709 /
BT.1886 image, so its tone curve is part of the product, inseparable from the
colour.

## What is installed on this machine

DaVinci Resolve LUT folder, `Luma Production LUTs/Viewing and Output/Referent/`
(16 `.cube` files plus `Referent.alf4c` / `.aml`):

| File | Grid | Size | Input |
|---|---|---|---|
| `Referent_V2_LogC3_to_Rec709_BT1886_65.cube` | 65³ | 9.4 MB | ARRI LogC3 / AWG3 |
| `Referent_V2_LogC3_to_Rec709_BT1886_33.cube` | 33³ | 1.3 MB | ARRI LogC3 / AWG3 |
| `Referent_DWG_to_Rec709_v1.0.cube` | **144³** | 111 MB | DaVinci Wide Gamut |
| `Referent_LogC4_to_Rec709.cube` | 33³ | 1.3 MB | ARRI LogC4 / AWG4 |
| `Referent_FilmicBase_v1.0_LogC3_to_Rec709_BT1886_65.cube` | 65³ | 9.4 MB | user derivative, not original |
| others (S-Log3, C-Log2, F-Log2, BMD Gen5, Apple Log, …) | 33³ | 1.3 MB | per camera |

A second copy of the LogC4 LUT sits at
`~/Keystone-v1.5/v15/resources/Referent_LogC4_to_Rec709.cube`. There is no
other Referent on the drive; the DWG variant the request mentions is the
`Referent_DWG_to_Rec709_v1.0.cube` above.

A V2 file's own header states its contract:

```
# Referent V2 ODT
# Derived from the user-supplied Referent LogC3 -> Rec709/BT.1886 transform.
# Input: ARRI LogC3 / AWG3
# Output: Rec.709 / BT.1886
# Neutral tone response preserved; boundary colors use smooth display-volume reconstruction.
```

## The DWG variant's input transfer

`Referent_DWG_to_Rec709_v1.0.cube` (144³) is the pack's only DWG file; the 13
camera files beside it are 33³ and named by camera log. It has no header
comments, so the input was measured on its neutral axis. At code 0.336 the
cube gives 0.3827, the display value the 33³ LogC3 cube gives at
`logc3(0.18)` = 0.391, and 0.336 is the DaVinci Intermediate encoding of 0.18.
The two cubes agree on neutral tone across 0.02–16 scene-linear, so the input
is DaVinci Wide Gamut primaries with the DaVinci Intermediate transfer over
[0, 1]; the output is Rec.709 / BT.1886, as the camera LUTs' output.

That space is generated: `COLOURSPACES` carries "DaVinci Wide Gamut" with
`Cctf::DaVinciIntermediate`, and the save dialog offers it as an export space,
so a 16-bit TIFF exported in it is the file Resolve wants for this LUT.
`referent.rs` still resolves only the LogC3 file.

## Which version to use

The mode resolves **`Referent_LogC3_to_Rec709.cube`**: the original Referent
LogC3 / AWG3 viewing LUT (33³, Rec.709 / BT.1886). Its neutral axis was
measured to be the same response as the V2 65³ file (0.0997 at scene 0.18),
and it is the undistilled transform the V2 derivatives were generated from.
Nothing else is picked up unless `NEGS_REFERENT_LUT` names a file.

The comparison below is what led to this choice; it also records why the V2
65³ derivative and the LogC4 / DWG variants were not used.

**`Referent_V2_LogC3_to_Rec709_BT1886_65.cube`.** Reasons, in order:

1. Its input encoding (ARRI LogC3 EI800 + the sRGB→AWG3 matrix) is already
   implemented *in this repository's history* — `referent.rs` at `1ffc2fda^`,
   removed in `1ffc2fda` — so the number of new, untested transforms is zero.
2. 65³ is 8× the samples of the 33³ camera LUTs, at 9.4 MB, and it is the
   newest (V2) neutral response.
3. The DWG variant samples best (144³) but is 111 MB on disk / 36 MB as an f32
   table, for a gain this pipeline cannot use while the LUT is sampled once per
   pixel. Its space now exists (generated `COLOURSPACES`, DaVinci Intermediate
   curve), so only `referent.rs`'s variant table stands in the way.
4. LogC4 is the newest ARRI encoding but ships only at 33³.

DWG and LogC4 stay easy to add later: the mode needs one `encode` function and
one `SRGB → primaries` matrix per variant, nothing else.

## What the two transforms actually do

Measured from the installed V2 cube and from the repo's own
`data/agx/agx_base_srgb_57.bin` (scene-linear sRGB grey → display-linear
Rec.709; Referent path = AWG3 → LogC3 → LUT → 2.4 decode; AgX path =
`agx_blender::blender_agx`):

| Scene Y | Referent V2 | Blender AgX |
|---|---|---|
| 0.00 | 0.0000 | 0.0000 |
| 0.10 | 0.0372 | 0.1990 |
| 0.18 | 0.0996 | 0.3241 |
| 1.00 | 0.5107 | 0.6953 |
| 4.00 | 0.8373 | 0.9148 |
| 16.0 | 0.9590 | 1.0000 |
| 64.0 | 0.9889 | — |

Referent sits about 1.7 stops darker than AgX at middle grey and reaches 0.99
at 64 scene-linear rather than clipping. Its neutral axis is neutral: at 0.18
the RGB spread is 0.0002.

Colour, same inputs (display-linear Rec.709):

| Patch (scene sRGB) | Referent V2 | Blender AgX |
|---|---|---|
| red `(0.5, 0.02, 0.02)` | `0.182, 0.005, 0.001` | `0.686, 0.087, 0.061` |
| green `(0.02, 0.5, 0.02)` | `0.031, 0.265, 0.051` | `0.188, 0.555, 0.123` |
| blue `(0.02, 0.02, 0.5)` | `0.001, 0.014, 0.101` | `0.050, 0.128, 0.636` |
| skin `(0.45, 0.28, 0.20)` | `0.269, 0.164, 0.120` | `0.541, 0.421, 0.359` |

The primaries reading is the one that matters: Referent holds far more chroma
and a different hue rotation than AgX's inset/outset pair, so "Referent
colours, AgX tone" is a visibly different mode from either transform alone,
not a subtle variant.

Monotonicity over the whole neutral axis (2049 samples of the LUT's diagonal):
0 reversals, minimum 0.0, maximum 0.98891. The curve is therefore invertible,
which the rescale below relies on for the shadows.

## The transform

For a scene-linear sRGB pixel **c** (unclamped, as `spektrafilm_io` returns
it), at exposure gain *g* = 2^EV:

1. **Referent path.** `awg3 = M_srgb→awg3 · (g·c)`;
   `code = logc3_ei800(awg3)`;
   `display = cube.sample(code)`;
   `r = max(display, 0)^2.4` (BT.1886 EOTF, not the BT.709 OETF — inverting
   the wrong one shifts the RGB ratios and therefore the colour);
   `Y_r = 0.2126 r_R + 0.7152 r_G + 0.0722 r_B`.
2. **AgX path.** `a = agx_blender::blender_agx(c)` — the existing, referenced
   function, unchanged. `Y_a` = its luminance.
3. **Transplant.** Scale `r` to AgX's luminance, `r' = r · (Y_a / Y_r)`, then
   work in OKLab: keep `r'`'s hue angle `h`, take AgX's chroma `C_a` and
   lightness `L_a`, rebuild the colour, and scale the linear result back to
   `Y_a`. Falls back to `a` when `Y_r ≤ 1e-6`, `C_r` is zero, or a value is
   non-finite.
4. Encode the output space once, as every look already does.

This is the same shape as the removed `referent::apply_color_only`, which
rescaled to the *source* luminance; the change is that the luminance now comes
from AgX and the chroma distance is AgX's too. OKLab keeps hue and chroma on
independent axes, so taking one from each transform does not mix them, and the
final scalar makes the luminance exactly AgX's.

Two consequences worth stating up front:

- Every pixel, neutral or coloured, lands on AgX's tone curve with AgX's
  saturation. Referent contributes the hue rotation each colour receives, not
  its chroma; that is what makes the result look like AgX in strength while
  keeping Referent's colour relationships.
- The exposure *g* only chooses which part of the LUT is sampled; its luminance
  is divided out again, and only the hue survives the transplant, so EV
  placement does not double-apply.

## Where it lands in the code

| Piece | Location |
|---|---|
| Mode enum | `crates/spektrafilm-core/src/params.rs:769` `RenderLook`; `replaces_output_transform` at `:807` must include it, which already forces the CPU path and disables the gamut compressor (`pipeline.rs:1401`) |
| Look application | `crates/spektrafilm-core/src/pipeline.rs:1136` and `:1415` — the two `BlenderAgxBase` branches |
| LUT loading | revive `load_cube` from `1ffc2fda^:crates/spektrafilm-core/src/referent.rs` (cached, mtime-checked) |
| Look label | `macos/Sources/NegsApp/PrintLabel.swift:106` `RenderLook`, `menuTitle` at `:129` |
| Sidecars | aliases `referent_color_only` / `referent_output` already parse and fall back (`params.rs:792`); reusing one keeps old files loading |
| Attribution | `NOTICE` + a `docs/` note; no licence file in `macos/ThirdPartyLicenses` because nothing is vendored |

GPU: the wgpu/CUDA backends lost their Referent path in `1ffc2fda`. Since the
mode sets `replaces_output_transform()`, it renders through the CPU look stage
like the other AgX modes do, so a GPU kernel is an optimisation, not a
requirement for a first version.

## Licensing — the one hard constraint

Referent is free, but it is a third-party commercial product, not an
open-source asset. That means:

- **Do not bake it into a `.bin` table in `crates/spektrafilm-core/data/`.**
  Blender's AgX tables are vendored because Blender is GPL and the provenance is
  recorded in `macos/ThirdPartyLicenses/Blender-AgX-GPL.txt`; Referent has no
  such grant.
- **Do not ship the `.cube`.** Load it at runtime from the user's machine, as
  the removed code did: bundle-beside-the-app first, then the standard Resolve
  path `/Library/Application Support/Blackmagic Design/DaVinci Resolve/LUT/Luma
  Production LUTs/Viewing and Output/Referent/`.
- CI, packaging and public builds must work without it — the mode reports the
  missing-LUT error rather than failing to develop.
- The path is resolved, never written into a sidecar, so a sidecar stays
  portable between machines that each have Referent installed.

## Open decisions

1. **Name.** `AgxReferent` / `blender_agx_referent` reads as what it does;
   reusing `referent_color_only` avoids a new sidecar value but no longer
   describes the mode.
2. **Exposure placement.** Fixed at 0 EV (scene-linear 0.18 lands on the LUT's
   LogC3 0.18) versus the old `exposure_ev` choosing a better LUT range. Fixed
   is simpler and matches how AgX is evaluated today.
3. **Look interaction.** Blender's AgX contrast looks are applied in AgX Log
   *before* the formation table. In this mode they would apply after the
   transplant, which is not the same thing; the first version should disable
   them (or apply them to the AgX tone only) and say so in the menu.

## Verdict

Feasible, original-research-free, and about one engine module plus a menu
entry: the LUT loader and the LogC3 encode both exist in this repo's history,
AgX's tone already exists as a function, and the only new arithmetic is a
luminance ratio. The work is roughly: revive `referent.rs` (loader + LogC3
encode), add the mode to `RenderLook`, branch it in the two pipeline sites, add
the Swift menu label, and write tests against the measured table above.
