# Third-party notices

## GPL-3.0 files

Some upstream and adapted files stay under GPL-3.0, only or later as marked.
They include
`crates/spektrafilm-core/src/post.rs`, `crates/spektrafilm-core/src/tone_curve.rs`,
`crates/spektrafilm-core/src/color_shaping.rs`,
`crates/negs-app/src/tone_graph.rs`, `tools/film_profiles/creator/upstream.py`,
`tools/film_profiles/creator/upstream_positive.py`, the Hoya filter curves in
`data/filters/colored/hoya/`, and the raw white-balance data described in
`docs/raw-white-balance.md`. Any other file whose header says GPL-3.0 or that
is marked as GPL-derived stays under that licence.

The GPL-3.0 text is in `LICENSE-GPL-3.0`. The rest of Negs is AGPL-3.0-only;
the combined work is distributed under AGPL-3.0-only. GPLv3 section 13 permits
the combination, and the GPL-3.0 parts keep their terms.

## Ponytail

- Source: <https://github.com/DietrichGebert/ponytail>
- Installed: `.agents/skills/ponytail/SKILL.md`, commit `2f9ecb8af28c4a9382bf2004710a1b1078dc1ffb`
- Licence: MIT, Copyright (c) 2026 DietrichGebert
- Text: `licenses/ponytail-MIT.txt`

## RTK

RTK is referenced by `docs/engineering/agent-policy.md` and is not vendored.
`scripts/rtk.sh` downloads the official release when RTK is missing. Its CLI is
Apache-2.0; the bundled engine is BUSL-1.1. See <https://github.com/rtk-ai/rtk>.

## Other skills

`.agents/skills/caveman` came with this repository before the template layer;
its source and pin are recorded in `skills-lock.json`.

## FlashRaw

- Source: <https://github.com/ybouane/flashraw>
- Licence: MIT OR Apache-2.0
- Role: the native RAW developer for every RAW file.

## rawler

- Source: <https://github.com/dnglab/dnglab>
- Licence: LGPL-2.1
- Role: TIFF/EXIF metadata support only; it is not a RAW developer here.

## Referent Viewing LUT

- Source: <https://cullenkellycolor.com/toolkit/referent>
- Creator: Cullen Kelly Color
- Bundled: `data/luts/referent/Referent_LogC3_to_Rec709.cube`, the original
  33³ LogC3 → Rec.709 cube, unchanged
- SHA-256: `a20ca07a6d19e64957f713fa643b9d1c170bbf5ca05fca5eab1c4db94d35d549`
- The download page calls Referent free. It ships as part of Negs with
  attribution; no endorsement is claimed.

## BHS Pro U2 Scope Views

- Source: [Resolve DCTL Toolkit](https://github.com/thehappycreative-dotcom/resolve-dctl-toolkit), version `1.2.0`, `BHS_Pro_U2_Scope_Views.dctl`
- Copyright: 2026 thehappycreative-dotcom
- Licence: MIT; full notice in `licenses/bhs-dctl-toolkit-MIT.txt`
- Adapted: U2 scope-view color transforms and gamut-warning thresholds in `crates/negs-app/src/overlay/u2_scope.rs`

## Freebuff and the Codebuff SDK

- Source: <https://github.com/CodebuffAI/freebuff>
- Inspected commit: `5a66e51fde20223f0e9192326a0711ac7d1688e0`
- Licence: Apache-2.0, Copyright CodebuffAI
- Adopted: workflow ideas for audit, context management, routing, evals and
the optional SDK adapter. No upstream TypeScript, model configuration or
runtime is vendored or executed.
- tmux: `scripts/tmux-agent.sh` adapts the bracketed-paste sequence from the
upstream tmux helpers; it is not a copied file.
- SDK contract: `docs/agents/sdk-adapter.md` pins package `0.10.7`; the SDK is
not installed or required.

Official support paths: [paid plans](https://freebuff.com/plans),
[advertising](https://freebuff.com/advertisers), and the
[Discord community](https://discord.gg/yXG3w7wxfs). As of 2026-12-10 there is
no official donation page; do not use an unofficial donation link.
