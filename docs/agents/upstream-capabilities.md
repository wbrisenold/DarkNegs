# Upstream capability inventory: Freebuff

This local template layer adapts engineering behaviour from Freebuff's agents,
docs, evals, runtime, SDK and tmux helpers. No upstream TypeScript, model
configuration or runtime is copied or executed.

- Upstream: <https://github.com/CodebuffAI/freebuff/tree/5a66e51fde20223f0e9192326a0711ac7d1688e0>
- Commit inspected: `5a66e51fde20223f0e9192326a0711ac7d1688e0`
- Date: 2026-12-10
- Licence: Apache-2.0. The licence and attribution are recorded in
  `THIRD_PARTY_NOTICES.md`.
- Scope: `agents/` (120 files), `docs/` (2), `evals/` (50), `packages/` (276,
  including 214 under `agent-runtime/src/`), `sdk/` (227 files) and `scripts/`
  (19: 7 tmux shell helpers plus a 12-file `tmux-viewer`).

## Method

1. Listed the whole repository with the Git tree API and counted each area.
2. Read the core agent prompts and implementations: `base3`, `base3-fast`,
   `base2/base2`, `context-pruner`, `lean-context`, `basher`,
   `file-explorer/*`, `reviewer`, `thinker`, `researcher/*`, `librarian`,
   `browser-use`, `tmux-cli` and the agent type definitions.
3. Read the context-pruner, compaction and working-set tests.
4. Read `docs/agents-and-tools.md`, `docs/testing.md`, the BuffBench README,
   runner, judge, trace/lesson analyzers and tool overrides.
5. Read the deterministic compaction and working-set runtime code, the tool
   prompt definitions, the tmux start/send/capture/stop helpers, the tmux
   README's bracketed-paste and log rules, and the viewer README and safe-path
   code.
6. Read the SDK README, `client.ts`, `run.ts`, agent and skill loaders, MCP
   loader, custom-tool contract, agent-definition type and the SDK tests for
   trust, compaction, limits and credentials.
7. Grouped model-specific variants by capability. They differ in model IDs and
   provider settings, not engineering behaviour, so they are excluded as
   duplicates.
8. Added only portable Markdown and deterministic shell. No dependency on
   Freebuff, Bun, TypeScript, a sandbox service or a model provider.

## Inventory

| Upstream | Purpose | Decision | Our capability |
| --- | --- | --- | --- |
| `base3`, `base3-fast`, `base2/*`, `base-chat` | Single-loop coding agent, tool batching, context budget, delegation | Adapted | `orchestration` skill; audit and routing docs |
| `projects-subagent`, `tmux-cli` | Delegate project and terminal tasks | Consolidated | Routing and orchestration; no custom runtime |
| `context-pruner`, `lean-context`, tests | Condense history; preserve request, todos, errors | Adapted | `context-management` skill and `scripts/checkpoint.sh` |
| `file-explorer/file-picker`, `file-lister`, `directory-lister`, `code-searcher`, `glob-matcher` | Deterministic discovery: fuzzy file pick, list, search, glob | Adapted | `codebase-discovery` skill |
| `reviewer/*` | Critical review of recent changes with no tools | Adapted | Existing `code-review` skill plus audit review rules |
| `thinker/*` | Deep reasoning with no tools | Adapted | Audit deep tier and planning guidance; no separate runtime |
| `basher` | Shell command with timeout, exit status and raw-output passthrough under ~2k chars | Adapted | Audit/context command rules; RTK integration |
| `researcher/researcher-web`, `researcher-docs` | Web and documentation research with citations | Consolidated | Existing `/research` skill; source links and uncertainty rules |
| `librarian/*` | Shallow-clone and inspect an external repository | Deferred | Remote-first research; clone only when the user asks |
| `browser-use/*` | Chrome DevTools browser automation | Deferred | Optional; no browser dependency in the template |
| `types/*`, `constants.ts`, `package.json` | Runtime types, model IDs and dependencies | Excluded | Not applicable to a portable template |
| ~70 model-specific `base2`, `base3`, `base3-fast`, `reviewer` and `thinker` variants | Provider/model tuning | Excluded | One capability per behaviour; provider chosen by the harness |
| `__tests__`, `e2e` | Upstream runtime tests | Excluded | Replaced by portable gate checks, `tests/checkpoint.sh` and `tests/agent-eval.sh` |
| `docs/agents-and-tools.md` | Registry and repository agent trust, MCP gates, turn endings, tool rules | Adapted | `docs/agents/security.md`; Markdown-only `.agents/`; C23 |
| `docs/testing.md` | Tests must guard an incident; no appearance or source-text tests | Adapted | `docs/engineering/testing.md` test value bar |
| `evals/buffbench` (50 files) | Multi-harness runners, task fixtures, judge rubric, trace and meta analysis | Adapted | `scripts/agent-eval.sh`, `evals/`, `docs/agents/evaluation.md` |
| `packages/agent-runtime/src/compact-history.ts`, `compaction-working-set.ts`, `conversation-summary.ts` | Deterministic compaction; preserve user messages, todos, recent reads; outline older files | Adapted | `docs/agents/context-management.md` working set and `scripts/checkpoint.sh` |
| `packages/agent-runtime/src/tools/prompts.ts` and tool handlers | Tool contracts for read, search, terminal, todos, deep thinking, URL/docs | Adapted | `.agents/roles/*.md` and audit command rules |
| `scripts/tmux` (7 helpers + 12-file viewer) | Start/send/capture/stop a TUI with bracketed paste and capture logs; viewer replays captures and exports GIFs | Adapted | Optional `scripts/tmux-agent.sh` with namespacing, bracketed paste and opt-in logs; viewer deferred (Bun/Ink, GIF) |
| `sdk/src/client.ts`, `run.ts`, `index.ts` (`CodebuffClient`) | TypeScript client, run options, events, sessions, `previousRun`, trace id, `maxAgentSteps`, file filter | Adapted | Optional adapter contract in `docs/agents/sdk-adapter.md`; no dependency |
| `sdk/src/agents/load-agents.ts`, `load-mcp-config.ts` | Executable `.agents` modules, agentDirs trust, registry publishers, MCP config | Adapted | `docs/agents/security.md` SDK rules; Markdown roles, no repo module import |
| `sdk/src/skills/load-skills.ts`, `custom-tool.ts` | Project/home skill discovery; Zod custom tools | Adapted | Role/skill compatibility and adapter mapping; project-only default |
| `sdk/e2e` (examples and tests) | Multi-turn, streaming, subagents, error recovery, limits | Consolidated | Eval scenarios and contract tests; no runtime copy |
| `agents/types/*`, `constants.ts` | Runtime types and model IDs | Excluded | Role frontmatter is the portable contract |

