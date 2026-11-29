# Agentic MCP CLI options for Negs UX work

**Research date:** 2026-11-29
**Scope:** Current CLI or CLI-accessible agent for improving Negs macOS photo-editor workflows, with repeatable linear/step-by-step work and Intel macOS (`x86_64`). No tool was installed or application code changed.

## Recommendation

Use **Codex CLI with a focused Negs UX walkthrough skill**, and add a local desktop-control MCP only if it exposes the exact observations/actions needed (for example, app screenshot, click, keyboard input, and active-window state). This is the best fit for this checkout: OpenAI’s source build script explicitly publishes an `x86_64-apple-darwin` Codex CLI package, the CLI can connect to MCP servers, and its skills package reusable workflow instructions and optional scripts. The repo already has detailed `AGENTS.md` rules Codex can follow.

Treat the skill as a gated sequence: (1) establish the user goal and a representative image/state; (2) walk the actual Library → Develop/edit → compare → export path and record friction; (3) present a small, reviewable UI plan; (4) implement only the approved change; (5) launch the canonical Intel debug app and verify the interaction visibly; (6) report what was clicked and what remains unverified. A skill can structure this process; it cannot itself observe or drive the running app. MCP is the tool bridge, so actual app interaction depends on a suitable server and its exposed tools. MCP can also be omitted for early source-level workflow design.

## Comparison

| Candidate | Intel macOS evidence | MCP and repeatable workflow support | Fit for Negs |
|---|---|---|---|
| **Codex CLI** | OpenAI’s first-party build script maps `codex-darwin-x64` to `x86_64-apple-darwin`. | Codex CLI supports adding MCP servers. Skills are an authoring format for repeatable workflows and can include instructions, resources, and optional scripts. | **Recommended.** Exact architecture evidence and direct reuse of this checkout’s `AGENTS.md` make it the lowest-friction fit. |
| **Claude Code** | Official requirements state macOS 13+ and x64 or ARM64 hardware. | Supports MCP connections; skills can hold multi-step procedures and be invoked with `/skill-name`; custom subagents support constrained specialist work. | Strong alternative, especially if direct `/walkthrough`-style invocation and reusable specialist agents are priorities. It introduces a separate `.claude` configuration/skill layer alongside the repo’s Codex-oriented guidance. |
| **Gemini CLI** | Official install docs recommend macOS 15+ and Node.js 20+, but do not name Intel/x86_64 support. | Supports MCP and project/user configuration; its MCP docs describe server tools/resources and CLI management. | Capable, but the Intel architecture claim is less explicit, and the macOS 15+ baseline may exclude older Intel systems. Not my first choice for an Intel-only requirement. |

## Practical boundaries

- These are **development agents**, not photo-editor workflow engines. They help inspect and change Negs; they do not improve the app’s UX unless changes are implemented and verified in the running app.
- MCP does not imply desktop control. Before relying on visual UX work, confirm a server can capture the Negs window and expose deterministic interactions on this workstation. Keep the user's actual image library out of fixtures where possible; use a disposable test image/catalog.
- For UI changes, source review/build success is not enough. Follow the repository’s existing fresh-app visual acceptance and Intel build instructions; report separately whether screenshots, clicks, editing, and export were actually verified.
- Codex’s x64 evidence is strongest because it names the exact Darwin target triple in the project’s official build source. Claude’s docs also explicitly say x64 hardware. Gemini’s docs do not explicitly establish that architecture, so its support should be proven on the target host before adoption.

## Primary sources

- OpenAI Codex CLI platform package mapping: [openai/codex build_npm_package.py](https://github.com/openai/codex/blob/main/codex-cli/scripts/build_npm_package.py)
- Codex MCP configuration from the CLI: [OpenAI Codex MCP documentation](https://learn.chatgpt.com/docs/extend/mcp?surface=cli)
- Codex reusable workflow skills: [OpenAI Build skills documentation](https://learn.chatgpt.com/docs/build-skills)
- Claude Code system requirements, install options, and x64 hardware: [Claude Code setup](https://code.claude.com/docs/en/setup)
- Claude Code MCP transports/configuration: [Claude Code MCP documentation](https://code.claude.com/docs/en/mcp)
- Claude Code reusable skills and slash invocation: [Claude Code skills](https://code.claude.com/docs/en/skills)
- Claude Code specialized subagents: [Claude Code subagents](https://code.claude.com/docs/en/sub-agents)
- Gemini CLI system recommendations and installation: [Gemini CLI installation](https://github.com/google-gemini/gemini-cli/blob/main/docs/get-started/installation.mdx)
- Gemini CLI MCP capabilities/configuration: [Gemini CLI MCP documentation](https://github.com/google-gemini/gemini-cli/blob/main/docs/tools/mcp-server.md)
