# Agent compatibility

This layer depends on Markdown, a shell and Git. It does not depend on a model
provider, a runtime, Bun, TypeScript, Docker or one harness. A harness supplies
tools and context management; the model supplies reasoning. The Negs app build
stays on CI and is outside this compatibility layer.

## Capability levels

| Level | What the harness has | How the work runs | What the agent may claim |
| --- | --- | --- | --- |
| **Native** | Subagents, parallel tool calls, hooks, compaction | Parallel read-only work; one writer; native reviewer | Independent subagent review, parallel run, hook installed |
| **Portable** | One agent, sequential turns, shell | Roles run as separate passes; checkpoint on disk | Self-review; sequential checks |
| **Minimum** | Markdown and limited tools | One agent follows the plan in order; handoff written to disk | Only the steps that actually ran |

Never claim a subagent, parallel run, hook or context change that did not
happen. Say which level ran in the final report.

## Capability probe

At session start, discover; do not assume:

- Can the harness read `AGENTS.md` and `SKILL.md` files?
- Does it have shell, Git and network access?
- Can it spawn subagents or parallel read-only tools?
- Can it install a hook, and does it need a restart?
- Does it compact context, and can it write a checkpoint first?

Record missing capabilities as limits. A harness without subagents still does
the whole task; it loses independence, not completeness.

## Harness matrix

| Harness | Instructions | Skills | Shell | Subagents |
| --- | --- | --- | --- | --- |
| Claude Code | `CLAUDE.md` → `AGENTS.md` | read `SKILL.md` | yes | yes |
| Codex | `AGENTS.md`, `.agents/skills` | read `SKILL.md` | yes | limited |
| Gemini CLI | `GEMINI.md` → `AGENTS.md` | read `SKILL.md` | yes | limited |
| Cursor | `AGENTS.md` | pasted or read | yes | no |
| Copilot | `AGENTS.md` | read `SKILL.md` | in codespaces | no |
| Aider | `AGENTS.md` via `--read` | read `SKILL.md` | yes | no |
| OpenCode | `AGENTS.md` | read `SKILL.md` | yes | yes |
| Freebuff | `AGENTS.md` | read `SKILL.md` | yes | yes |
| DeepSeek, Grok or local models | through a harness | read `SKILL.md` | harness-dependent | harness-dependent |

A model is not a harness. A strong model in a harness without tools cannot run
the gate; a weaker model in a full harness can. Judge the pair.

## Roles and capability probe

`.agents/roles/` holds the prompt contract for each role. A harness with a
system-prompt option loads the file; one without can paste or read it. The text
has no model ID, so the same role works with any model.

`./bin/tpl capabilities` reports the level, declared tools and context budget.
It cannot detect subagents, so set `AGENT_SUBAGENTS=1` only when the harness
really has them, or set `AGENT_CAPABILITY_LEVEL` to the level you verified.
Wrong declarations produce false review claims; see `docs/agents/roles.md`.

## Optional TUI sessions

`scripts/tmux-agent.sh` starts a namespaced detached session, sends text with
bracketed paste (TUI apps drop rapid keystrokes without it), captures the pane
and can save an ignored log. It needs `tmux` and is never part of the gate's
required toolchain. Use the harness's own background process support first.

## Skills and commands

No skill depends on a slash command. Each `SKILL.md` is a procedure a harness
can follow when it reads the file. Skills install once, in `.agents/skills/`;
custom skills live in `.agents/custom-skills/`. If you want a harness-native
`/skill` command, symlink that directory into the harness's own skill path; do
not copy it, because two copies drift. The official installer's per-harness
flags make copies.

## Default policy across harnesses

Ponytail and Caveman are Markdown skills. RTK is the only tool that depends on
the harness. `scripts/rtk.sh hook` installs it for the detected harness, or
name one: `claude`, `codex`, `gemini`, `copilot`, `opencode`, `cursor`. The
harness restarts before the hook runs; Codex asks you to trust it in `/hooks`.
Until then, prefix the noisy command yourself. When RTK is missing, run
`scripts/rtk.sh ensure` first; if that fails, run the raw command and say so
once.

## Context and recovery

When the harness supports compaction, write a checkpoint with
`scripts/checkpoint.sh` before it runs. When it does not, the same checkpoint
plus `docs/automation/progress.md` is the handoff. The checkpoint cannot change
the model's window; it preserves the facts that must survive a new context.

## Optional browser work

Browser automation is useful for web projects and is never required here. If a
harness has a browser tool, use it for web verification and say which tool ran.
A non-web project does not install a browser, Chrome DevTools MCP or a network
service to satisfy this layer.