## Adopted behaviour

- A proportionate pre-, continuous and post-execution audit.
- Context pruning that preserves the request, unresolved work, errors and
  decisions, and that never claims to alter a model's window.
- Search first, read narrowly, and prefer deterministic tools over model calls.
- Review that checks the original request, missing requirements, dead code,
  unnecessary complexity and style, with no write access.
- Command execution that preserves exit status and raw failure evidence, and
  does not spend a model call to shorten short output. The audit doc records
  the working-directory, timeout and raw-evidence rules.
- Review checks for missing requirements, dead code, reuse, scope and style;
  `docs/agents/audit.md` §Review pass carries them.
- Terminal, research and external-repository rules that prefer primary
  sources, citation and read-only access.
- Task routing by request type, with native, portable and minimum levels.
- Model-neutral role prompts for every specialist. No role names a model or
  provider; the harness supplies the model.
- A capability probe that reports Native, Portable or Minimum and declared
  tools. Subagents require an explicit declaration because a script cannot
  detect them.
- A portable eval runner with isolated fixtures, deterministic checks, a
  model-neutral judge rubric and a lessons loop. CI tests the runner with a
  stub agent.
- Template-owned `.agents/` Markdown with no executable agent or MCP
  payload. Vendor skill data stays non-executable and is never auto-run.
- An optional tmux helper for TUI sessions: namespaced detached sessions,
  bracketed paste, capture with opt-in logs, and no template-wide dependency.
- An optional SDK adapter contract: Markdown roles become `agentDefinitions`,
  the model is injected by the harness, `AGENTS.md` is knowledge, project
  skills load explicitly, `maxAgentSteps` bounds the run and `previousRun`
  carries the session beside the checkpoint.
- SDK trust rules: do not import repository `.agents` modules, disable the
  registry when local-only, do not auto-load MCP and keep the built-in `.env`
  filter.

## Excluded or deferred

- **Runtime agents and orchestration code.** They depend on Freebuff's
  TypeScript runtime, `spawn_agents` and model routing. This template stays
  Markdown plus shell. The SDK is documented as an optional adapter, not
  vendored or required.
- **Model-specific definitions.** Equivalent agents were consolidated. The
  harness picks the model; the repository does not pin one.
- **Browser automation.** Valuable for web projects, but a mandatory browser,
  Chrome DevTools MCP or network service would break the local-first rule.
  Treat it as an optional harness capability.
- **tmux-viewer.** The 12-file Bun/Ink viewer replays capture logs and exports
  GIFs. It is useful for humans but adds a Bun/TS runtime, image/font dependencies
  and a large surface for a layer that does not require TUI tests. The
  portable helper keeps the capture logs; replay stays optional.
- **Mandatory tmux.** `scripts/tmux-agent.sh` is optional. Harnesses with
  background commands need no tmux, and the template never requires it.
- **Librarian clone flow.** Useful for external code, but cloning into `/tmp`
  by default adds disk and licence risk. Research inspects remote sources
  first; clone only with a reason.
- **Upstream tests.** They test upstream code we did not import. Our tests
  cover the portable scripts and prompt contract instead.

## Security review

The upstream code was read, not executed. The inventory rejected anything that
required arbitrary dynamic code, MCP configuration, environment secrets,
telemetry, network calls or filesystem permission beyond this repository.
New scripts use only standard shell, Git and Python 3 for JSON. They make no
network calls. The checkpoint writes `docs/automation/state.md`, which Git
ignores. The eval runner runs an explicitly supplied agent command in a
temporary repository, never in this checkout. The SDK was read, not installed
or executed; its adapter is documentation only.

## Attribution

Freebuff and the Codebuff SDK are Apache-2.0, Copyright CodebuffAI. This
repository adapts ideas and workflow patterns. No upstream Freebuff files are vendored;
the tmux helper adapts the bracketed-paste sequence. The upstream commit and links are recorded here and in
`THIRD_PARTY_NOTICES.md`; official support links are recorded there too.
