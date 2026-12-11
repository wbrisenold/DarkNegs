# Third-party notices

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

## Referent Viewing LUT

- Source: <https://cullenkellycolor.com/toolkit/referent>
- Creator: Cullen Kelly Color
- Bundled: `data/luts/referent/Referent_LogC3_to_Rec709.cube`, the original
  33³ LogC3 → Rec.709 cube, unchanged
- SHA-256: `a20ca07a6d19e64957f713fa643b9d1c170bbf5ca05fca5eab1c4db94d35d549`
- The download page calls Referent free. It ships as part of Negs with
  attribution; no endorsement is claimed.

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
